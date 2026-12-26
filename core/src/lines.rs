//! 명세 5.3의 1~6단계: 최원점 씨앗 배치와 RK4 유선 적분.

use std::sync::atomic::AtomicBool;

/// 적분 간격이자 출력 표본 간격(px).
const STEP: f32 = 1.0;
/// 다른 유선(중심선) 앞에서 멈추는 거리 / 폭 (명세 5.3-4).
const STOP: f32 = 0.5;
/// 남은 최대 거리가 이 값 * 폭보다 작으면 끝낸다 (명세 5.3-6).
const SEED: f32 = 0.7;
/// 버리는 유선 길이 / SegLen (명세 5.3-5).
const MIN_LEN: f32 = 1.5;
/// 거리장 칸 크기 = floor(폭 / 이 값), 최소 1px. 씨앗 오차는 폭의 약 1/8 이하.
const FIELD_DIV: f32 = 6.0;
/// 최원점 버킷 해상도(px당 버킷 수).
const BUCKETS: f32 = 4.0;

#[derive(Clone, Copy)]
struct Sample {
    p: [f32; 2],
    line: u32,
    i: i32,
}

/// 유선 점의 공간 해시. 칸 크기가 정지 거리 이상이라 3x3 칸만 보면 된다.
struct Grid {
    cell: f32,
    w: usize,
    h: usize,
    cells: Vec<Vec<Sample>>,
}

impl Grid {
    fn coords(&self, p: [f32; 2]) -> (usize, usize) {
        (
            ((p[0] / self.cell) as usize).min(self.w - 1),
            ((p[1] / self.cell) as usize).min(self.h - 1),
        )
    }

    fn push(&mut self, s: Sample) {
        let (x, y) = self.coords(s.p);
        self.cells[y * self.w + x].push(s);
    }

    /// 마지막으로 넣은 점부터 거꾸로 호출해야 한다.
    fn pop(&mut self, p: [f32; 2]) {
        let (x, y) = self.coords(p);
        self.cells[y * self.w + x].pop();
    }

    fn near(&self, p: [f32; 2], r: f32) -> impl Iterator<Item = &Sample> {
        let (x, y) = self.coords(p);
        (y.saturating_sub(1)..(y + 2).min(self.h))
            .flat_map(move |cy| {
                (x.saturating_sub(1)..(x + 2).min(self.w)).map(move |cx| cy * self.w + cx)
            })
            .flat_map(|c| &self.cells[c])
            .filter(move |s| dist2(s.p, p) < r * r)
    }
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn pixel(f: &crate::Field, p: [f32; 2]) -> Option<usize> {
    let inside = p[0] >= 0.0 && p[1] >= 0.0 && p[0] < f.w as f32 && p[1] < f.h as f32;
    inside.then(|| p[1] as usize * f.w + p[0] as usize)
}

/// 같은 영역의 픽셀만 쓰는 쌍선형 보간 단위 벡터. 영역 밖이거나 특이점이면 None.
fn direction(f: &crate::Field, p: [f32; 2], region: usize) -> Option<[f32; 2]> {
    if f.labels[pixel(f, p)?] != region {
        return None;
    }
    let (x, y) = ((p[0] - 0.5).max(0.0), (p[1] - 0.5).max(0.0));
    let (x0, y0) = (x as usize, y as usize);
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    let mut v = [0.0f32; 2];
    for (dx, wx) in [(0, 1.0 - tx), (1, tx)] {
        for (dy, wy) in [(0, 1.0 - ty), (1, ty)] {
            let i = (y0 + dy).min(f.h - 1) * f.w + (x0 + dx).min(f.w - 1);
            if f.labels[i] == region {
                v[0] += f.vectors[i][0] * wx * wy;
                v[1] += f.vectors[i][1] * wx * wy;
            }
        }
    }
    let n = v[0].hypot(v[1]);
    (n > 1e-6).then(|| [v[0] / n, v[1] / n])
}

/// `sign`이 -1이면 흐름 반대쪽으로 한 걸음.
fn rk4(f: &crate::Field, p: [f32; 2], region: usize, sign: f32) -> Option<[f32; 2]> {
    let h = STEP * sign;
    let at = |k: [f32; 2], t: f32| direction(f, [p[0] + k[0] * h * t, p[1] + k[1] * h * t], region);
    let k1 = direction(f, p, region)?;
    let k2 = at(k1, 0.5)?;
    let k3 = at(k2, 0.5)?;
    let k4 = at(k3, 1.0)?;
    let d = [0, 1].map(|a| (k1[a] + 2.0 * k2[a] + 2.0 * k3[a] + k4[a]) / 6.0);
    // 한 걸음 안에서 방향이 서로 상쇄되면 특이점이다.
    if d[0].hypot(d[1]) < 0.5 {
        return None;
    }
    let q = [p[0] + d[0] * h, p[1] + d[1] * h];
    (f.labels[pixel(f, q)?] == region).then_some(q)
}

/// 씨앗에서 한 방향으로 적분해 `out`에 덧붙인다. 닫힌 고리면 true.
#[allow(clippy::too_many_arguments)]
fn integrate(
    f: &crate::Field,
    grid: &mut Grid,
    out: &mut Vec<[f32; 2]>,
    seed: [f32; 2],
    region: usize,
    sign: i32,
    line: u32,
    stop: f32,
) -> bool {
    let Some(t0) = direction(f, seed, region) else {
        return false;
    };
    // 이 표본 수 이내의 자기 점은 이웃이므로 충돌로 보지 않는다.
    let gap = (2.0 * stop / STEP).ceil() as i32 + 2;
    let mut p = seed;
    let mut prev = [t0[0] * sign as f32, t0[1] * sign as f32];
    for n in 1..=(f.w * f.h).min(i32::MAX as usize) as i32 {
        let Some(q) = rk4(f, p, region, sign as f32) else {
            break;
        };
        let step = [q[0] - p[0], q[1] - p[1]];
        let len = step[0].hypot(step[1]);
        let dir = [step[0] / len, step[1] / len];
        if dot(dir, prev) < 0.0 {
            break;
        }
        let i = sign * n;
        // 씨앗으로 정확히 되돌아오는 중이면 자기 회피를 면제하고 고리를 닫는다.
        let rel = [q[0] - seed[0], q[1] - seed[1]];
        let closing = sign > 0
            && n > 2 * gap
            && dot(dir, t0) > 0.9
            && (rel[0] * t0[1] - rel[1] * t0[0]).abs() < 1.5 * STEP
            && dot(rel, t0) <= 0.0
            && dist2(q, seed) < (stop + STEP).powi(2);
        if closing && dot(rel, t0) >= -STEP {
            out.push(seed);
            return true;
        }
        let blocked = grid
            .near(q, stop)
            .any(|s| s.line != line || ((s.i - i).abs() > gap && !(closing && s.i.abs() <= gap)));
        if blocked {
            break;
        }
        grid.push(Sample { p: q, line, i });
        out.push(q);
        (p, prev) = (q, dir);
    }
    false
}

/// 테두리와 유선까지의 거리를 담은 거친 격자.
struct Distance {
    cell: usize,
    w: usize,
    h: usize,
    size: [f32; 2],
    d: Vec<f32>,
    queue: Vec<(u32, [f32; 2])>,
}

impl Distance {
    fn new(f: &crate::Field, cell: usize) -> Self {
        let mut s = Distance {
            cell,
            w: f.w.div_ceil(cell),
            h: f.h.div_ceil(cell),
            size: [f.w as f32, f.h as f32],
            d: Vec::new(),
            queue: Vec::new(),
        };
        s.d = (0..s.w * s.h)
            .map(|i| {
                let [x, y] = s.center(i % s.w, i / s.w);
                x.min(y).min(s.size[0] - x).min(s.size[1] - y)
            })
            .collect();
        s
    }

    fn center(&self, x: usize, y: usize) -> [f32; 2] {
        let at = |k: usize, size: f32| ((k as f32 + 0.5) * self.cell as f32).min(size - 0.5);
        [at(x, self.size[0]), at(y, self.size[1])]
    }

    fn relax(&mut self, x: usize, y: usize, src: [f32; 2]) {
        let i = y * self.w + x;
        let d = dist2(self.center(x, y), src).sqrt();
        // 제곱끼리 비교하면 반올림 때문에 같은 칸이 끝없이 다시 들어간다.
        if d < self.d[i] {
            self.d[i] = d;
            self.queue.push((i as u32, src));
        }
    }

    /// 새 점들이 거리를 줄이는 칸만 퍼져 나가며 갱신한다(8-이웃 최근접점 전파).
    fn lower(&mut self, line: &[[f32; 2]]) {
        self.queue.clear();
        // 칸 간격으로 추린 점이면 충분하다. 끝점은 꼭 넣는다.
        for &p in line.iter().step_by(self.cell).chain(line.last()) {
            let c = |v: f32, n: usize| (v as usize / self.cell).min(n - 1);
            self.relax(c(p[0], self.w), c(p[1], self.h), p);
        }
        let mut head = 0;
        while head < self.queue.len() {
            let (i, src) = self.queue[head];
            head += 1;
            let (x, y) = (i as usize % self.w, i as usize / self.w);
            for ny in y.saturating_sub(1)..(y + 2).min(self.h) {
                for nx in x.saturating_sub(1)..(x + 2).min(self.w) {
                    self.relax(nx, ny, src);
                }
            }
        }
    }
}

/// 유선을 긴 것부터 돌려준다. 점 간격은 약 1px, 흐름 정순이며 닫힌 고리는 첫 점 == 끝 점.
pub(crate) fn trace(
    f: &crate::Field,
    width: f32,
    seg: f32,
    cancel: &AtomicBool,
) -> Result<Vec<Vec<[f32; 2]>>, String> {
    let n = f.w.checked_mul(f.h).unwrap_or(0);
    if n == 0 || n > u32::MAX as usize || f.labels.len() != n || f.vectors.len() != n {
        return Err("벡터장 크기가 올바르지 않습니다".into());
    }
    if !(width.is_finite() && width > 0.0 && seg.is_finite() && seg > 0.0) {
        return Err("선 폭 또는 SegLen이 올바르지 않습니다".into());
    }
    let stop = STOP * width;
    let threshold = SEED * width;
    let cell = stop.max(1.0);
    let (gw, gh) = (
        (f.w as f32 / cell).ceil() as usize,
        (f.h as f32 / cell).ceil() as usize,
    );
    let mut grid = Grid {
        cell,
        w: gw,
        h: gh,
        cells: vec![Vec::new(); gw * gh],
    };

    // dist는 버린 유선까지 포함하며 줄어들기만 한다.
    let mut dist = Distance::new(f, ((width / FIELD_DIV) as usize).max(1));
    let bucket = |d: f32| (d * BUCKETS) as usize;
    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); bucket(f.w.min(f.h) as f32 / 2.0) + 1];
    for (i, &d) in dist.d.iter().enumerate() {
        if d >= threshold {
            buckets[bucket(d)].push(i as u32);
        }
    }

    let mut lines = Vec::new();
    let mut id = 0u32;
    let mut top = buckets.len();
    while top > 0 {
        let Some(i) = buckets[top - 1].pop() else {
            top -= 1;
            continue;
        };
        let i = i as usize;
        let d = dist.d[i];
        if d < threshold {
            continue;
        }
        if bucket(d) < top - 1 {
            buckets[bucket(d)].push(i as u32);
            continue;
        }
        crate::check(cancel)?;

        let seed = dist.center(i % dist.w, i / dist.w);
        let Some(at) = pixel(f, seed) else {
            continue;
        };
        let region = f.labels[at];
        id += 1;
        grid.push(Sample {
            p: seed,
            line: id,
            i: 0,
        });
        let mut forward = vec![seed];
        let closed = integrate(f, &mut grid, &mut forward, seed, region, 1, id, stop);
        let mut back = Vec::new();
        if !closed {
            integrate(f, &mut grid, &mut back, seed, region, -1, id, stop);
        }
        let mut line: Vec<[f32; 2]> = back.iter().rev().copied().collect();
        line.extend_from_slice(&forward);

        let length: f32 = line.windows(2).map(|w| dist2(w[0], w[1]).sqrt()).sum();
        dist.lower(&line);
        dist.d[i] = 0.0; // 어떤 경우에도 같은 씨앗은 다시 쓰지 않는다.
        if length >= MIN_LEN * seg {
            lines.push((length, line));
        } else {
            // 충돌 격자에서는 빼되 dist에는 남겨, 같은 길에서 다시 씨앗을 뽑지 않는다.
            // shortcut: 버린 길 주변 0.7*width는 씨앗 후보에서 빠진다. 빈틈이 크면 억제 반경을 줄인다.
            for &p in back.iter().rev() {
                grid.pop(p);
            }
            for &p in forward.iter().skip(1).rev() {
                if p != seed {
                    grid.pop(p);
                }
            }
            grid.pop(seed);
        }
    }
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(lines.into_iter().map(|(_, l)| l).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(size: usize, v: impl Fn(f32, f32) -> [f32; 2]) -> crate::Field {
        let n = size * size;
        crate::Field {
            w: size,
            h: size,
            labels: vec![0; n],
            vectors: (0..n)
                .map(|i| v((i % size) as f32 + 0.5, (i / size) as f32 + 0.5))
                .collect(),
            colors: vec![[0; 3]],
            fragmented: false,
        }
    }

    #[test]
    fn uniform_flow_stays_apart_and_ordered() {
        let f = field(128, |_, _| [1.0, 0.0]);
        let lines = trace(&f, 8.0, 35.0, &AtomicBool::new(false)).unwrap();
        assert!(lines.len() >= 8);
        for l in &lines {
            assert!(l.windows(2).all(|w| (w[1][0] - w[0][0] - 1.0).abs() < 1e-3));
        }
        for (a, l) in lines.iter().enumerate() {
            for m in &lines[a + 1..] {
                assert!(l.iter().all(|&p| m.iter().all(|&q| dist2(p, q) >= 15.9)));
            }
        }
    }

    #[test]
    fn circular_flow_closes_loops() {
        let f = field(200, |x, y| [100.0 - y, x - 100.0]);
        let lines = trace(&f, 8.0, 35.0, &AtomicBool::new(false)).unwrap();
        let loops = lines.iter().filter(|l| l.first() == l.last()).count();
        assert!(loops >= 5, "loops = {loops}");
    }

    #[test]
    fn lines_stay_in_region_and_cancel_works() {
        let mut f = field(96, |_, _| [1.0, 0.0]);
        for i in 0..f.labels.len() {
            f.labels[i] = usize::from(i % 96 >= 48);
        }
        let lines = trace(&f, 6.0, 20.0, &AtomicBool::new(false)).unwrap();
        assert!(!lines.is_empty());
        for l in &lines {
            assert!(l.iter().all(|p| (p[0] < 48.0) == (l[0][0] < 48.0)));
        }
        assert!(trace(&f, 6.0, 20.0, &AtomicBool::new(true)).is_err());
    }
}

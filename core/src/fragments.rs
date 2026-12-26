//! 명세 5.4: 인접 유선의 명도 차가 커지도록 fragment를 배치한다.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

/// 결과: 선별 fragment의 (끝 누적거리, light 여부).
type Frags = Vec<(f32, bool)>;

// 0.5를 먼저 시험해 동점이면 기본 길이를 남긴다.
const RATIOS: [f32; 6] = [0.5, 0.45, 0.55, 0.4, 0.6, 0.65];

struct Line {
    /// 표본별 누적거리
    arc: Vec<f32>,
    /// 표본 s의 이웃은 near[start[s]..start[s + 1]] 의 (선, 표본)
    start: Vec<usize>,
    near: Vec<(u32, u32)>,
}

impl Line {
    fn len(&self) -> f32 {
        self.arc.last().copied().unwrap_or(0.0)
    }

    fn near(&self, s: usize) -> &[(u32, u32)] {
        &self.near[self.start[s]..self.start[s + 1]]
    }
}

/// fragment 시작에서 t만큼 떨어진 곳의 L* (fragment 안은 1:2 두 색).
fn lightness(t: f32, len: f32, light: bool) -> f32 {
    match (t < len / 3.0, light) {
        (true, false) => 0.0,
        (false, false) => 25.0,
        (true, true) => 100.0,
        (false, true) => 75.0,
    }
}

/// 한 선을 앞에서부터 채운다. `done`이 비어 있는 이웃 선은 무시한다.
/// 반환: fragment 목록, 표본별 L*, 완료 이웃에 대한 에너지.
fn fill(line: &Line, done: &[Vec<f32>], seg: f32, first_light: bool) -> (Frags, Vec<f32>, f64) {
    let n = line.arc.len();
    let (mut frags, mut values, mut energy) = (Frags::new(), Vec::with_capacity(n), 0.0f64);
    if n == 0 {
        return (frags, values, energy);
    }
    let (mut pos, mut light, mut s) = (0.0f32, first_light, 0);
    loop {
        let mut best = (-1.0f64, RATIOS[0] * seg);
        for len in RATIOS.map(|r| r * seg) {
            let (mut sum, mut count) = (0.0f64, 0u32);
            for k in (s..n).take_while(|&k| line.arc[k] < pos + len) {
                let a = lightness(line.arc[k] - pos, len, light);
                for &(j, t) in line.near(k) {
                    if let Some(&b) = done[j as usize].get(t as usize) {
                        sum += f64::from((a - b).abs());
                        count += 1;
                    }
                }
            }
            let mean = if count == 0 {
                0.0
            } else {
                sum / f64::from(count)
            };
            if mean > best.0 {
                best = (mean, len);
            }
        }
        let len = best.1;
        let end = pos + len;
        // 선 끝에 정확히 걸린 표본은 마지막 fragment에 포함한다.
        while s < n && (line.arc[s] < end || end >= line.len()) {
            let a = lightness(line.arc[s] - pos, len, light);
            values.push(a);
            for &(j, t) in line.near(s) {
                if let Some(&b) = done[j as usize].get(t as usize) {
                    energy += f64::from((a - b) * (a - b));
                }
            }
            s += 1;
        }
        frags.push((end, light));
        // seg가 pos의 f32 정밀도보다 작으면 전진하지 못하므로 함께 끝낸다.
        if end >= line.len() || end <= pos {
            values.resize(n, 0.0);
            return (frags, values, energy);
        }
        (pos, light) = (end, !light);
    }
}

/// E_fragment (명세 식 2): 모든 (표본, 이웃 표본) 쌍의 L* 차 제곱합.
fn total_energy(lines: &[Line], values: &[Vec<f32>]) -> f64 {
    let mut e = 0.0;
    for (line, own) in lines.iter().zip(values) {
        for (s, &a) in own.iter().enumerate() {
            for &(j, t) in line.near(s) {
                let d = f64::from(a - values[j as usize][t as usize]);
                e += d * d;
            }
        }
    }
    e
}

/// 각 표본에서 `radius` 안에 있는 다른 선마다 가장 가까운 표본 하나를 이웃으로 잡는다.
fn contacts(
    points: &[Vec<[f32; 2]>],
    radius: f32,
    cancel: &AtomicBool,
) -> Result<Vec<Line>, String> {
    let cell = |p: [f32; 2]| {
        (
            (p[0] / radius).floor() as i32,
            (p[1] / radius).floor() as i32,
        )
    };
    let mut grid: HashMap<(i32, i32), Vec<(u32, u32)>> = HashMap::new();
    for (i, line) in points.iter().enumerate() {
        for (s, &p) in line.iter().enumerate() {
            grid.entry(cell(p)).or_default().push((i as u32, s as u32));
        }
    }
    let mut out = Vec::with_capacity(points.len());
    let mut found: Vec<(u32, u32, f32)> = Vec::new();
    for (i, pts) in points.iter().enumerate() {
        crate::check(cancel)?;
        let mut line = Line {
            arc: Vec::with_capacity(pts.len()),
            start: vec![0],
            near: Vec::new(),
        };
        let mut arc = 0.0f32;
        for (s, &p) in pts.iter().enumerate() {
            if s > 0 {
                arc += (p[0] - pts[s - 1][0]).hypot(p[1] - pts[s - 1][1]);
            }
            line.arc.push(arc);
            found.clear();
            let (cx, cy) = cell(p);
            for y in cy.saturating_sub(1)..=cy.saturating_add(1) {
                for x in cx.saturating_sub(1)..=cx.saturating_add(1) {
                    for &(j, t) in grid.get(&(x, y)).into_iter().flatten() {
                        if j as usize == i {
                            continue;
                        }
                        let q = points[j as usize][t as usize];
                        let d = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                        if d > radius * radius {
                            continue;
                        }
                        match found.iter_mut().find(|f| f.0 == j) {
                            Some(f) if d < f.2 => *f = (j, t, d),
                            Some(_) => {}
                            None => found.push((j, t, d)),
                        }
                    }
                }
            }
            line.near.extend(found.iter().map(|&(j, t, _)| (j, t)));
            line.start.push(line.near.len());
        }
        out.push(line);
    }
    Ok(out)
}

/// 탐욕 배치. 반환: 선별 fragment 목록과 표본별 L*.
fn greedy(
    lines: &[Line],
    seg: f32,
    cancel: &AtomicBool,
) -> Result<(Vec<Frags>, Vec<Vec<f32>>), String> {
    let n = lines.len();
    let mut frags = vec![Frags::new(); n];
    let mut values: Vec<Vec<f32>> = vec![Vec::new(); n];
    let mut contact = vec![0u32; n];
    let mut completed = vec![false; n];
    for _ in 0..n {
        crate::check(cancel)?;
        // 접촉이 가장 긴 선, 같으면 더 긴 선, 그다음 낮은 번호. 처음에는 가장 긴 선이 된다.
        let Some(i) = (0..n).rev().filter(|&i| !completed[i]).max_by(|&a, &b| {
            contact[a]
                .cmp(&contact[b])
                .then(lines[a].len().total_cmp(&lines[b].len()))
        }) else {
            break;
        };
        let mut best = fill(&lines[i], &values, seg, false);
        // 접촉이 없으면 두 시작의 에너지가 0이므로 dark 0.5가 남는다.
        if contact[i] > 0 {
            let other = fill(&lines[i], &values, seg, true);
            if other.2 > best.2 {
                best = other;
            }
        }
        (frags[i], values[i]) = (best.0, best.1);
        completed[i] = true;
        for &(j, _) in &lines[i].near {
            contact[j as usize] += 1;
        }
    }
    Ok((frags, values))
}

/// 모든 fragment가 0.5 * seg이고 dark로 시작하는 step 4 이전 상태.
fn baseline(lines: &[Line], seg: f32) -> (Vec<Frags>, Vec<Vec<f32>>) {
    let half = 0.5 * seg;
    lines
        .iter()
        .map(|line| {
            let mut frags = Frags::new();
            while !line.arc.is_empty() {
                let end = half * (frags.len() + 1) as f32;
                frags.push((end, frags.len() % 2 == 1));
                if end >= line.len() {
                    break;
                }
            }
            let last = frags.len().saturating_sub(1);
            let values = line
                .arc
                .iter()
                .map(|&a| {
                    let k = ((a / half) as usize).min(last);
                    lightness(a - half * k as f32, half, frags[k].1)
                })
                .collect();
            (frags, values)
        })
        .unzip()
}

/// 1px 간격 표본 곡선들의 fragment를 정한다. 끝 거리는 선 길이에서 자르지 않는다.
pub(crate) fn optimize(
    lines: &[Vec<[f32; 2]>],
    width: f32,
    seg: f32,
    cancel: &AtomicBool,
) -> Result<Vec<Vec<(f32, bool)>>, String> {
    if !(width.is_finite() && width > 0.0 && seg.is_finite() && seg > 0.0) {
        return Err("선 폭과 SegLen은 0보다 큰 값이어야 합니다.".into());
    }
    // shortcut: 이웃 반경은 폭의 1.5배 고정, 선 간격 규칙(5.3)이 바뀌면 다시 맞춘다.
    let lines = contacts(lines, 1.5 * width, cancel)?;
    let (frags, values) = greedy(&lines, seg, cancel)?;
    let (plain, plain_values) = baseline(&lines, seg);
    // 탐욕법은 전체 에너지 증가를 보장하지 않는다 (AT-08).
    Ok(
        if total_energy(&lines, &values) >= total_energy(&lines, &plain_values) {
            frags
        } else {
            plain
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 결과를 다시 표본 L*로 바꾼다.
    fn paint(line: &Line, frags: &[(f32, bool)]) -> Vec<f32> {
        line.arc
            .iter()
            .map(|&a| {
                let k = frags
                    .partition_point(|f| f.0 <= a)
                    .min(frags.len().saturating_sub(1));
                let from = if k == 0 { 0.0 } else { frags[k - 1].0 };
                lightness(a - from, frags[k].0 - from, frags[k].1)
            })
            .collect()
    }

    #[test]
    fn at08_energy_is_not_smaller() {
        let cancel = AtomicBool::new(false);
        let curves: Vec<Vec<[f32; 2]>> = (0..12)
            .map(|i| {
                (0..100 + i * 17)
                    .map(|x| [x as f32, i as f32 * 10.0 + (x as f32 / 30.0).sin() * 3.0])
                    .collect()
            })
            .collect();
        let out = optimize(&curves, 10.0, 44.0, &cancel).unwrap();
        assert_eq!(out, optimize(&curves, 10.0, 44.0, &cancel).unwrap());

        let lines = contacts(&curves, 15.0, &cancel).unwrap();
        let after: Vec<_> = lines.iter().zip(&out).map(|(l, f)| paint(l, f)).collect();
        let before = total_energy(&lines, &baseline(&lines, 44.0).1);
        assert!(total_energy(&lines, &after) >= before);

        for (line, frags) in lines.iter().zip(&out) {
            let mut from = 0.0;
            for &(end, _) in frags {
                assert!((0.399..=0.651).contains(&((end - from) / 44.0)));
                from = end;
            }
            assert!(from >= line.len());
            assert!(frags.windows(2).all(|w| w[0].1 != w[1].1));
        }
    }

    #[test]
    fn adjacent_lines_start_opposite() {
        let curves: Vec<Vec<[f32; 2]>> = (0..2)
            .map(|i| (0..200).map(|x| [x as f32, i as f32 * 10.0]).collect())
            .collect();
        let out = optimize(&curves, 10.0, 44.0, &AtomicBool::new(false)).unwrap();
        assert_ne!(out[0][0].1, out[1][0].1);
    }

    #[test]
    fn edge_inputs() {
        let cancel = AtomicBool::new(false);
        let out = optimize(&[vec![], vec![[1.0, 1.0]]], 10.0, 44.0, &cancel).unwrap();
        assert_eq!(out, vec![vec![], vec![(22.0, false)]]);
        assert!(optimize(&[], 0.0, 44.0, &cancel).is_err());
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(optimize(&[vec![[0.0, 0.0]]], 10.0, 44.0, &cancel).is_err());
    }
}

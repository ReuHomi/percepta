//! Spec 5.1 (regions) and 5.2 (vector field). Region reversal is applied by the caller.

use image::RgbImage;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::f32::consts::PI;
use std::sync::atomic::AtomicBool;

const MAX_REGIONS: usize = 4096;
const SMOOTH_PASSES: usize = 16;

pub(crate) fn build(
    image: &RgbImage,
    mask: Option<&RgbImage>,
    p: &crate::Project,
    cancel: &AtomicBool,
) -> Result<crate::Field, String> {
    let (iw, ih) = image.dimensions();
    if iw == 0 || ih == 0 {
        return Err("이미지가 비어 있습니다.".into());
    }
    if mask.is_some_and(|m| m.dimensions() != (iw, ih)) {
        return Err("마스크 크기가 이미지와 다릅니다.".into());
    }
    let img = image;
    let (w, h) = (iw as usize, ih as usize);
    let n = w * h;
    let min_px = ((p.regions.min_area as f64 * n as f64).ceil() as usize).max(1);

    let (labels, count, fragmented) = if let Some(m) = mask {
        let keys: Vec<[u8; 3]> = m.pixels().map(|c| c.0).collect();
        let (labels, sizes) = components(&keys, w, h);
        if sizes.len() > MAX_REGIONS {
            return Err(format!(
                "마스크의 영역이 너무 많습니다({}개, 최대 {MAX_REGIONS}개).",
                sizes.len()
            ));
        }
        let fragmented = is_fragmented(&sizes, min_px, n);
        (labels, sizes.len(), fragmented)
    } else {
        let clusters = cluster(img, p.regions.colors.clamp(1, 24), p.seed, cancel)?;
        let (labels, sizes) = components(&clusters, w, h);
        let min_px = min_px.max(n.div_ceil(MAX_REGIONS));
        let fragmented = is_fragmented(&sizes, min_px, n);
        let (labels, count) = merge(labels, &sizes, w, min_px, cancel)?;
        (labels, count, fragmented)
    };
    crate::check(cancel)?;

    let mut sums = vec![[0u64; 4]; count];
    for (&l, c) in labels.iter().zip(img.pixels()) {
        for i in 0..3 {
            sums[l][i] += c.0[i] as u64;
        }
        sums[l][3] += 1;
    }
    let colors = sums
        .iter()
        .map(|s| std::array::from_fn(|i| ((s[i] + s[3] / 2) / s[3]) as u8))
        .collect();

    let vectors = match p.flow.method.as_str() {
        "boundary" => boundary(&labels, w, h, p.flow.rotate90, cancel)?,
        "skeleton" => skeleton(&labels, w, h, count, p.seed, cancel)?,
        other => return Err(format!("알 수 없는 흐름 방식입니다: {other}")),
    };

    Ok(crate::Field {
        w,
        h,
        labels,
        vectors,
        colors,
        fragmented,
    })
}

/// FR-17: the effect is weak when small components cover more than 20 % of the image.
fn is_fragmented(sizes: &[usize], min_px: usize, n: usize) -> bool {
    sizes.iter().filter(|&&s| s < min_px).sum::<usize>() * 5 > n
}

fn next_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

fn nearest(centers: &[[f32; 3]], c: [f32; 3]) -> (usize, f32) {
    let mut best = (0, f32::INFINITY);
    for (i, &m) in centers.iter().enumerate() {
        let d = dist2(c, m);
        if d < best.1 {
            best = (i, d);
        }
    }
    best
}

/// CIELAB, 5x5 bilateral filter, then seeded k-means++.
fn cluster(img: &RgbImage, k: usize, seed: u64, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let src: Vec<[f32; 3]> = img.pixels().map(|c| crate::lab(c.0)).collect();
    let spatial: [f32; 5] = std::array::from_fn(|i| {
        let d = i as f32 - 2.0;
        (-d * d / 8.0).exp() // sigma_s = 2 px
    });
    let mut smooth = Vec::with_capacity(src.len());
    for y in 0..h {
        crate::check(cancel)?;
        for x in 0..w {
            let c = src[y * w + x];
            let (mut sum, mut total) = ([0.0f32; 3], 0.0f32);
            for v in y.saturating_sub(2)..(y + 3).min(h) {
                for u in x.saturating_sub(2)..(x + 3).min(w) {
                    let q = src[v * w + u];
                    // sigma_r = 10 Lab units
                    let weight =
                        spatial[u + 2 - x] * spatial[v + 2 - y] * (-dist2(c, q) / 200.0).exp();
                    for i in 0..3 {
                        sum[i] += q[i] * weight;
                    }
                    total += weight;
                }
            }
            smooth.push(sum.map(|s| s / total));
        }
    }

    // shortcut: centres come from at most ~65k samples, use every pixel if tiny colours get lost
    let step = (smooth.len() / 65_536).max(1) | 1;
    let sample: Vec<[f32; 3]> = smooth.iter().copied().step_by(step).collect();
    let mut rng = seed;
    let mut centers = vec![sample[next_random(&mut rng) as usize % sample.len()]];
    let mut far: Vec<f32> = sample.iter().map(|&c| dist2(c, centers[0])).collect();
    while centers.len() < k {
        let total: f64 = far.iter().map(|&d| d as f64).sum();
        if total <= 0.0 {
            break;
        }
        let mut pick = (next_random(&mut rng) >> 11) as f64 / (1u64 << 53) as f64 * total;
        let index = far
            .iter()
            .position(|&d| {
                pick -= d as f64;
                pick < 0.0
            })
            .unwrap_or(far.len() - 1);
        let c = sample[index];
        centers.push(c);
        for (d, &s) in far.iter_mut().zip(&sample) {
            *d = d.min(dist2(s, c));
        }
    }
    for _ in 0..20 {
        crate::check(cancel)?;
        let mut sums = vec![([0.0f64; 3], 0usize); centers.len()];
        for &c in &sample {
            let s = &mut sums[nearest(&centers, c).0];
            for i in 0..3 {
                s.0[i] += c[i] as f64;
            }
            s.1 += 1;
        }
        let mut moved = false;
        for (c, (sum, count)) in centers.iter_mut().zip(sums) {
            if count > 0 {
                let mean = sum.map(|v| (v / count as f64) as f32);
                moved |= dist2(*c, mean) > 0.01;
                *c = mean;
            }
        }
        if !moved {
            break;
        }
    }
    crate::check(cancel)?;
    Ok(smooth
        .iter()
        .map(|&c| nearest(&centers, c).0 as u8)
        .collect())
}

/// 4-connected components of equal keys, numbered in scan order.
fn components<T: PartialEq>(keys: &[T], w: usize, h: usize) -> (Vec<usize>, Vec<usize>) {
    let mut labels = vec![usize::MAX; w * h];
    let mut sizes = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if labels[start] != usize::MAX {
            continue;
        }
        let id = sizes.len();
        let mut size = 0;
        labels[start] = id;
        stack.push(start);
        while let Some(i) = stack.pop() {
            size += 1;
            for j in neighbours(i, w, h).into_iter().flatten() {
                if labels[j] == usize::MAX && keys[j] == keys[i] {
                    labels[j] = id;
                    stack.push(j);
                }
            }
        }
        sizes.push(size);
    }
    (labels, sizes)
}

fn neighbours(i: usize, w: usize, h: usize) -> [Option<usize>; 4] {
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then(|| i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then(|| i + w),
    ]
}

/// Shared boundary length (pixel edges) for each pair of adjacent regions.
fn adjacency(labels: &[usize], w: usize, count: usize) -> Vec<BTreeMap<usize, usize>> {
    let mut adj = vec![BTreeMap::new(); count];
    let mut add = |a: usize, b: usize| {
        if a != b {
            *adj[a].entry(b).or_insert(0) += 1;
            *adj[b].entry(a).or_insert(0) += 1;
        }
    };
    for (i, &a) in labels.iter().enumerate() {
        if i % w + 1 < w {
            add(a, labels[i + 1]);
        }
        if i + w < labels.len() {
            add(a, labels[i + w]);
        }
    }
    adj
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Smallest first: join each small component to the neighbour with the longest shared boundary.
fn merge(
    mut labels: Vec<usize>,
    sizes: &[usize],
    w: usize,
    min_px: usize,
    cancel: &AtomicBool,
) -> Result<(Vec<usize>, usize), String> {
    let mut size = sizes.to_vec();
    let mut adj = adjacency(&labels, w, size.len());
    let mut parent: Vec<usize> = (0..size.len()).collect();
    let mut queue: BinaryHeap<Reverse<(usize, usize)>> = size
        .iter()
        .enumerate()
        .filter(|&(_, &s)| s < min_px)
        .map(|(i, &s)| Reverse((s, i)))
        .collect();
    let mut steps = 0usize;
    while let Some(Reverse((s, a))) = queue.pop() {
        steps += 1;
        if steps.is_multiple_of(1024) {
            crate::check(cancel)?;
        }
        if parent[a] != a || size[a] != s {
            continue;
        }
        let Some((&b, _)) = adj[a].iter().max_by_key(|&(&j, &len)| (len, Reverse(j))) else {
            continue;
        };
        // Keep the node with the larger map so that fewer edges move.
        let (keep, gone) = if adj[a].len() > adj[b].len() {
            (a, b)
        } else {
            (b, a)
        };
        parent[gone] = keep;
        size[keep] += size[gone];
        adj[keep].remove(&gone);
        for (j, len) in std::mem::take(&mut adj[gone]) {
            if j != keep {
                adj[j].remove(&gone);
                *adj[j].entry(keep).or_insert(0) += len;
                *adj[keep].entry(j).or_insert(0) += len;
            }
        }
        if size[keep] < min_px {
            queue.push(Reverse((size[keep], keep)));
        }
    }
    let mut id = vec![usize::MAX; size.len()];
    let mut count = 0;
    for l in &mut labels {
        let r = root(&mut parent, *l);
        if id[r] == usize::MAX {
            id[r] = count;
            count += 1;
        }
        *l = id[r];
    }
    Ok((labels, count))
}

/// Method A. The image border counts as a region boundary.
fn boundary(
    labels: &[usize],
    w: usize,
    h: usize,
    rotate: bool,
    cancel: &AtomicBool,
) -> Result<Vec<[f32; 2]>, String> {
    let n = w * h;
    let same = |i: usize, j: Option<usize>| j.filter(|&j| labels[j] == labels[i]);
    // One transform serves all regions: the nearest boundary pixel is always in the own region.
    let edge: Vec<bool> = (0..n)
        .map(|i| neighbours(i, w, h).iter().any(|&j| same(i, j).is_none()))
        .collect();
    let mut dist = distance(&edge, w, h);
    for _ in 0..SMOOTH_PASSES {
        crate::check(cancel)?;
        dist = (0..n)
            .map(|i| {
                let (mut sum, mut count) = (dist[i], 1.0);
                for j in neighbours(i, w, h) {
                    if let Some(j) = same(i, j) {
                        sum += dist[j];
                        count += 1.0;
                    }
                }
                sum / count
            })
            .collect();
    }

    let mut vectors = vec![[0.0f32; 2]; n];
    let mut queue = Vec::new();
    for i in 0..n {
        let [l, r, u, d] = neighbours(i, w, h).map(|j| dist[same(i, j).unwrap_or(i)]);
        let (gx, gy) = (r - l, d - u);
        let len = (gx * gx + gy * gy).sqrt();
        if len > 1e-4 {
            vectors[i] = [gx / len, gy / len];
            queue.push(i);
        }
    }
    // Ridges and one-pixel parts have no gradient: copy the nearest valid vector of the region.
    let mut head = 0;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        for j in neighbours(i, w, h) {
            if let Some(j) = same(i, j)
                && vectors[j] == [0.0; 2]
            {
                vectors[j] = vectors[i];
                queue.push(j);
            }
        }
    }
    for v in &mut vectors {
        if *v == [0.0; 2] {
            *v = [1.0, 0.0];
        }
        if rotate {
            // Clockwise on screen (y points down).
            *v = [-v[1], v[0]];
        }
    }
    Ok(vectors)
}

/// Exact Euclidean distance (Felzenszwalb). Each row needs a source at both ends.
fn distance(source: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut row = vec![0.0f32; w * h];
    for (out, src) in row.chunks_mut(w).zip(source.chunks(w)) {
        let mut d = 0.0;
        for x in 0..w {
            d = if src[x] { 0.0 } else { d + 1.0 };
            out[x] = d;
        }
        for x in (0..w).rev() {
            d = if src[x] { 0.0 } else { d + 1.0 };
            out[x] = out[x].min(d);
        }
    }
    let mut result = vec![0.0f32; w * h];
    let mut v = vec![0usize; h];
    let mut z = vec![0.0f32; h + 1];
    let mut f = vec![0.0f32; h];
    for x in 0..w {
        for y in 0..h {
            f[y] = row[y * w + x] * row[y * w + x];
        }
        let mut k = 0;
        v[0] = 0;
        z[0] = f32::NEG_INFINITY;
        z[1] = f32::INFINITY;
        for q in 1..h {
            let cross = |p: usize| {
                ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32
            };
            let mut s = cross(v[k]);
            while s <= z[k] {
                k -= 1;
                s = cross(v[k]);
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::INFINITY;
        }
        k = 0;
        for y in 0..h {
            while z[k + 1] < y as f32 {
                k += 1;
            }
            let d = y as f32 - v[k] as f32;
            result[y * w + x] = (d * d + f[v[k]]).sqrt();
        }
    }
    result
}

/// Method B. Dir_i is the principal axis of the region pixels.
fn skeleton(
    labels: &[usize],
    w: usize,
    h: usize,
    count: usize,
    seed: u64,
    cancel: &AtomicBool,
) -> Result<Vec<[f32; 2]>, String> {
    debug_assert_eq!(labels.len(), w * h);
    let mut m = vec![[0.0f64; 6]; count]; // n, x, y, xx, yy, xy
    for (i, &l) in labels.iter().enumerate() {
        let (x, y) = ((i % w) as f64, (i / w) as f64);
        for (sum, v) in m[l].iter_mut().zip([1.0, x, y, x * x, y * y, x * y]) {
            *sum += v;
        }
    }
    let dirs: Vec<[f32; 2]> = m
        .iter()
        .map(|&[n, x, y, xx, yy, xy]| {
            let a = xx / n - (x / n) * (x / n);
            let b = yy / n - (y / n) * (y / n);
            let c = xy / n - (x / n) * (y / n);
            // Round shapes have no main axis: use the x axis.
            if (a - b).hypot(2.0 * c) <= 1e-6 * (a + b) {
                return [1.0, 0.0];
            }
            let angle = 0.5 * (2.0 * c).atan2(a - b);
            [angle.cos() as f32, angle.sin() as f32]
        })
        .collect();

    // E_graph is a max cut: gain[i][j] is what opposite signs add over equal signs.
    let gain: Vec<Vec<(usize, f64)>> = adjacency(labels, w, count)
        .into_iter()
        .enumerate()
        .map(|(i, edges)| {
            edges
                .into_iter()
                .map(|(j, len)| {
                    let dot = dirs[i][0] * dirs[j][0] + dirs[i][1] * dirs[j][1];
                    let angle = dot.clamp(-1.0, 1.0).acos();
                    (j, len as f64 * (PI - 2.0 * angle) as f64)
                })
                .collect()
        })
        .collect();
    let signs = solve(&gain, seed, cancel)?;

    Ok(labels
        .iter()
        .map(|&l| {
            let s = if signs[l] { -1.0 } else { 1.0 };
            [dirs[l][0] * s, dirs[l][1] * s]
        })
        .collect())
}

/// `true` means C_i = -1.
fn solve(gain: &[Vec<(usize, f64)>], seed: u64, cancel: &AtomicBool) -> Result<Vec<bool>, String> {
    let n = gain.len();
    let score = |s: &[bool]| -> f64 {
        gain.iter()
            .enumerate()
            .flat_map(|(i, e)| {
                e.iter()
                    .map(move |&(j, g)| if s[i] != s[j] { g } else { 0.0 })
            })
            .sum()
    };
    let mut signs = vec![false; n];
    let mut best = (score(&signs), signs.clone());
    if n <= 16 {
        // Region 0 stays +1: a global flip does not change the energy.
        for bits in 1..1u32 << n.saturating_sub(1) {
            crate::check(cancel)?;
            for (i, s) in signs.iter_mut().enumerate().skip(1) {
                *s = bits >> (i - 1) & 1 == 1;
            }
            let value = score(&signs);
            if value > best.0 + 1e-6 {
                best = (value, signs.clone());
            }
        }
    } else {
        let mut rng = seed;
        for _ in 0..20 {
            signs.fill_with(|| next_random(&mut rng) & 1 == 1);
            loop {
                crate::check(cancel)?;
                let mut changed = false;
                for i in 0..n {
                    let delta: f64 = gain[i]
                        .iter()
                        .map(|&(j, g)| if signs[i] == signs[j] { g } else { -g })
                        .sum();
                    if delta > 1e-6 {
                        signs[i] = !signs[i];
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
            let value = score(&signs);
            if value > best.0 + 1e-6 {
                best = (value, signs.clone());
            }
        }
    }
    Ok(best.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal vertical strips: equal main directions and equal boundaries.
    fn strip_directions(strips: usize) -> Vec<[f32; 2]> {
        let (w, h) = (20 * strips, 60);
        let labels: Vec<usize> = (0..w * h).map(|i| i % w / 20).collect();
        let v = skeleton(&labels, w, h, strips, 1, &AtomicBool::new(false)).unwrap();
        (0..strips).map(|s| v[20 * s]).collect()
    }

    fn opposite(a: [f32; 2], b: [f32; 2]) -> bool {
        a[0] * b[0] + a[1] * b[1] < -0.99
    }

    #[test]
    fn at06_adjacent_regions_get_different_signs() {
        let d = strip_directions(2);
        assert!(opposite(d[0], d[1]));
    }

    #[test]
    fn at07_middle_region_differs_from_outer_regions() {
        let d = strip_directions(3);
        assert!(opposite(d[0], d[1]) && opposite(d[1], d[2]));
    }

    #[test]
    fn local_search_alternates_a_long_row() {
        let d = strip_directions(20);
        assert!(d.windows(2).all(|p| opposite(p[0], p[1])));
    }
}

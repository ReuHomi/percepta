use crate::{Project, check, rap};
use image::RgbImage;
use std::sync::atomic::AtomicBool;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

struct Sample {
    d: f32,
    x: f32,
    y: f32,
    nx: f32,
    ny: f32,
}

fn samples(line: &[[f32; 2]]) -> Vec<Sample> {
    let mut d = 0.;
    line.iter()
        .enumerate()
        .map(|(i, &[x, y])| {
            if i > 0 {
                d += (x - line[i - 1][0]).hypot(y - line[i - 1][1]);
            }
            let [a, b] = line[i.saturating_sub(1)];
            let [c, e] = line[(i + 1).min(line.len() - 1)];
            let len = (c - a).hypot(e - b).max(1e-6);
            Sample {
                d,
                x,
                y,
                nx: (b - e) / len,
                ny: (c - a) / len,
            }
        })
        .collect()
}

fn average(img: &RgbImage, samples: &[Sample], width: f32) -> [u8; 3] {
    let mut sum = [0u64; 3];
    let mut n = 0;
    let count = width.round().max(1.) as usize;
    for p in samples {
        for i in 0..count {
            let t = (i as f32 + 0.5) / count as f32 * width - width / 2.;
            let (x, y) = (p.x + p.nx * t, p.y + p.ny * t);
            if x >= 0.
                && y >= 0.
                && let Some(rgb) = img.get_pixel_checked(x as u32, y as u32)
            {
                for (s, v) in sum.iter_mut().zip(rgb.0) {
                    *s += v as u64;
                }
                n += 1;
            }
        }
    }
    sum.map(|s| ((s + n / 2) / n.max(1)) as u8)
}

struct Ribbon<'a> {
    points: &'a [Sample],
    length: f32,
    scale: f32,
    width: f32,
    closed: bool,
}
impl Ribbon<'_> {
    // 양쪽 가장자리를 호 길이 기준으로 보간한다. 끝점에서만 폭을 줄인다.
    fn edge(&self, d: f32, r: f32) -> (f32, f32) {
        let j = self
            .points
            .partition_point(|p| p.d < d)
            .clamp(1, self.points.len() - 1);
        let (a, b) = (&self.points[j - 1], &self.points[j]);
        let t = ((d - a.d) / (b.d - a.d).max(1e-6)).clamp(0., 1.);
        let u = if self.closed {
            1.
        } else {
            (d.min(self.length - d) / self.width).clamp(0., 1.)
        };
        let radius = r * u * u * (3. - 2. * u);
        let mix = |a: f32, b: f32| a + t * (b - a);
        (
            (mix(a.x, b.x) + radius * mix(a.nx, b.nx)) * self.scale,
            (mix(a.y, b.y) + radius * mix(a.ny, b.ny)) * self.scale,
        )
    }
    fn fill(&self, pix: &mut Pixmap, start: f32, end: f32, radius: f32, rgb: [u8; 3]) {
        let end = end.min(self.length);
        if end <= start {
            return;
        }
        let mut path = PathBuilder::new();
        let steps = ((end - start) / 1.5).ceil() as usize;
        for side in [1., -1.] {
            for i in 0..=steps {
                let t = if side > 0. { i } else { steps - i };
                let (x, y) = self.edge(
                    start + (end - start) * t as f32 / steps as f32,
                    radius * side,
                );
                if side > 0. && i == 0 {
                    path.move_to(x, y)
                } else {
                    path.line_to(x, y)
                }
            }
        }
        path.close();
        if let Some(path) = path.finish() {
            let mut paint = Paint::default();
            paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
            pix.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}

pub(crate) fn render(
    img: &RgbImage,
    (original_w, original_h): (u32, u32),
    p: &Project,
    lines: &[Vec<[f32; 2]>],
    frags: &[Vec<(f32, bool)>],
    cancel: &AtomicBool,
) -> Result<RgbImage, String> {
    let (w, h) = img.dimensions();
    let width = w.min(h) as f32 * p.lines.width_ratio;
    let scale = p.output.long_side as f32 / w.max(h) as f32;
    let size = |x: u32| {
        (x as f64 * p.output.long_side as f64 / original_w.max(original_h) as f64)
            .round()
            .max(1.) as u32
    };
    let (out_w, out_h) = (size(original_w), size(original_h));
    let mut pix = Pixmap::new(out_w, out_h).ok_or("출력 크기를 줄여 주세요.")?;
    pix.fill(tiny_skia::Color::from_rgba8(128, 128, 128, 255));
    let gap = (p.lines.gap_px * w.max(h) as f32 / 1024.).min(width * 0.5);
    for (line, parts) in lines.iter().zip(frags).rev() {
        check(cancel)?;
        if line.len() < 2 {
            continue;
        }
        let pts = samples(line);
        let last = pts.last().unwrap();
        let closed = (pts[0].x - last.x).hypot(pts[0].y - last.y) < width * 0.6;
        let ribbon = Ribbon {
            points: &pts,
            length: last.d,
            scale,
            width,
            closed,
        };
        ribbon.fill(&mut pix, 0., last.d, (width + gap) * 0.5, [128; 3]);
        let mut from = 0.;
        for pair in parts.chunks(2) {
            if from >= last.d {
                break;
            }
            let to = pair.last().unwrap().0;
            let a = pts.partition_point(|s| s.d < from).min(pts.len() - 1);
            let b = pts.partition_point(|s| s.d < to).max(a + 1);
            let (_, palette) = rap(average(img, &pts[a..b], width), p.color.degree);
            let mut paint = |l: f32, r: f32, k: usize| {
                ribbon.fill(&mut pix, l, r, (width - gap) * 0.5, palette[k])
            };
            for &(end, light) in pair {
                let k = if light { 2 } else { 0 };
                if p.output.symmetric {
                    let sixth = (end - from) / 6.;
                    paint(from, from + sixth, k);
                    paint(from + sixth, end - sixth, k + 1);
                    paint(end - sixth, end, k);
                } else {
                    let cut = from + (end - from) / 3.;
                    paint(from, cut, k);
                    paint(cut, end, k + 1);
                }
                from = end;
            }
        }
    }
    let mut rgba = pix.take();
    for i in 0..rgba.len() / 4 {
        rgba.copy_within(i * 4..i * 4 + 3, i * 3);
    }
    rgba.truncate(rgba.len() / 4 * 3);
    RgbImage::from_raw(out_w, out_h, rgba).ok_or_else(|| "출력 이미지 구성 오류".into())
}

#[test]
fn at05_straight() {
    let mut p = Project::default();
    p.output.long_side = 400;
    p.lines.width_ratio = 0.0375;
    p.lines.seglen_ratio = 4.;
    let rgb = [30, 60, 160];
    let src = RgbImage::from_pixel(400, 400, image::Rgb(rgb));
    let line = (0..=180).map(|x| [x as f32, 100.]).collect();
    let parts = (1..=6).map(|i| (30. * i as f32, i % 2 == 0)).collect();
    let out = render(
        &src,
        src.dimensions(),
        &p,
        &[line],
        &[parts],
        &AtomicBool::new(false),
    )
    .unwrap();
    let (_, pal) = rap(rgb, 180.);
    for i in 0..60 {
        assert_eq!(
            out.get_pixel(i + 60, 100).0,
            pal[[0, 1, 1, 2, 3, 3][i as usize / 10]]
        );
    }
}

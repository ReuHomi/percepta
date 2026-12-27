//! 공개 문서의 그림을 다시 만든다. 실험 도판은 연구 아이디어를 위한 독립 구현이다.
use image::{Rgb, RgbImage, imageops};
use percepta_core::{Project, export_png, generate, manual};
use std::{path::PathBuf, sync::atomic::AtomicBool};

// 수평 줄눈은 행의 위상과 관계없이 같은 y 좌표에 놓인다.
fn wall(offset: u32) -> RgbImage {
    RgbImage::from_fn(1024, 533, |x, y| {
        let row = y / 67;
        if y % 67 >= 64 {
            return Rgb([124, 124, 124]);
        }
        if ((x + offset * (row % 2)) / 64).is_multiple_of(2) {
            Rgb([22, 22, 22])
        } else {
            Rgb([246, 246, 246])
        }
    })
}

// 같은 점 격자 위에서 타원 경계의 부드러움만 바꾼다.
fn hole(soft: bool) -> RgbImage {
    RgbImage::from_fn(1024, 640, |x, y| {
        let (x, y) = (x as f32 - 511.5, y as f32 - 319.5);
        let r = (x / 210.).hypot(y / 132.);
        let t = if soft {
            ((r - 0.43) / 1.14).clamp(0., 1.)
        } else if r >= 1. {
            1.
        } else {
            0.
        };
        let dot = ((x + 16.).rem_euclid(32.) - 16.).hypot((y + 16.).rem_euclid(32.) - 16.);
        let g = t * t * (3. - 2. * t) * (dot - 7.5).clamp(0., 1.);
        Rgb([237., 219., 255.].map(|c| (c * g).round() as u8))
    })
}

// 달의 큰 명암 덩어리와 나비 날개의 미세한 선을 서로 다른 주파수 대역에 둔다.
fn hybrid() -> (RgbImage, RgbImage, RgbImage) {
    let moon = RgbImage::from_fn(1024, 768, |x, y| {
        let (x, y) = (x as f32 - 512., y as f32 - 384.);
        if (x - 25.).hypot(y) < 295. && (x - 154.).hypot(y + 93.) > 265. {
            Rgb([189, 191, 183])
        } else {
            Rgb([88, 103, 137])
        }
    });
    let wings = RgbImage::from_fn(1024, 768, |x, y| {
        let x = (x as f32 - 511.5).abs();
        let y = y as f32 - 383.5;
        let upper = ((x - 208.) / 226.).hypot((y + 113. + 0.48 * (x - 208.)) / 149.);
        let lower = ((x - 163.) / 155.).hypot((y - 134. - 0.45 * (x - 163.)) / 131.);
        let r = upper.min(lower);
        let theta = y.atan2(x);
        let vein = (theta * 16. + r * 1.8).sin().abs() < 0.115;
        let spot = ((x - 311.) / 55.).hypot((y + 167.) / 43.);
        let body = (x / 18.).hypot(y / 165.) < 1. || x.hypot(y + 173.) < 17.;
        let feeler = (-302. ..-165.).contains(&y) && (x - 0.005 * (y + 165.).powi(2)).abs() < 2.;
        let ink = body
            || feeler
            || (r < 1.
                && (r > 0.957
                    || vein
                    || (spot - 0.8).abs() < 0.12
                    || (r * 99. + (theta * 22.).sin()).cos() > 0.12));
        Rgb([if ink { 8 } else { 248 }; 3])
    });
    let mut blend = imageops::blur(&moon, 14.);
    let smooth = imageops::blur(&wings, 3.);
    for ((out, detail), base) in blend.pixels_mut().zip(wings.pixels()).zip(smooth.pixels()) {
        let difference = 0.66 * (detail[0] as f32 - base[0] as f32);
        out.0 = out.0.map(|v| (v as f32 + difference).round() as u8);
    }
    (moon, wings, blend)
}

fn main() -> Result<(), String> {
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "figures".into());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cancel = AtomicBool::new(false);
    let save =
        |name: &str, img: &RgbImage| export_png(&dir.join(format!("{name}.png")), img, &cancel);
    let mut project = Project::open(std::path::Path::new("poster.json"))?;
    let poster = generate(&project, &cancel)?;
    save("source", &poster.original)?;
    save("poster", &poster.image)?;
    project.output.symmetric = true;
    save("symmetric", &generate(&project, &cancel)?.image)?;
    project.output.symmetric = false;
    project.output.long_side = 1536;
    save("manual", &manual(&project, &cancel)?)?;
    for (name, offset) in [("wall", 32), ("aligned", 0)] {
        save(name, &wall(offset))?;
    }
    save("hole", &hole(true))?;
    save("hard", &hole(false))?;
    let (moon, wings, mixed) = hybrid();
    save("moon", &moon)?;
    save("wings", &wings)?;
    save("hybrid", &mixed)?;
    Ok(())
}

#[test]
fn mortar_is_horizontal_and_unchanged() {
    for offset in [0, 32] {
        let img = wall(offset);
        for (x, y, p) in img.enumerate_pixels() {
            assert_eq!(p.0 == [124; 3], y % 67 >= 64, "{x},{y}");
        }
    }
}

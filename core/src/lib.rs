#![forbid(unsafe_code)]
mod color;
pub use color::{lab, rap};
mod project;
pub use project::*;
mod experiments;
pub use experiments::{Experiment, Hole, Hybrid, Wall};
mod draw;
mod fragments;
mod lines;
mod regions;
use image::{ImageFormat, ImageReader, RgbImage, imageops};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("작업을 취소했습니다.".into())
    } else {
        Ok(())
    }
}

#[derive(Default)]
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub labels: Vec<usize>,
    pub vectors: Vec<[f32; 2]>,
    pub colors: Vec<[u8; 3]>,
    pub fragmented: bool,
}

pub struct ResultImage {
    /// Source preview, or the aligned near layer for a hybrid. Empty for procedural patterns.
    pub original: RgbImage,
    pub image: RgbImage,
    /// Only the streamline renderer supplies a segmentation field.
    pub field: Field,
    pub line_count: usize,
}

pub fn poster() -> RgbImage {
    RgbImage::from_fn(1024, 768, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let color = if y > 660. + 80. * (x / 210. - 1.1).sin() {
            [22, 45, 137]
        } else if y > 535. + 81. * (x / 185. + 0.8).sin() {
            [22, 171, 172]
        } else if y > 480. + 105. * (x / 170. - 2.4).sin() {
            [32, 69, 176]
        } else if y > 383. + 90. * (x / 170. + 0.8).sin() {
            [238, 102, 52]
        } else if (x - 630.).hypot(y - 257.) < 187. {
            [255, 224, 40]
        } else {
            [95, 60, 172]
        };
        image::Rgb(color)
    })
}

fn load(path: &Path) -> Result<RgbImage, String> {
    let reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err("PNG 또는 JPEG 이미지를 선택하세요.".into());
    }
    use image::ImageDecoder;
    let decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    if w.min(h) < 256 || w.max(h) > 4096 {
        return Err(format!(
            "이미지의 두 변은 각각 256~4096 px이어야 합니다. 현재 {w} × {h} px"
        ));
    }
    let decoded = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if !decoded.color().has_alpha() {
        return Ok(decoded.into_rgb8());
    }
    let rgba = decoded.into_rgba8();
    Ok(RgbImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|v| 255 - (((255 - v) as u16 * a as u16 + 127) / 255) as u8))
    }))
}

pub fn generate(p: &Project, cancel: &AtomicBool) -> Result<ResultImage, String> {
    p.validate()?;
    check(cancel)?;
    if let Some(study) = &p.experiment {
        return study.render(&p.output, cancel);
    }
    let original = if p.input == Path::new("@example") {
        poster()
    } else {
        load(&p.input)?
    };
    let mask = p.mask.as_deref().map(load).transpose()?;
    if mask
        .as_ref()
        .is_some_and(|m| m.dimensions() != original.dimensions())
    {
        return Err("원본과 마스크의 크기가 달라요.".into());
    }
    let (w, h) = original.dimensions();
    let scale = (1024. / w.max(h) as f32).min(1.);
    let (nw, nh) = (
        (w as f32 * scale).round() as u32,
        (h as f32 * scale).round() as u32,
    );
    let img = imageops::resize(&original, nw, nh, imageops::FilterType::Triangle);
    let mask = mask.map(|m| imageops::resize(&m, nw, nh, imageops::FilterType::Nearest));
    let field = regions::build(&img, mask.as_ref(), p, cancel)?;
    let width = nw.min(nh) as f32 * p.lines.width_ratio;
    let seg = width * p.lines.seglen_ratio;
    let mut paths = lines::trace(&field, width, seg, cancel)?;
    if paths.is_empty() {
        return Err("무늬를 넣을 긴 선이 없습니다. 무늬 크기나 세부 묘사를 줄여 보세요.".into());
    }
    // 유선의 위치는 고정하고 표본 순서만 바꾼다. 영역을 뒤집어도 이웃의 위치는 유지된다.
    for line in &mut paths {
        let [x, y] = line[0];
        let label = field.labels[y as usize * field.w + x as usize];
        if p.flow.reverse ^ p.flow.flipped_regions.contains(&label) {
            line.reverse()
        }
    }
    let parts = fragments::optimize(&paths, width, seg, cancel)?;
    let image = draw::render(&img, (w, h), p, &paths, &parts, cancel)?;
    check(cancel)?;
    Ok(ResultImage {
        original: img,
        image,
        field,
        line_count: paths.len(),
    })
}

pub fn export_png(path: &Path, img: &RgbImage, cancel: &AtomicBool) -> Result<(), String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    check(cancel)?;
    let mut png = buf.into_inner();
    // IHDR 직후 표준 sRGB 청크(렌더링 의도 0, 고정 CRC)를 넣는다.
    png.splice(
        33..33,
        [
            0, 0, 0, 1, b's', b'R', b'G', b'B', 0, 0xae, 0xce, 0x1c, 0xe9,
        ],
    );
    project::write_complete(path, &png)
}

pub fn manual(p: &Project, cancel: &AtomicBool) -> Result<RgbImage, String> {
    p.validate()?;
    if p.experiment.is_some() {
        return Err("원형 유선은 착시 실험과 함께 사용할 수 없습니다.".into());
    }
    let w = 1024;
    let h = 768;
    let width = p.lines.width_ratio * h as f32;
    let seg = width * p.lines.seglen_ratio;
    let image = RgbImage::from_fn(w, h, |x, y| {
        let n = (x / 256 + y / 256) % 2;
        image::Rgb(if n == 0 {
            [38, 48, 179]
        } else {
            [255, 221, 30]
        })
    });
    let mut lines = vec![];
    for y in 0..3 {
        for x in 0..4 {
            let mut r = 128. - width * 0.5;
            while r * std::f32::consts::TAU >= seg * 1.5 {
                let count = (r * std::f32::consts::TAU).round() as usize;
                let sign = if ((x + y) % 2 == 0) ^ p.flow.reverse {
                    1.
                } else {
                    -1.
                };
                lines.push(
                    (0..=count)
                        .map(|i| {
                            let a =
                                sign * i as f32 * std::f32::consts::TAU / count as f32 + r * 0.23;
                            [
                                128. + 256. * x as f32 + r * a.cos(),
                                128. + 256. * y as f32 + r * a.sin(),
                            ]
                        })
                        .collect(),
                );
                r -= width;
            }
        }
    }
    let frags = fragments::optimize(&lines, width, seg, cancel)?;
    draw::render(&image, (w, h), p, &lines, &frags, cancel)
}

//! Study dimensions are in a 1024-pixel-wide reference frame, independent of export size.
use crate::{Field, Output, ResultImage, check, load};
use image::{Rgb, RgbImage, imageops};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::atomic::AtomicBool};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Experiment {
    Wall(Wall),
    Hole(Hole),
    Hybrid(Hybrid),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Wall {
    pub tile: u32,
    pub offset: f32,
    pub mortar: u32,
    pub gray: u8,
}
impl Default for Wall {
    fn default() -> Self {
        Self {
            tile: 64,
            offset: 0.5,
            mortar: 3,
            gray: 124,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Hole {
    pub radius_x: f32,
    pub radius_y: f32,
    pub spacing: f32,
    pub softness: f32,
}
impl Default for Hole {
    fn default() -> Self {
        Self {
            radius_x: 210.,
            radius_y: 132.,
            spacing: 32.,
            softness: 1.14,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Hybrid {
    pub near: Option<PathBuf>,
    pub far: Option<PathBuf>,
    pub low: f32,
    pub high: f32,
    pub mix: f32,
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    pub angle: f32,
}
impl Default for Hybrid {
    fn default() -> Self {
        Self {
            near: None,
            far: None,
            low: 14.,
            high: 3.,
            mix: 0.66,
            x: 0.,
            y: 0.,
            zoom: 1.,
            angle: 0.,
        }
    }
}

impl Experiment {
    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Wall(w) => {
                if !(16..=160).contains(&w.tile)
                    || !(0.0..=1.).contains(&w.offset)
                    || !(1..=12).contains(&w.mortar)
                {
                    return Err("타일 크기 16~160, 이동 비율 0~1, 줄눈 1~12를 확인하세요.".into());
                }
            }
            Self::Hole(h) => {
                if !(40.0..=400.).contains(&h.radius_x)
                    || !(30.0..=280.).contains(&h.radius_y)
                    || !(12.0..=80.).contains(&h.spacing)
                    || !(0.0..=2.).contains(&h.softness)
                {
                    return Err(
                        "타원 반경 40~400 / 30~280, 간격 12~80, 번짐 0~2를 확인하세요.".into(),
                    );
                }
            }
            Self::Hybrid(h) => {
                if !(1.0..=32.).contains(&h.low)
                    || !(0.5..=12.).contains(&h.high)
                    || !(0.0..=2.).contains(&h.mix)
                    || !(-512.0..=512.).contains(&h.x)
                    || !(-512.0..=512.).contains(&h.y)
                    || !(0.5..=3.).contains(&h.zoom)
                    || !(-180.0..=180.).contains(&h.angle)
                {
                    return Err("저주파 흐림 1~32, 고주파 흐림 0.5~12, 혼합 0~2, 위치 ±512, 배율 0.5~3, 회전 ±180°를 확인하세요.".into());
                }
                if h.near
                    .iter()
                    .chain(&h.far)
                    .any(|p| p.as_os_str().is_empty() || p == std::path::Path::new("@example"))
                {
                    return Err("합성할 이미지 경로를 확인하세요.".into());
                }
            }
        }
        Ok(())
    }

    pub(crate) fn render(
        &self,
        output: &Output,
        cancel: &AtomicBool,
    ) -> Result<ResultImage, String> {
        let width = output.long_side.max(1024);
        let control = output.symmetric;
        let mut original = RgbImage::default();
        let mut image = match self {
            Self::Wall(w) => {
                let shift = if control {
                    0.
                } else {
                    w.tile as f32 * w.offset
                };
                raster(width, 533, cancel, |x, y| {
                    let row = y as u32 / (w.tile + w.mortar);
                    let v = if y as u32 % (w.tile + w.mortar) >= w.tile {
                        w.gray
                    } else if (((x + shift * (row % 2) as f32) as u32) / w.tile).is_multiple_of(2) {
                        22
                    } else {
                        246
                    };
                    Rgb([v; 3])
                })?
            }
            Self::Hole(h) => {
                let half = h.spacing * 0.5;
                let dist = |v: f32| (v + half).rem_euclid(h.spacing) - half;
                raster(width, 640, cancel, |x, y| {
                    let (x, y) = (x - 512., y - 320.);
                    let r = (x / h.radius_x).hypot(y / h.radius_y);
                    let t = if control || h.softness == 0. {
                        if r >= 1. { 1. } else { 0. }
                    } else {
                        ((r - (1. - 0.5 * h.softness)) / h.softness).clamp(0., 1.)
                    };
                    let dot = dist(x).hypot(dist(y));
                    let g = t * t * (3. - 2. * t) * (dot - h.spacing * 0.25 + 0.5).clamp(0., 1.);
                    Rgb([237., 219., 255.].map(|c| (c * g).round() as u8))
                })?
            }
            Self::Hybrid(h) => {
                let (near, mixed) = h.compose(width, control, cancel)?;
                original = near;
                mixed
            }
        };
        if output.long_side < width {
            let h = (image.height() * output.long_side + 512) / 1024;
            image = imageops::resize(
                &image,
                output.long_side,
                h.max(1),
                imageops::FilterType::Triangle,
            );
        }
        check(cancel)?;
        Ok(ResultImage {
            original,
            image,
            field: Field::default(),
            line_count: 0,
        })
    }
}

fn raster(
    width: u32,
    height: u32,
    cancel: &AtomicBool,
    pixel: impl Fn(f32, f32) -> Rgb<u8>,
) -> Result<RgbImage, String> {
    let mut img = RgbImage::new(width, (height * width + 512) / 1024);
    let step = 1024. / width as f32;
    for (y, row) in img.rows_mut().enumerate() {
        check(cancel)?;
        for (x, p) in row.enumerate() {
            *p = pixel((x as f32 + 0.5) * step, (y as f32 + 0.5) * step);
        }
    }
    Ok(img)
}

// Cover the 4:3 canvas without stretching. Clamp samples outside the rotated image.
fn sampler(src: &RgbImage, transform: Option<&Hybrid>) -> impl Fn(f32, f32) -> Rgb<u8> {
    let (ox, oy, zoom, angle) = transform.map_or((0., 0., 1., 0.), |h| (h.x, h.y, h.zoom, h.angle));
    let (sin, cos) = angle.to_radians().sin_cos();
    let (w, h) = (src.width() as f32, src.height() as f32);
    let scale = (w / 1024.).min(h / 768.) / zoom;
    move |x, y| {
        let (dx, dy) = (x - 512. - ox, y - 384. - oy);
        let u = (w * 0.5 - 0.5 + (dx * cos + dy * sin) * scale).clamp(0., w - 1.);
        let v = (h * 0.5 - 0.5 + (dy * cos - dx * sin) * scale).clamp(0., h - 1.);
        imageops::interpolate_bilinear(src, u, v).unwrap()
    }
}

impl Hybrid {
    fn compose(
        &self,
        width: u32,
        control: bool,
        cancel: &AtomicBool,
    ) -> Result<(RgbImage, RgbImage), String> {
        let far = match &self.far {
            Some(p) => load(p)?,
            None => Self::moon(),
        };
        let far = raster(1024, 768, cancel, sampler(&far, None))?;
        let low = imageops::blur(&far, self.low);
        check(cancel)?;
        let source = match &self.near {
            Some(p) => load(p)?,
            None => Self::wings(),
        };
        let sample = sampler(&source, Some(self));
        let near = raster(1024, 768, cancel, &sample)?;
        let base = sampler(&low, None);
        if control || self.mix == 0. {
            return Ok((near, raster(width, 768, cancel, base)?));
        }
        // Filter on the reference grid; at large export sizes sample the near detail at full resolution.
        let smooth = imageops::blur(&near, self.high);
        let blurred = sampler(&smooth, None);
        let mixed = raster(width, 768, cancel, |x, y| {
            let a = base(x, y);
            let b = sample(x, y);
            let c = blurred(x, y);
            Rgb(std::array::from_fn(|i| {
                (a[i] as f32 + self.mix * (b[i] as f32 - c[i] as f32)).round() as u8
            }))
        })?;
        Ok((near, mixed))
    }

    pub fn moon() -> RgbImage {
        RgbImage::from_fn(1024, 768, |x, y| {
            let (x, y) = (x as f32 - 512., y as f32 - 384.);
            if (x - 25.).hypot(y) < 295. && (x - 154.).hypot(y + 93.) > 265. {
                Rgb([189, 191, 183])
            } else {
                Rgb([88, 103, 137])
            }
        })
    }
    pub fn wings() -> RgbImage {
        RgbImage::from_fn(1024, 768, |x, y| {
            let x = (x as f32 - 511.5).abs();
            let y = y as f32 - 383.5;
            let upper = ((x - 208.) / 226.).hypot((y + 113. + 0.48 * (x - 208.)) / 149.);
            let lower = ((x - 163.) / 155.).hypot((y - 134. - 0.45 * (x - 163.)) / 131.);
            let r = upper.min(lower);
            let theta = y.atan2(x);
            let vein = (theta * 16. + r * 1.8).sin().abs() < 0.115;
            let spot = ((x - 311.) / 55.).hypot((y + 167.) / 43.);
            let body = (x / 18.).hypot(y / 165.) < 1. || x.hypot(y + 173.) < 17.;
            let feeler =
                (-302. ..-165.).contains(&y) && (x - 0.005 * (y + 165.).powi(2)).abs() < 2.;
            let ink = body
                || feeler
                || (r < 1.
                    && (r > 0.957
                        || vein
                        || (spot - 0.8).abs() < 0.12
                        || (r * 99. + (theta * 22.).sin()).cos() > 0.12));
            Rgb([if ink { 8 } else { 248 }; 3])
        })
    }
}

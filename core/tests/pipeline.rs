use image::{Rgb, RgbImage};
use percepta_core::{Project, export_png, generate};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};

fn dir(name: &str) -> PathBuf {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(&base).unwrap();
    let d = base.join(format!(
        "percepta-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&d).unwrap();
    d
}

#[test]
fn legacy_project_is_upgraded_only_on_save() {
    let d = dir("legacy");
    let file = d.join("legacy.json");
    let mut settings: serde_json::Value =
        serde_json::from_str(include_str!("../../poster.json")).unwrap();
    settings["format"] = "sai-project".into();
    settings["seed"] = 174.into();
    let bytes = serde_json::to_vec(&settings).unwrap();
    fs::write(&file, &bytes).unwrap();
    let project = Project::open(&file).unwrap();
    assert_eq!(project.seed, 174);
    assert_eq!(fs::read(&file).unwrap(), bytes);
    project.save(&file).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    settings["format"] = "percepta-project".into();
    assert_eq!(saved, settings);
    assert_eq!(Project::open(&file).unwrap(), project);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn at09_project_png_identical() {
    let d = dir("재현");
    let cancel = AtomicBool::new(false);
    let src = d.join("원본.png");
    let json = d.join("project.json");
    let png = d.join("결과.png");
    let input = RgbImage::from_fn(384, 256, |x, y| {
        Rgb(if (x as f32 - 184.).hypot(y as f32 - 128.) < 92. {
            [30, 60, 160]
        } else {
            [255, 220, 40]
        })
    });
    input.save(&src).unwrap();
    let mut p = Project::open(&src).unwrap();
    p.output.long_side = 768;
    p.seed = 194;
    p.flow.flipped_regions.push(1);
    p.save(&json).unwrap();
    let run = || {
        let saved = Project::open(&json).unwrap();
        assert_eq!(saved, p);
        let result = generate(&saved, &cancel).unwrap();
        assert!(result.line_count > 1);
        assert_eq!(result.image.dimensions(), (768, 512));
        export_png(&png, &result.image, &cancel).unwrap();
        assert_eq!(image::open(&png).unwrap().into_rgb8(), result.image);
        fs::read(&png).unwrap()
    };
    assert_eq!(run(), run());
    assert!(p.protect_input(&src).is_err());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn jpeg_mask_modes_and_reversal() {
    let d = dir("마스크");
    let cancel = AtomicBool::new(false);
    let src = d.join("입력.jpg");
    let mask = d.join("영역.png");
    RgbImage::from_pixel(256, 256, Rgb([30, 60, 160]))
        .save(&src)
        .unwrap();
    RgbImage::from_fn(256, 256, |x, _| Rgb([if x < 128 { 0 } else { 255 }; 3]))
        .save(&mask)
        .unwrap();
    let mut p = Project::open(&src).unwrap();
    p.mask = Some(mask.clone());
    p.output.long_side = 256;
    let render = |p: &Project| {
        let r = generate(p, &cancel).unwrap();
        assert_eq!(r.field.colors.len(), 2);
        assert_eq!(r.field.labels[127], 0);
        assert_eq!(r.field.labels[128], 1);
        r.image
    };
    let a = render(&p);
    p.flow.rotate90 = false;
    let b = render(&p);
    assert!(a != b);
    p.flow.method = "skeleton".into();
    let c = render(&p);
    assert!(c != b);
    p.flow.flipped_regions = vec![0];
    let f = render(&p);
    assert!(f != c);
    p.flow.reverse = true;
    assert!(render(&p) != f);
    p.flow.flipped_regions.push(1);
    assert!(render(&p) == c);
    p.output.symmetric = true;
    assert!(render(&p) != c);
    RgbImage::new(256, 300).save(&mask).unwrap();
    assert!(generate(&p, &cancel).is_err());
    p.mask = None;
    RgbImage::new(255, 256).save(&src).unwrap();
    assert!(generate(&p, &cancel).is_err());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn limits_and_cancel() {
    let mut p = Project::default();
    assert!(generate(&p, &AtomicBool::new(true)).is_err());
    p.output.long_side = 8193;
    assert!(p.validate().is_err());
    p.output.long_side = 8192;
    assert!(p.validate().is_ok());
    p.lines.width_ratio = f32::NAN;
    assert!(p.validate().is_err());
}

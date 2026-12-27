use image::{Rgb, RgbImage};
use percepta_core::{Experiment, Hole, Hybrid, Project, Wall, export_png, generate};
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

#[test]
fn mortar_is_horizontal_and_unchanged() {
    let mut p = Project::study(Experiment::Wall(Wall::default()));
    let cancel = AtomicBool::new(false);
    for control in [false, true] {
        p.output.symmetric = control;
        let img = generate(&p, &cancel).unwrap().image;
        assert_eq!(img.dimensions(), (1024, 533));
        for (x, y, pixel) in img.enumerate_pixels() {
            assert_eq!(pixel.0 == [124; 3], y % 67 >= 64, "{x},{y}");
        }
        assert_eq!(img.get_pixel(40, 0) == img.get_pixel(40, 67), control);
    }
}

#[test]
fn ellipse_control_and_scaling() {
    let cancel = AtomicBool::new(false);
    let mut p = Project::study(Experiment::Hole(Hole::default()));
    p.output.long_side = 2048;
    let soft = generate(&p, &cancel).unwrap().image;
    assert_eq!(soft.dimensions(), (2048, 1280));
    p.output.symmetric = true;
    let hard = generate(&p, &cancel).unwrap().image;
    assert!(soft != hard);
    assert_eq!(soft.get_pixel(0, 0), hard.get_pixel(0, 0));
    p.output.symmetric = false;
    p.experiment = Some(Experiment::Hole(Hole {
        softness: 0.,
        ..Default::default()
    }));
    assert!(generate(&p, &cancel).unwrap().image == hard);
}

#[test]
fn hybrid_sources_round_trip_and_color_detail() {
    let dir = dir("합성");
    let near = dir.join("near.png");
    let far = dir.join("far.png");
    RgbImage::from_pixel(384, 256, Rgb([100, 120, 140]))
        .save(&far)
        .unwrap();
    RgbImage::from_fn(256, 320, |x, _| Rgb([0, if x < 128 { 0 } else { 255 }, 0]))
        .save(&near)
        .unwrap();
    let h = Hybrid {
        near: Some(near.clone()),
        far: Some(far.clone()),
        angle: 4.,
        x: 30.,
        zoom: 1.2,
        ..Default::default()
    };
    let mut p = Project::study(Experiment::Hybrid(h));
    assert!(p.protect_input(&near).is_err() && p.protect_input(&far).is_err());
    let saved = dir.join("hybrid.json");
    p.save(&saved).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
    assert_eq!(json["experiment"]["near"], "near.png");
    assert_eq!(json["experiment"]["far"], "far.png");
    assert_eq!(Project::open(&saved).unwrap(), p);
    let cancel = AtomicBool::new(false);
    let mixed = generate(&p, &cancel).unwrap().image;
    p.output.symmetric = true;
    let base = generate(&p, &cancel).unwrap().image;
    assert!(
        base.pixels()
            .zip(mixed.pixels())
            .all(|(a, b)| a[0] == b[0] && a[2] == b[2])
    );
    assert!(mixed != base);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reject_invalid_study_settings_and_versions() {
    let mut p = Project::study(Experiment::Wall(Wall {
        tile: 0,
        ..Default::default()
    }));
    assert!(p.validate().is_err());
    p.experiment = Some(Experiment::Hybrid(Hybrid {
        zoom: f32::NAN,
        ..Default::default()
    }));
    assert!(p.validate().is_err());
    p.experiment = Some(Experiment::Hole(Default::default()));
    assert!(generate(&p, &AtomicBool::new(true)).is_err());
    p.version = 1;
    assert!(p.validate().is_err());
    p.version = 2;
    p.experiment = None;
    assert!(p.validate().is_err());
}

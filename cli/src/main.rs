use clap::Parser;
use percepta_core::{Experiment, Hole, Hybrid, Project, Wall, export_png, generate, manual, rap};
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

#[derive(Parser)]
#[command(about = "Percepta · 정지 이미지로 착시 만들기", version)]
struct Args {
    /// PNG, JPEG 또는 프로젝트 JSON (입력과 실험을 모두 생략하면 내장 포스터)
    input: Option<PathBuf>,
    /// 결과 PNG 경로
    #[arg(short, long, default_value = "result.png")]
    output: PathBuf,
    /// 프로젝트를 함께 저장할 경로
    #[arg(long)]
    save_project: Option<PathBuf>,
    /// 긴 변 픽셀 수 (최대 8192, 새 실험은 기본 1024)
    #[arg(long)]
    size: Option<u32>,
    /// 실험 선택: 카페 벽, 팽창 타원, 하이브리드 (저장된 실험은 JSON만 지정해도 됨)
    #[arg(long, value_enum)]
    experiment: Option<Mode>,
    /// 실험 비교군: 타일 정렬, 단단한 경계, 저주파만 표시 (--control=false로 해제)
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    control: Option<bool>,
    #[command(flatten, next_help_heading = "카페 벽 · wall")]
    wall: Option<WallArgs>,
    #[command(flatten, next_help_heading = "팽창 타원 · hole")]
    hole: Option<HoleArgs>,
    #[command(flatten, next_help_heading = "하이브리드 · hybrid")]
    hybrid: Option<HybridArgs>,
    #[command(flatten, next_help_heading = "유선과 색상")]
    regular: Option<RegularArgs>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Mode {
    Wall,
    Hole,
    Hybrid,
}

#[derive(clap::Args)]
struct WallArgs {
    /// 타일 크기 (16~160)
    #[arg(long)]
    tile: Option<u32>,
    /// 홀수 행 이동량 / 타일 폭 (0~1)
    #[arg(long)]
    offset: Option<f32>,
    /// 줄눈 두께 (1~12)
    #[arg(long)]
    mortar: Option<u32>,
    /// 줄눈 밝기 (0~255)
    #[arg(long)]
    gray: Option<u8>,
}

#[derive(clap::Args)]
struct HoleArgs {
    /// 가로 반지름 (40~400)
    #[arg(long)]
    radius_x: Option<f32>,
    /// 세로 반지름 (30~280)
    #[arg(long)]
    radius_y: Option<f32>,
    /// 점 간격 (12~80)
    #[arg(long)]
    spacing: Option<f32>,
    /// 경계 부드러움 (0~2)
    #[arg(long)]
    softness: Option<f32>,
}

#[derive(clap::Args)]
struct HybridArgs {
    /// 가까이서 볼 고주파 이미지 (PNG, JPEG)
    #[arg(long)]
    near: Option<PathBuf>,
    /// 멀리서 볼 저주파 이미지 (PNG, JPEG)
    #[arg(long)]
    far: Option<PathBuf>,
    /// 저주파 추출용 흐림 (1~32)
    #[arg(long)]
    low: Option<f32>,
    /// 고주파 추출용 흐림 (0.5~12)
    #[arg(long)]
    high: Option<f32>,
    /// 고주파 혼합량 (0~2)
    #[arg(long)]
    mix: Option<f32>,
    /// 가로 이동 (-512~512)
    #[arg(long, allow_negative_numbers = true)]
    x: Option<f32>,
    /// 세로 이동 (-512~512)
    #[arg(long, allow_negative_numbers = true)]
    y: Option<f32>,
    /// 확대 배율 (0.5~3)
    #[arg(long)]
    zoom: Option<f32>,
    /// 회전 각도 (-180~180)
    #[arg(long, allow_negative_numbers = true)]
    angle: Option<f32>,
}

#[derive(clap::Args, Default)]
struct RegularArgs {
    /// 원본과 크기가 같은 영역 마스크
    #[arg(long)]
    mask: Option<PathBuf>,
    /// 흐름: 경계를 따라, 경계를 가로질러, 모양을 따라
    #[arg(long,value_parser=["along","across","shape"])]
    flow: Option<String>,
    /// 모든 방향 뒤집기
    #[arg(long)]
    reverse: bool,
    /// 지정 영역 뒤집기 (0부터, 쉼표로 구분)
    #[arg(long, value_delimiter = ',')]
    flip: Vec<usize>,
    /// 선 폭 / 짧은 변 (0.006~0.04)
    #[arg(long)]
    width: Option<f32>,
    /// 무늬 길이 / 선 폭 (3~8)
    #[arg(long)]
    segment: Option<f32>,
    /// 구분선 폭 (1~2)
    #[arg(long)]
    gap: Option<f32>,
    /// 색상 회전 각도 (90~270)
    #[arg(long)]
    degree: Option<f32>,
    /// 분할 색 수 (3~24)
    #[arg(long)]
    colors: Option<usize>,
    /// 최소 영역 비율 (0.002~0.1)
    #[arg(long)]
    min_area: Option<f32>,
    /// 난수 시드
    #[arg(long)]
    seed: Option<u64>,
    /// 대칭 비교 이미지
    #[arg(long)]
    symmetric: bool,
    /// 수동 원형 벡터장 시험 이미지
    #[arg(long,conflicts_with_all=["input","mask","save_project","flow","flip","colors","min_area","seed"])]
    manual: bool,
    /// 입력 색상의 네 가지 무늬 색 출력 (예: 30,60,160)
    #[arg(long,value_delimiter=',',num_args=1..=3)]
    rgb: Vec<u8>,
}

fn configure_experiment(args: &Args, p: &mut Project) -> Result<(), String> {
    if let Some(mode) = args.experiment {
        if args.input.is_none() {
            *p = Project::study(match mode {
                Mode::Wall => Experiment::Wall(Wall::default()),
                Mode::Hole => Experiment::Hole(Hole::default()),
                Mode::Hybrid => Experiment::Hybrid(Hybrid::default()),
            });
        } else if !matches!(
            (mode, &p.experiment),
            (Mode::Wall, Some(Experiment::Wall(_)))
                | (Mode::Hole, Some(Experiment::Hole(_)))
                | (Mode::Hybrid, Some(Experiment::Hybrid(_)))
        ) {
            return Err("--experiment에는 입력을 생략하거나 같은 종류의 실험 JSON을 지정하세요. 하이브리드 사진은 --near, --far로 지정하세요.".into());
        }
    }
    if p.experiment.is_some() && args.regular.is_some() {
        return Err(
            "실험에는 유선·색상 옵션을 쓸 수 없습니다. 비교군은 --control로 지정하세요.".into(),
        );
    }
    if let Some(control) = args.control {
        if p.experiment.is_none() {
            return Err(
                "--control은 실험 전용입니다. 유선 대칭 비교에는 --symmetric을 쓰세요.".into(),
            );
        }
        p.output.symmetric = control;
    }
    if let Some(v) = &args.wall {
        let Some(Experiment::Wall(w)) = &mut p.experiment else {
            return Err(
                "카페 벽 옵션에는 --experiment wall 또는 카페 벽 JSON이 필요합니다.".into(),
            );
        };
        w.tile = v.tile.unwrap_or(w.tile);
        w.offset = v.offset.unwrap_or(w.offset);
        w.mortar = v.mortar.unwrap_or(w.mortar);
        w.gray = v.gray.unwrap_or(w.gray);
    }
    if let Some(v) = &args.hole {
        let Some(Experiment::Hole(h)) = &mut p.experiment else {
            return Err(
                "팽창 타원 옵션에는 --experiment hole 또는 팽창 타원 JSON이 필요합니다.".into(),
            );
        };
        h.radius_x = v.radius_x.unwrap_or(h.radius_x);
        h.radius_y = v.radius_y.unwrap_or(h.radius_y);
        h.spacing = v.spacing.unwrap_or(h.spacing);
        h.softness = v.softness.unwrap_or(h.softness);
    }
    if let Some(v) = &args.hybrid {
        let Some(Experiment::Hybrid(h)) = &mut p.experiment else {
            return Err(
                "하이브리드 옵션에는 --experiment hybrid 또는 하이브리드 JSON이 필요합니다.".into(),
            );
        };
        if let Some(path) = &v.near {
            h.near = Some(std::path::absolute(path).map_err(|e| e.to_string())?);
        }
        if let Some(path) = &v.far {
            h.far = Some(std::path::absolute(path).map_err(|e| e.to_string())?);
        }
        h.low = v.low.unwrap_or(h.low);
        h.high = v.high.unwrap_or(h.high);
        h.mix = v.mix.unwrap_or(h.mix);
        h.x = v.x.unwrap_or(h.x);
        h.y = v.y.unwrap_or(h.y);
        h.zoom = v.zoom.unwrap_or(h.zoom);
        h.angle = v.angle.unwrap_or(h.angle);
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args = Args::parse();
    let mut p = args
        .input
        .as_deref()
        .map(Project::open)
        .transpose()?
        .unwrap_or_default();
    configure_experiment(&args, &mut p)?;
    let regular = args.regular.unwrap_or_default();
    if let Some(mask) = regular.mask {
        p.mask = Some(std::path::absolute(mask).map_err(|e| e.to_string())?);
    }
    if let Some(flow) = regular.flow {
        p.flow.method = if flow == "shape" {
            "skeleton"
        } else {
            "boundary"
        }
        .into();
        p.flow.rotate90 = flow == "along";
    }
    if let Some(v) = regular.width {
        p.lines.width_ratio = v;
    }
    if let Some(v) = regular.segment {
        p.lines.seglen_ratio = v;
    }
    if let Some(v) = regular.gap {
        p.lines.gap_px = v;
    }
    if let Some(v) = regular.degree {
        p.color.degree = v;
    }
    if let Some(v) = regular.colors {
        p.regions.colors = v;
    }
    if let Some(v) = regular.min_area {
        p.regions.min_area = v;
    }
    if let Some(v) = regular.seed {
        p.seed = v;
    }
    if let Some(v) = args.size {
        p.output.long_side = v;
    }
    p.output.symmetric |= regular.symmetric;
    p.flow.reverse ^= regular.reverse;
    if !regular.flip.is_empty() {
        p.flow.flipped_regions = regular.flip;
    }
    p.validate()?;
    if !regular.rgb.is_empty() {
        let rgb = regular
            .rgb
            .try_into()
            .map_err(|_| "빨강, 초록, 파랑 세 값을 입력하세요.")?;
        let (k, colors) = rap(rgb, p.color.degree);
        println!("색 위치 {k} · {colors:?}");
        return Ok(());
    }
    if !args
        .output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err("출력 확장자는 .png여야 합니다.".into());
    }
    if let Some(path) = &args.save_project
        && !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        return Err("프로젝트 확장자는 .json이어야 합니다.".into());
    }
    p.protect_input(&args.output)?;
    eprintln!("주의: 이 무늬는 어지러움을 유발할 수 있습니다. 불편하면 감상을 중단하세요.");
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let image = if regular.manual {
        manual(&p, &cancel)?
    } else {
        let r = generate(&p, &cancel)?;
        if p.experiment.is_none() {
            if r.field.fragmented {
                eprintln!("작은 영역이 많아 착시 효과가 약할 수 있습니다.");
            }
            println!("영역 {}개 · 유선 {}개", r.field.colors.len(), r.line_count);
        }
        r.image
    };
    println!(
        "{} × {} px · 변환 {:.3}초",
        image.width(),
        image.height(),
        start.elapsed().as_secs_f64()
    );
    export_png(&args.output, &image, &cancel)?;
    if let Some(path) = args.save_project {
        p.save(&path)?;
    }
    println!("저장 완료: {}", args.output.display());
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("오류: {e}");
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(p: &mut Project, flags: &str) -> Result<(), String> {
        let args =
            Args::try_parse_from(std::iter::once("percepta-cli").chain(flags.split_whitespace()))
                .map_err(|e| e.to_string())?;
        configure_experiment(&args, p)
    }

    #[test]
    fn edit_saved_experiment_without_resetting_it() {
        let mut p = Project::default();
        apply(&mut p, "--experiment wall --tile 96 --control").unwrap();
        assert_eq!((p.version, p.output.long_side), (2, 1024));
        assert!(p.output.symmetric);
        p.output.long_side = 1536;
        apply(&mut p, "wall.json --offset 0.25 --control=false").unwrap();
        assert_eq!(p.output.long_side, 1536);
        assert!(!p.output.symmetric);
        let Some(Experiment::Wall(w)) = p.experiment else {
            panic!()
        };
        assert_eq!((w.tile, w.offset), (96, 0.25));
    }

    #[test]
    fn hybrid_allows_one_source_and_negative_transforms() {
        let mut p = Project::default();
        apply(
            &mut p,
            "--experiment hybrid --near detail.png --x -3 --angle -25",
        )
        .unwrap();
        let Some(Experiment::Hybrid(h)) = p.experiment else {
            panic!()
        };
        assert!(h.near.unwrap().is_absolute());
        assert!(h.far.is_none());
        assert_eq!((h.x, h.angle), (-3., -25.));
    }

    #[test]
    fn isolate_mode_specific_options() {
        let mut p = Project::default();
        apply(&mut p, "--symmetric --flow along").unwrap();
        assert!(apply(&mut p, "--control").is_err());
        assert!(apply(&mut p, "--tile 48").is_err());
        apply(&mut p, "--experiment hole --radius-x 160 --spacing 24").unwrap();
        for flags in [
            "hole.json --symmetric",
            "hole.json --mask m.png",
            "hole.json --near x.png",
            "hole.json --experiment wall",
        ] {
            assert!(apply(&mut p, flags).is_err(), "{flags}");
        }
    }
}

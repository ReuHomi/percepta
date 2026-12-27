use clap::Parser;
use percepta_core::{Project, export_png, generate, manual, rap};
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

#[derive(Parser)]
#[command(about = "Percepta · 움직이는 듯한 정지 이미지 만들기", version)]
struct Args {
    /// PNG, JPEG 또는 프로젝트 JSON (생략하면 내장 포스터)
    input: Option<PathBuf>,
    /// 결과 PNG 경로
    #[arg(short, long, default_value = "result.png")]
    output: PathBuf,
    /// 프로젝트를 함께 저장할 경로
    #[arg(long)]
    save_project: Option<PathBuf>,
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
    /// 긴 변 픽셀 수 (최대 8192)
    #[arg(long)]
    size: Option<u32>,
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

fn run() -> Result<(), String> {
    let args = Args::parse();
    let mut p = args
        .input
        .as_deref()
        .map(Project::open)
        .transpose()?
        .unwrap_or_default();
    if let Some(mask) = args.mask {
        p.mask = Some(std::path::absolute(mask).map_err(|e| e.to_string())?);
    }
    if let Some(flow) = args.flow {
        p.flow.method = if flow == "shape" {
            "skeleton"
        } else {
            "boundary"
        }
        .into();
        p.flow.rotate90 = flow == "along";
    }
    if let Some(v) = args.width {
        p.lines.width_ratio = v;
    }
    if let Some(v) = args.segment {
        p.lines.seglen_ratio = v;
    }
    if let Some(v) = args.gap {
        p.lines.gap_px = v;
    }
    if let Some(v) = args.degree {
        p.color.degree = v;
    }
    if let Some(v) = args.colors {
        p.regions.colors = v;
    }
    if let Some(v) = args.min_area {
        p.regions.min_area = v;
    }
    if let Some(v) = args.seed {
        p.seed = v;
    }
    if let Some(v) = args.size {
        p.output.long_side = v;
    }
    p.output.symmetric |= args.symmetric;
    p.flow.reverse ^= args.reverse;
    if !args.flip.is_empty() {
        p.flow.flipped_regions = args.flip;
    }
    p.validate()?;
    if !args.rgb.is_empty() {
        let rgb = args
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
    let image = if args.manual {
        manual(&p, &cancel)?
    } else {
        let r = generate(&p, &cancel)?;
        if r.field.fragmented {
            eprintln!("작은 영역이 많아 착시 효과가 약할 수 있습니다.");
        }
        println!("영역 {}개 · 유선 {}개", r.field.colors.len(), r.line_count);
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

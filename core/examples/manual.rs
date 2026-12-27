use percepta_core::{Project, manual};
use std::sync::atomic::AtomicBool;
fn main() -> Result<(), String> {
    let mut p = Project::default();
    p.output.long_side = 1536;
    let mut args = std::env::args().skip(1);
    if let Some(v) = args.next() {
        p.lines.width_ratio = v.parse().map_err(|_| "선 폭 비율 오류")?;
    }
    if let Some(v) = args.next() {
        p.lines.seglen_ratio = v.parse().map_err(|_| "무늬 길이 오류")?;
    }
    manual(&p, &AtomicBool::new(false))?
        .save("manual.png")
        .map_err(|e| e.to_string())
}

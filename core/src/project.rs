use crate::Experiment;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub format: String,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experiment: Option<Experiment>,
    pub input: PathBuf,
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<PathBuf>,
    pub regions: Regions,
    pub flow: Flow,
    pub lines: Lines,
    pub color: Color,
    pub output: Output,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Regions {
    pub colors: usize,
    pub min_area: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Flow {
    pub method: String,
    pub rotate90: bool,
    pub flipped_regions: Vec<usize>,
    #[serde(default)]
    pub reverse: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lines {
    pub width_ratio: f32,
    pub seglen_ratio: f32,
    pub gap_px: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Color {
    pub degree: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Output {
    pub long_side: u32,
    #[serde(default)]
    pub symmetric: bool,
}

const FORMAT: &str = "percepta-project";

impl Default for Project {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: 1,
            experiment: None,
            input: "@example".into(),
            seed: 1,
            mask: None,
            regions: Regions {
                colors: 8,
                min_area: 0.01,
            },
            flow: Flow {
                method: "boundary".into(),
                rotate90: true,
                flipped_regions: vec![],
                reverse: false,
            },
            lines: Lines {
                width_ratio: 0.014,
                seglen_ratio: 4.4,
                gap_px: 1.,
            },
            color: Color { degree: 180. },
            output: Output {
                long_side: 4096,
                symmetric: false,
            },
        }
    }
}

// 저장 도중 앱을 닫거나 디스크가 가득 차도 기존 파일을 훼손하지 않는다.
pub(crate) fn write_complete(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let tmp = path.with_extension(format!("{}.percepta-tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let write = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = write.and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(format!("저장하지 못했습니다: {e}"));
    }
    Ok(())
}

impl Project {
    pub fn study(experiment: Experiment) -> Self {
        Self {
            experiment: Some(experiment),
            version: 2,
            output: Output {
                long_side: 1024,
                symmetric: false,
            },
            ..Self::default()
        }
    }

    fn source_paths(&self) -> impl Iterator<Item = &PathBuf> {
        let hybrid = match &self.experiment {
            Some(Experiment::Hybrid(h)) => [h.far.as_ref(), h.near.as_ref()],
            _ => [None, None],
        };
        std::iter::once(&self.input)
            .chain(&self.mask)
            .chain(hybrid.into_iter().flatten())
    }

    fn source_paths_mut(&mut self) -> impl Iterator<Item = &mut PathBuf> {
        let hybrid = match &mut self.experiment {
            Some(Experiment::Hybrid(h)) => [h.far.as_mut(), h.near.as_mut()],
            _ => [None, None],
        };
        std::iter::once(&mut self.input)
            .chain(&mut self.mask)
            .chain(hybrid.into_iter().flatten())
    }

    pub fn protect_input(&self, path: &Path) -> Result<(), String> {
        if let Ok(dest) = path.canonicalize()
            && self
                .source_paths()
                .any(|p| p.canonicalize().is_ok_and(|x| x == dest))
        {
            return Err("원본과 마스크를 보호하려면 다른 경로를 선택하세요.".into());
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.format != FORMAT || self.version != if self.experiment.is_some() { 2 } else { 1 } {
            return Err("지원하지 않는 프로젝트 형식입니다.".into());
        }
        if let Some(study) = &self.experiment {
            if self.mask.is_some() || self.input != Path::new("@example") {
                return Err(
                    "착시 실험은 일반 이미지나 마스크 대신 실험별 입력을 사용합니다.".into(),
                );
            }
            study.validate()?;
        }
        if self.input.as_os_str().is_empty()
            || !matches!(self.flow.method.as_str(), "boundary" | "skeleton")
            || !(3..=24).contains(&self.regions.colors)
            || !(0.002..=0.1).contains(&self.regions.min_area)
            || !(0.006..=0.04).contains(&self.lines.width_ratio)
            || !(3.0..=8.).contains(&self.lines.seglen_ratio)
            || !(1.0..=2.).contains(&self.lines.gap_px)
            || !(90.0..=270.).contains(&self.color.degree)
            || !(1..=8192).contains(&self.output.long_side)
        {
            return Err("프로젝트의 입력, 흐름 또는 설정 범위를 확인하세요.".into());
        }
        Ok(())
    }
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut p = if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        {
            let data = fs::read(path).map_err(|e| e.to_string())?;
            let mut p: Self = serde_json::from_slice(&data)
                .map_err(|e| format!("프로젝트를 읽을 수 없습니다: {e}"))?;
            // Version 1 predates the rename. Upgrade in memory only until the user saves.
            if p.format == "sai-project" && p.version == 1 {
                p.format = FORMAT.into();
            }
            p.validate()?;
            let base = path.parent().unwrap_or(Path::new("."));
            for source in p.source_paths_mut() {
                if source != Path::new("@example") {
                    *source = base.join(&*source);
                }
            }
            p
        } else {
            Self {
                input: path.into(),
                ..Self::default()
            }
        };
        for source in p.source_paths_mut() {
            if source != Path::new("@example") {
                *source = std::path::absolute(&*source).map_err(|e| e.to_string())?;
            }
        }
        Ok(p)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        self.protect_input(path)?;
        let mut p = self.clone();
        let base = std::path::absolute(path).map_err(|e| e.to_string())?;
        if let Some(dir) = base.parent() {
            for item in p.source_paths_mut() {
                if let Ok(rel) = item.strip_prefix(dir) {
                    *item = rel.to_owned()
                }
            }
        }
        write_complete(
            path,
            &serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?,
        )
    }
}

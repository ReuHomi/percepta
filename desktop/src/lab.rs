use super::{ACCENT, Experiment, MUTED, PathBuf, Project, RichText, Studio, Ui, caption};
use egui::{Button, Slider};
use percepta_core::Wall;

const MODES: [&str; 4] = ["유선 착시", "카페 벽", "팽창 타원", "하이브리드"];

pub fn index(p: &Project) -> usize {
    match p.experiment {
        None => 0,
        Some(Experiment::Wall(_)) => 1,
        Some(Experiment::Hole(_)) => 2,
        Some(Experiment::Hybrid(_)) => 3,
    }
}

pub fn preset(id: usize) -> Project {
    match id {
        1 => Project::study(Experiment::Wall(Default::default())),
        2 => Project::study(Experiment::Hole(Default::default())),
        3 => Project::study(Experiment::Hybrid(Default::default())),
        _ => Project::default(),
    }
}

pub fn tabs(p: &Project) -> [&'static str; 3] {
    match p.experiment {
        None => ["착시", "원본", "대칭 비교"],
        Some(Experiment::Wall(_)) => ["엇갈린 타일", "", "정렬 비교"],
        Some(Experiment::Hole(_)) => ["부드러운 경계", "", "선명한 경계"],
        Some(Experiment::Hybrid(_)) => ["합성", "근경 원본", "저주파만"],
    }
}

impl Studio {
    pub(super) fn select_project(&mut self, p: Project) {
        let old = index(&self.project);
        if old != index(&p) {
            self.sessions[old] = Some(self.project.clone());
        }
        self.project = p;
        self.original = false;
        self.guides = false;
        self.distance = 0;
        self.schedule();
    }

    pub(super) fn modes(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("착시 실험실").strong().size(19.));
        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
        for row in 0..2 {
            ui.horizontal(|ui| {
                for id in [row * 2, row * 2 + 1] {
                    let selected = index(&self.project) == id;
                    if ui
                        .add_sized([width, 32.], Button::new(MODES[id]).selected(selected))
                        .clicked()
                        && !selected
                    {
                        let next = self.sessions[id].take().unwrap_or_else(|| preset(id));
                        self.select_project(next);
                    }
                }
            });
        }
        ui.separator();
    }

    pub(super) fn study_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| match &self.project.experiment {
            Some(Experiment::Wall(_)) => {
                ui.checkbox(&mut self.guides, "수평 기준선")
                    .on_hover_text("기준선은 PNG에 포함되지 않습니다.");
                caption(ui, "두 조건의 줄눈 높이를 비교하세요.");
            }
            Some(Experiment::Hole(_)) => caption(ui, "같은 점 격자에서 타원의 경계만 바꿔 보세요."),
            Some(Experiment::Hybrid(_)) => {
                caption(ui, "거리 미리보기");
                for (i, label) in ["전체", "1/4", "1/12"].iter().enumerate() {
                    if ui.selectable_value(&mut self.distance, i, *label).clicked() {
                        self.original = false;
                    }
                }
            }
            None => {}
        });
    }
}

pub fn rulers(ui: &Ui, rect: egui::Rect, w: &Wall) {
    let mut y = w.tile as f32 + w.mortar as f32 * 0.5;
    while y < 533. {
        ui.painter().hline(
            rect.x_range(),
            rect.top() + rect.height() * y / 533.,
            (1.2, ACCENT),
        );
        y += (w.tile + w.mortar) as f32;
    }
}

fn layer(ui: &mut Ui, label: &str, path: &mut Option<PathBuf>, fallback: &str) {
    ui.horizontal(|ui| {
        if ui.button(label).clicked()
            && let Some(file) = rfd::FileDialog::new()
                .add_filter("이미지", &["png", "jpg", "jpeg"])
                .pick_file()
        {
            *path = Some(file);
        }
        if path.is_some() && ui.small_button("내장 복원").clicked() {
            *path = None;
        }
    });
    let name = path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy())
        .unwrap_or_else(|| fallback.into());
    ui.add(egui::Label::new(RichText::new(name).color(MUTED).size(13.)).truncate());
}

pub fn settings(ui: &mut Ui, study: &mut Experiment) {
    match study {
        Experiment::Wall(w) => {
            caption(ui, "타일 한 변");
            ui.add(Slider::new(&mut w.tile, 16..=160).suffix(" px"));
            caption(ui, "홀수 행 이동 · 타일 비율");
            ui.add(Slider::new(&mut w.offset, 0.0..=1.).custom_formatter(|v, _| format!("{v:.2}")));
            caption(ui, "줄눈 두께");
            ui.add(Slider::new(&mut w.mortar, 1..=12).suffix(" px"));
            caption(ui, "줄눈 밝기");
            ui.add(Slider::new(&mut w.gray, 0..=255));
        }
        Experiment::Hole(h) => {
            caption(ui, "가로 반지름");
            ui.add(Slider::new(&mut h.radius_x, 40.0..=400.).suffix(" px"));
            caption(ui, "세로 반지름");
            ui.add(Slider::new(&mut h.radius_y, 30.0..=280.).suffix(" px"));
            caption(ui, "점 간격");
            ui.add(Slider::new(&mut h.spacing, 12.0..=80.).suffix(" px"));
            caption(ui, "경계 번짐");
            ui.add(
                Slider::new(&mut h.softness, 0.0..=2.).custom_formatter(|v, _| format!("{v:.2}")),
            );
        }
        Experiment::Hybrid(h) => {
            layer(ui, "원경 열기 · 큰 형태", &mut h.far, "내장 · 초승달");
            layer(ui, "근경 열기 · 세부선", &mut h.near, "내장 · 나비");
            if ui
                .add_enabled(
                    h.far.is_some() && h.near.is_some(),
                    Button::new("두 이미지 맞바꾸기").small(),
                )
                .on_disabled_hover_text("사용자 이미지 두 장을 모두 지정한 뒤 사용하세요.")
                .clicked()
            {
                std::mem::swap(&mut h.near, &mut h.far);
            }
            caption(ui, "원경 흐림");
            ui.add(Slider::new(&mut h.low, 1.0..=32.).suffix(" px"));
            caption(ui, "근경 세부선 추출 반경");
            ui.add(Slider::new(&mut h.high, 0.5..=12.).suffix(" px"));
            caption(ui, "근경 혼합량");
            ui.add(Slider::new(&mut h.mix, 0.0..=2.).custom_formatter(|v, _| format!("{v:.2}")));
            ui.collapsing("근경 정렬 · 위치, 배율, 회전", |ui| {
                for (label, v) in [("가로 이동", &mut h.x), ("세로 이동", &mut h.y)] {
                    caption(ui, label);
                    ui.add(Slider::new(v, -512.0..=512.).suffix(" px"));
                }
                caption(ui, "배율");
                ui.add(
                    Slider::new(&mut h.zoom, 0.5..=3.)
                        .custom_formatter(|v, _| format!("{v:.2}"))
                        .suffix(" 배"),
                );
                caption(ui, "회전");
                ui.add(Slider::new(&mut h.angle, -180.0..=180.).suffix("°"));
                if ui.small_button("정렬 초기화").clicked() {
                    (h.x, h.y, h.zoom, h.angle) = (0., 0., 1., 0.);
                }
            });
        }
    }
    caption(ui, "크기와 위치는 가로 1024 px 기준입니다.");
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use egui::{
    Align, Align2, Button, Color32, Context, FontId, Frame, Layout, Panel, RichText, Stroke,
    TextureHandle, Ui, vec2,
};
use percepta_core::{Experiment, Project, ResultImage, export_png, generate};
mod lab;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

const CANVAS: Color32 = Color32::from_rgb(17, 20, 26);
const BAR: Color32 = Color32::from_rgb(28, 32, 41);
const ACCENT: Color32 = Color32::from_rgb(116, 230, 204);
const MUTED: Color32 = Color32::from_rgb(172, 182, 201);
const WARN: Color32 = Color32::from_rgb(255, 192, 117);
const INK: Color32 = Color32::from_rgb(13, 39, 38);

fn theme(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windows = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "C:/Windows".into());
    for path in [
        windows.join("Fonts/malgun.ttf"),
        "/System/Library/Fonts/AppleSDGothicNeo.ttc".into(),
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".into(),
        "/usr/share/fonts/truetype/nanum/NanumGothic.ttf".into(),
    ] {
        if let Ok(data) = std::fs::read(path) {
            fonts
                .font_data
                .insert("korean".into(), egui::FontData::from_owned(data).into());
            for list in fonts.families.values_mut() {
                list.push("korean".into())
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_visuals(egui::Visuals::dark());
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 7.);
        s.spacing.interact_size.y = 30.;
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.slider_width = 163.;
        for t in [egui::TextStyle::Body, egui::TextStyle::Button] {
            s.text_styles.insert(t, FontId::proportional(15.));
        }
        let v = &mut s.visuals;
        v.panel_fill = BAR;
        v.override_text_color = Some(Color32::from_rgb(234, 239, 249));
        v.selection.bg_fill = Color32::from_rgb(32, 84, 83);
        v.selection.stroke = Stroke::new(1., ACCENT);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(46, 53, 66);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(59, 69, 85);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1., Color32::from_rgb(52, 59, 72));
        v.widgets.active.bg_fill = ACCENT;
        v.widgets.hovered.bg_fill = ACCENT;
        v.slider_trailing_fill = true;
    });
}

fn primary(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).strong().color(INK))
        .fill(ACCENT)
        .corner_radius(7)
}
fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(13.).color(MUTED));
}
fn logo(ui: &mut Ui, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let c = r.center();
    for i in 0..3 {
        let pts = (0..=36)
            .map(|k| {
                let a = k as f32 * 0.135 + 0.9 * i as f32;
                c + egui::Vec2::angled(a) * size * (0.19 + 0.123 * i as f32)
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(pts, Stroke::new(size * 0.067, ACCENT)));
    }
}
fn texture(ctx: &Context, name: &str, img: &image::RgbImage) -> TextureHandle {
    let size = [img.width() as usize, img.height() as usize];
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgb(size, img.as_raw()),
        egui::TextureOptions::LINEAR,
    )
}
struct Preview {
    project: Project,
    original: Option<TextureHandle>,
    distances: Vec<TextureHandle>,
    result: TextureHandle,
    labels: Vec<usize>,
    width: usize,
    height: usize,
    colors: Vec<[u8; 3]>,
    lines: usize,
    fragmented: bool,
}
impl Preview {
    fn new(ctx: &Context, project: Project, r: ResultImage) -> Self {
        let mut distances = vec![];
        if matches!(project.experiment, Some(Experiment::Hybrid(_))) {
            for factor in [4, 12] {
                let small = image::imageops::resize(
                    &r.image,
                    r.image.width() / factor,
                    r.image.height() / factor,
                    image::imageops::FilterType::Triangle,
                );
                distances.push(texture(ctx, "거리별 미리보기", &small));
            }
        }
        Self {
            project,
            original: (r.original.width() > 0).then(|| texture(ctx, "원본", &r.original)),
            distances,
            result: texture(ctx, "미리보기", &r.image),
            labels: r.field.labels,
            width: r.field.w,
            height: r.field.h,
            colors: r.field.colors,
            lines: r.line_count,
            fragmented: r.field.fragmented,
        }
    }
}
struct Job {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Option<ResultImage>, String>>,
    path: Option<PathBuf>,
    project: Project,
}
struct Studio {
    project: Project,
    sessions: [Option<Project>; 4],
    guides: bool,
    distance: usize,
    preview: Option<Preview>,
    job: Option<Job>,
    pending: Option<Instant>,
    warning: bool,
    original: bool,
    focus: bool,
    notice: String,
    error: String,
}
impl Studio {
    fn new(ctx: &Context) -> Self {
        theme(ctx);
        let mut app = Self {
            project: Project::default(),
            sessions: Default::default(),
            guides: false,
            distance: 0,
            preview: None,
            job: None,
            pending: None,
            warning: true,
            original: false,
            focus: false,
            notice: String::new(),
            error: String::new(),
        };
        app.start(ctx, None);
        app
    }
    fn start(&mut self, ctx: &Context, path: Option<PathBuf>) {
        self.error.clear();
        self.notice.clear();
        self.pending = None;
        let mut project = self.project.clone();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            stop: stop.clone(),
            rx,
            path: path.clone(),
            project: project.clone(),
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if path.is_none() {
                project.output.long_side = 1024;
            }
            let result = generate(&project, &stop).and_then(|r| {
                if let Some(path) = path {
                    export_png(&path, &r.image, &stop)?;
                    Ok(None)
                } else {
                    Ok(Some(r))
                }
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn schedule(&mut self) {
        if let Some(j) = &self.job
            && j.path.is_none()
        {
            j.stop.store(true, Ordering::Relaxed);
        }
        self.pending = Some(Instant::now() + Duration::from_millis(140));
        self.error.clear();
        self.notice.clear();
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(j) = &self.job {
            match j.rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(60));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = "작업이 중단됐습니다. 다른 이미지로 시도해 주세요.".into()
                }
                Ok(Err(e)) if self.pending.is_none() && !j.stop.load(Ordering::Relaxed) => {
                    self.error = e
                }
                Ok(Ok(Some(r))) if self.pending.is_none() && !j.stop.load(Ordering::Relaxed) => {
                    self.preview = Some(Preview::new(ctx, j.project.clone(), r));
                }
                Ok(Ok(None)) => {
                    if let Some(path) = &j.path {
                        self.notice = format!("저장 완료  ·  {}", path.display())
                    }
                }
                _ => {}
            }
            self.job = None;
        }
        if let Some(t) = self.pending {
            if Instant::now() >= t {
                self.start(ctx, None)
            } else {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            }
        }
    }
    fn open(&mut self, path: &Path) {
        match Project::open(path) {
            Ok(p) => {
                self.select_project(p);
            }
            Err(e) => self.error = e,
        }
    }
    fn welcome(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default().frame(Frame::NONE.fill(CANVAS)).show(ui,|ui|{
            let size=vec2(466.,324.).min(ui.available_size());
            let rect=egui::Rect::from_center_size(ui.max_rect().center(),size);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect),|ui|{
                Frame::NONE.fill(BAR).inner_margin(32).corner_radius(18).show(ui,|ui|{
                    ui.set_min_width(size.x-64.);
                    ui.horizontal(|ui|{logo(ui,36.);ui.label(RichText::new("Percepta").size(23.).strong());});
                    ui.add_space(11.);
                    ui.label(RichText::new("보기 전에 잠깐 확인하세요").size(22.).strong());
                    ui.colored_label(WARN,"이 무늬는 어지러움을 유발할 수 있습니다.");
                    ui.label("정지된 그림이 움직이는 것처럼 보일 수 있어요.\n눈이 피로하거나 불편하면 즉시 감상을 중단하세요.");
                    ui.add_space(14.);
                    ui.horizontal(|ui|{
                        if self.job.is_some() {
                            ui.add_sized([269.,40.],egui::Label::new("예제 준비 중…"));
                        } else if ui.add_sized([269.,40.],primary("확인하고 예제 보기")).clicked(){self.warning=false;}
                        if ui.add_sized([110.,40.],Button::new("닫기")).clicked(){ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);}
                    });
                });
            });
        });
    }
    fn header(&mut self, ui: &mut Ui) {
        Panel::top("머리")
            .exact_size(62.)
            .frame(
                Frame::NONE
                    .fill(BAR)
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    logo(ui, 34.);
                    ui.label(RichText::new("Percepta").size(22.).strong());
                    ui.add_space(12.);
                    if ui
                        .button("이미지 · 프로젝트 열기")
                        .on_hover_text("PNG, JPEG, JSON 파일을 창에 끌어 놓아도 됩니다.")
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("이미지와 프로젝트", &["png", "jpeg", "jpg", "json"])
                            .pick_file()
                    {
                        self.open(&path);
                    }
                    if ui.button("예제").clicked() {
                        self.select_project(lab::preset(lab::index(&self.project)));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.job.is_none() && self.pending.is_none(),
                                primary("PNG 내보내기"),
                            )
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("PNG 이미지", &["png"])
                                .set_file_name(if self.project.experiment.is_some() {
                                    if self.project.output.symmetric {
                                        "Percepta-control.png"
                                    } else {
                                        "Percepta-study.png"
                                    }
                                } else if self.project.output.symmetric {
                                    "비교.png"
                                } else {
                                    "Percepta.png"
                                })
                                .save_file()
                        {
                            if !path
                                .extension()
                                .is_some_and(|x| x.eq_ignore_ascii_case("png"))
                            {
                                self.error = "이름 끝에 .png를 붙여 주세요.".into();
                            } else if let Err(e) = self.project.protect_input(&path) {
                                self.error = e;
                            } else {
                                self.start(ui.ctx(), Some(path));
                            }
                        }
                        if ui.button("프로젝트 저장").clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("프로젝트", &["json"])
                                .set_file_name("project.json")
                                .save_file()
                        {
                            if !path
                                .extension()
                                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                            {
                                self.error = "이름 끝에 .json을 붙여 주세요.".into();
                            } else {
                                match self.project.save(&path) {
                                    Ok(()) => self.notice = "프로젝트를 저장했습니다.".into(),
                                    Err(e) => self.error = e,
                                }
                            }
                        }
                    });
                });
            });
    }
    fn controls(&mut self, ui: &mut Ui) {
        self.modes(ui);
        let before = self.project.clone();
        let p = &mut self.project;
        if let Some(study) = &mut p.experiment {
            lab::settings(ui, study);
        } else {
            Self::flow_controls(ui, p);
        }
        ui.separator();
        ui.add_space(3.);
        ui.label(RichText::new("내보내기").size(17.).strong());
        ui.horizontal(|ui| {
            caption(ui, "긴 변");
            ui.add(
                egui::DragValue::new(&mut p.output.long_side)
                    .range(1..=8192)
                    .speed(8.)
                    .suffix(" px"),
            );
        });
        ui.horizontal(|ui| {
            for n in [1024, 2048, 4096, 8192] {
                ui.selectable_value(&mut p.output.long_side, n, n.to_string());
            }
        });
        let tabs = lab::tabs(p);
        caption(
            ui,
            &format!(
                "{}  ·  sRGB PNG",
                tabs[if p.output.symmetric { 2 } else { 0 }]
            ),
        );
        if before.regions != p.regions || before.mask != p.mask {
            p.flow.flipped_regions.clear();
        }
        let mut previous = before;
        previous.output.long_side = p.output.long_side;
        if previous != *p {
            self.original = false;
            self.schedule();
        }
    }
    fn flow_controls(ui: &mut Ui, p: &mut Project) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("무늬 설정").size(19.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("초기화").clicked() {
                    *p = Project {
                        input: p.input.clone(),
                        mask: p.mask.clone(),
                        ..Project::default()
                    };
                }
            });
        });
        ui.add_space(6.);
        ui.label("무늬 크기");
        let mut percent = p.lines.width_ratio * 100.;
        if ui
            .add(
                egui::Slider::new(&mut percent, 0.6..=4.)
                    .custom_formatter(|v, _| format!("{v:.2}"))
                    .suffix(" %"),
            )
            .changed()
        {
            p.lines.width_ratio = (percent / 100.).clamp(0.006, 0.04);
        }
        ui.label("세부 묘사");
        ui.add_enabled(
            p.mask.is_none(),
            egui::Slider::new(&mut p.regions.colors, 3..=24).suffix("색"),
        );
        ui.add_space(3.);
        ui.separator();
        ui.add_space(3.);
        ui.label(RichText::new("흐름").size(17.).strong());
        let mut method = if p.flow.method == "skeleton" {
            2
        } else if p.flow.rotate90 {
            0
        } else {
            1
        };
        for (i, text) in ["경계를 따라", "경계를 가로질러", "모양의 긴 축을 따라"]
            .iter()
            .enumerate()
        {
            if ui.selectable_value(&mut method, i, *text).changed() {
                p.flow.method = if method == 2 { "skeleton" } else { "boundary" }.into();
                p.flow.rotate90 = method == 0;
            }
        }
        if ui
            .add_sized(
                [ui.available_width(), 33.],
                Button::new(if p.flow.reverse {
                    "전체 방향 되돌리기"
                } else {
                    "전체 방향 뒤집기"
                })
                .selected(p.flow.reverse),
            )
            .clicked()
        {
            p.flow.reverse = !p.flow.reverse;
        }
        caption(ui, "그림을 클릭하면 그 영역만 뒤집힙니다.");
        if !p.flow.flipped_regions.is_empty()
            && ui
                .small_button(format!(
                    "뒤집은 영역 {}개 복원",
                    p.flow.flipped_regions.len()
                ))
                .clicked()
        {
            p.flow.flipped_regions.clear();
        }
        ui.add_space(3.);
        ui.separator();
        ui.collapsing("세부 설정 · 마스크", |ui| {
            caption(ui, "무늬 길이 / 선 폭");
            ui.add(
                egui::Slider::new(&mut p.lines.seglen_ratio, 3.0..=8.)
                    .custom_formatter(|v, _| format!("{v:.1}"))
                    .suffix(" 배"),
            );
            caption(ui, "구분선 두께");
            ui.add(egui::Slider::new(&mut p.lines.gap_px, 1.0..=2.).suffix(" px"));
            caption(ui, "색상 회전");
            ui.add(egui::Slider::new(&mut p.color.degree, 90.0..=270.).suffix("°"));
            caption(ui, "최소 영역 크기");
            let mut area = p.regions.min_area * 100.;
            if ui
                .add(egui::Slider::new(&mut area, 0.2..=10.).suffix(" %"))
                .changed()
            {
                p.regions.min_area = (area / 100.).clamp(0.002, 0.1);
            }
            ui.horizontal(|ui| {
                if ui.button("마스크 열기").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("영역 마스크", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    p.mask = Some(path);
                }
                if p.mask.is_some() && ui.button("제거").clicked() {
                    p.mask = None;
                }
            });
            if let Some(m) = &p.mask {
                caption(ui, &m.file_name().unwrap_or_default().to_string_lossy());
            }
        });
    }
    fn footer(&mut self, ui: &mut Ui) {
        Panel::bottom("안내").frame(Frame::NONE.fill(BAR).inner_margin(egui::Margin::symmetric(18,9))).show(ui,|ui|{
            if let Some(j)=&self.job {
                ui.horizontal(|ui|{
                    ui.spinner();ui.label(if j.path.is_some(){"PNG를 만들고 있습니다…"}else{"미리보기를 만들고 있습니다…"});
                    if ui.button("취소").clicked(){
                        j.stop.store(true,Ordering::Relaxed);self.pending=None;
                        if let Some(v)=&self.preview && j.path.is_none(){self.project=v.project.clone();}
                    }
                });
            }else if !self.error.is_empty(){
                ui.horizontal_wrapped(|ui|{
                    ui.colored_label(WARN,&self.error);
                    if ui.button("다시 시도").clicked(){self.schedule();}
                    if let Some(v)=&self.preview && ui.button("이전 결과 복원").clicked(){self.project=v.project.clone();self.error.clear();}
                });
            }else if !self.notice.is_empty(){ui.colored_label(ACCENT,&self.notice);}
            if self.preview.as_ref().is_some_and(|p|p.fragmented){ui.colored_label(WARN,"작은 영역이 많아 효과가 약할 수 있어요. 세부 묘사를 줄여 보세요.");}
            caption(ui,"화면 너비의 절반 정도 떨어져 한 점을 응시하지 말고 시선을 옮겨 보세요.   ·   어지러우면 감상을 멈추세요.");
        });
    }
    fn canvas(&mut self, ui: &mut Ui) {
        if !self.focus {
            ui.horizontal(|ui| {
                let mut mode = if self.original {
                    1
                } else if self.project.output.symmetric {
                    2
                } else {
                    0
                };
                for (n, label) in lab::tabs(&self.project).into_iter().enumerate() {
                    if label.is_empty() {
                        continue;
                    }
                    if ui.selectable_value(&mut mode, n, label).clicked() {
                        self.original = mode == 1;
                        if self.original {
                            self.distance = 0;
                        }
                        if !self.original && self.project.output.symmetric != (mode == 2) {
                            self.project.output.symmetric = mode == 2;
                            self.schedule();
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("크게 보기  F11").clicked() {
                        self.focus = true;
                    }
                });
            });
            ui.add_space(5.);
            if self.project.experiment.is_some() {
                self.study_toolbar(ui);
            } else {
                let name = if self.project.input == Path::new("@example") {
                    "예제 · 해 질 녘".into()
                } else {
                    self.project
                        .input
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                };
                ui.horizontal(|ui| {
                    if let Some(v) = &self.preview
                        && v.project.experiment.is_none()
                    {
                        caption(
                            ui,
                            &format!("영역 {}개   /   유선 {}개", v.colors.len(), v.lines),
                        );
                    }
                    ui.add(egui::Label::new(RichText::new(name).color(MUTED).size(13.)).truncate());
                });
            }
        }
        let Some(v) = self
            .preview
            .as_ref()
            .filter(|v| lab::index(&v.project) == lab::index(&self.project))
        else {
            ui.centered_and_justified(|ui| {
                ui.label(if self.error.is_empty() {
                    "미리보기 준비 중…"
                } else {
                    "설정을 확인해 주세요."
                });
            });
            return;
        };
        let small = self
            .distance
            .checked_sub(1)
            .and_then(|i| v.distances.get(i))
            .filter(|_| !self.original);
        let tex = if self.original {
            v.original.as_ref()
        } else {
            small
        }
        .unwrap_or(&v.result);
        let s = tex.resolution_vec2();
        let area = ui.available_rect_before_wrap();
        let fit = if small.is_some() {
            v.result.resolution_vec2()
        } else {
            s
        };
        let rect = egui::Rect::from_center_size(
            area.center(),
            s * (area.width() / fit.x).min(area.height() / fit.y).max(0.),
        );
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        let resp = ui.interact(rect, ui.scope_id().with("그림"), egui::Sense::click());
        if self.guides
            && let Some(Experiment::Wall(w)) = &v.project.experiment
        {
            lab::rulers(ui, rect, w);
        }
        if self.focus {
            if resp.clicked() {
                self.focus = false;
            }
            return;
        }
        if v.project.experiment.is_none()
            && self.job.is_none()
            && self.pending.is_none()
            && self.error.is_empty()
            && let Some(pos) = resp.hover_pos()
        {
            let uv = (pos - rect.min) / rect.size();
            let x = ((uv.x * v.width as f32) as usize).min(v.width - 1);
            let y = ((uv.y * v.height as f32) as usize).min(v.height - 1);
            let label = v.labels[y * v.width + x];
            let flip = &mut self.project.flow.flipped_regions;
            if resp.clicked() {
                if let Some(i) = flip.iter().position(|&i| i == label) {
                    flip.remove(i);
                } else {
                    flip.push(label);
                }
                self.original = false;
                self.schedule();
            } else {
                resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("영역 {} · 클릭해서 방향 뒤집기", label + 1));
            }
        }
    }
    fn view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        if self.warning {
            self.welcome(ui);
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.focus = !self.focus;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.focus = false;
        }
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()))
        {
            self.focus = false;
            self.open(&path);
        }
        if !self.focus {
            self.header(ui);
            self.footer(ui);
            Panel::right("도구")
                .exact_size(288.)
                .resizable(false)
                .frame(Frame::NONE.fill(BAR).inner_margin(17))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.controls(ui));
                });
        }
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(CANVAS)
                    .inner_margin(if self.focus { 0 } else { 18 }),
            )
            .show(ui, |ui| self.canvas(ui));
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        if !ctx.input(|i| i.raw.hovered_files.is_empty()) {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("끌어놓기"),
            ));
            let rect = ctx.content_rect();
            painter.rect_filled(rect, 0, Color32::from_black_alpha(200));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "이미지 또는 프로젝트를 놓으세요",
                FontId::proportional(24.),
                ACCENT,
            );
        }
    }
}
impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.view(ui);
    }
}
fn main() -> eframe::Result {
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240., 850.])
            .with_min_inner_size([870., 600.])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Percepta · 착시 이미지 만들기",
        native,
        Box::new(|cc| Ok(Box::new(Studio::new(&cc.egui_ctx)))),
    )
}

#[test]
fn studio_frames() {
    let ctx = Context::default();
    let mut app = Studio::new(&ctx);
    let frame = |app: &mut Studio, w: f32, h: f32| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h))),
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| app.view(ui));
        assert!(!ctx.tessellate(out.shapes, out.pixels_per_point).is_empty());
    };
    frame(&mut app, 870., 600.);
    assert!(app.warning);
    if let Some(job) = app.job.take() {
        let img = job
            .rx
            .recv_timeout(Duration::from_secs(90))
            .unwrap()
            .unwrap()
            .unwrap();
        app.preview = Some(Preview::new(&ctx, job.project, img));
    }
    assert!(app.preview.is_some());
    frame(&mut app, 870., 600.);
    app.warning = false;
    for (w, h) in [(1240., 850.), (870., 600.)] {
        frame(&mut app, w, h);
        app.original = true;
        frame(&mut app, w, h);
        app.focus = true;
        frame(&mut app, w, h);
        app.focus = false;
        app.original = false;
    }
    for id in 1..=3 {
        app.select_project(lab::preset(id));
        app.pending = None;
        let r = generate(&app.project, &AtomicBool::new(false)).unwrap();
        app.preview = Some(Preview::new(&ctx, app.project.clone(), r));
        app.guides = id == 1;
        frame(&mut app, 870., 600.);
        frame(&mut app, 1240., 850.);
        if id == 3 {
            assert_eq!(app.preview.as_ref().unwrap().distances.len(), 2);
            app.distance = 2;
            frame(&mut app, 870., 600.);
        }
    }
    assert_eq!(app.sessions[0], Some(Project::default()));
}

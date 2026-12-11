//! Editor state, document actions, navigation and background preview jobs.
//!
//! Palette controls, viewport drawing, theme and tests live in separate modules.
mod generated_terrain;
mod home;
mod lighting;
mod object_library;
mod palette;
mod settings;
mod settings_icon;
mod theme;
use theme::{apply_theme, panel_frame, section, tool_button};
mod viewport;

use crate::{
    bitmap,
    landscape::Renderer,
    launch::AppMode,
    scene::{Camera, Scene, Shape},
};
use eframe::egui::{
    self, Color32, Context, Frame, Key, Modifiers, RichText, Stroke, TextureHandle, TextureOptions,
    Vec2,
};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
};

const INK: Color32 = Color32::from_rgb(44, 49, 47);
const PANEL: Color32 = Color32::from_rgb(193, 195, 183);
const PAPER: Color32 = Color32::from_rgb(218, 218, 206);
const LINE: Color32 = Color32::from_rgb(117, 123, 112);
const DARK: Color32 = Color32::from_rgb(57, 65, 61);
const GREEN: Color32 = Color32::from_rgb(185, 218, 159);
const HISTORY_SIZE: usize = 48;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Palette {
    Terrain,
    Objects,
    Atmosphere,
    Water,
    Materials,
    Camera,
    Output,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Rendered,
    Wireframe,
    Heightmap,
}

#[derive(Clone, Copy)]
enum Action {
    Home,
    New,
    Open,
    Save,
    SaveAs,
    Export,
    Undo,
    Redo,
    Close,
}

pub struct Editor {
    app_mode: AppMode,
    scene: Scene,
    snapshot: Scene,
    saved: Scene,
    file: Option<PathBuf>,
    palette: Palette,
    mode: ViewMode,
    hill: Option<usize>,
    terrain_generator: generated_terrain::GeneratorState,
    object: Option<usize>,
    brush_radius: f32,
    brush_strength: f32,
    lower: bool,
    last_brush: Option<egui::Pos2>,
    preview: TextureHandle,
    preview_job: Option<Receiver<egui::ColorImage>>,
    preview_dirty: bool,
    heightmap: Option<TextureHandle>,
    heightmap_dirty: bool,
    export_job: Option<Receiver<io::Result<PathBuf>>>,
    undo: Vec<Scene>,
    redo: Vec<Scene>,
    gesture: Option<Scene>,
    message: String,
    allow_close: bool,
    camera_navigation: bool,
    scroll_to_object_material: bool,
    object_section: palette::ObjectSection,
    show_object_library: bool,
    library_shape: Shape,
    show_home: bool,
    show_settings: bool,
    show_templates: bool,
    selected_template: usize,
    template_previews: Vec<Option<TextureHandle>>,
    templates: Vec<crate::scene_templates::Template>,
    templates_loaded: bool,
    template_preview_attempted: Vec<bool>,
    template_preview_job: Option<Receiver<(PathBuf, Option<egui::ColorImage>)>>,
    app_theme: home::AppTheme,
    render_distance: f32,
    settings_category: settings::Category,
    settings_search: String,
    settings_error: String,
}

impl Editor {
    #[cfg(test)]
    pub fn new(ctx: &Context) -> Self {
        Self::with_mode(ctx, AppMode::Standard)
    }

    /// Capture the launch mode for the entire editor session.
    pub fn with_mode(ctx: &Context, app_mode: AppMode) -> Self {
        let (defaults, settings_error) = match crate::app_settings::AppSettings::load() {
            Ok(settings) => (settings, String::new()),
            Err(error) => (crate::app_settings::AppSettings::default(), error),
        };
        apply_theme(ctx, defaults.theme);
        let scene = Scene::blank();
        let preview = ctx.load_texture(
            "rendered landscape",
            preview_image_with_distance(&scene, 232.0, 174.0, defaults.render_distance),
            TextureOptions::LINEAR,
        );
        Self {
            app_mode,
            snapshot: scene.clone(),
            saved: scene.clone(),
            scene,
            file: None,
            palette: Palette::Terrain,
            mode: ViewMode::Rendered,
            hill: None,
            terrain_generator: generated_terrain::GeneratorState::default(),
            object: None,
            brush_radius: 5.0,
            brush_strength: 0.9,
            lower: false,
            last_brush: None,
            preview,
            preview_job: None,
            preview_dirty: true,
            heightmap: None,
            heightmap_dirty: true,
            export_job: None,
            undo: Vec::new(),
            redo: Vec::new(),
            gesture: None,
            message: String::new(),
            allow_close: false,
            camera_navigation: false,
            scroll_to_object_material: false,
            object_section: palette::ObjectSection::Transform,
            show_object_library: false,
            library_shape: Shape::Sphere,
            show_home: true,
            show_settings: false,
            show_templates: false,
            selected_template: 0,
            template_previews: Vec::new(),
            templates: Vec::new(),
            templates_loaded: false,
            template_preview_attempted: Vec::new(),
            template_preview_job: None,
            app_theme: defaults.theme,
            render_distance: defaults.render_distance,
            settings_category: settings::Category::Performance,
            settings_search: String::new(),
            settings_error,
        }
    }

    fn header(&mut self, ctx: &Context, action: &mut Option<Action>) {
        egui::TopBottomPanel::top("title_bar")
            .exact_height(38.0)
            .frame(panel_frame(DARK, 12, 8))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("◈  TERRACRY")
                            .color(GREEN)
                            .monospace()
                            .strong()
                            .size(16.0),
                    );
                    if self.app_mode.is_admin() {
                        ui.label(RichText::new("ADMIN").color(GREEN).strong());
                    }
                    ui.add_space(12.0);
                    if ui.button("Home").clicked() {
                        *action = Some(Action::Home);
                    }
                    if settings_icon::button(ui).clicked() {
                        self.show_settings = true;
                    }
                    ui.label(RichText::new(self.document_title()).color(PAPER).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (label, command) in [
                            ("Render BMP", Action::Export),
                            ("Save As", Action::SaveAs),
                            ("Save", Action::Save),
                            ("Open", Action::Open),
                            ("New", Action::New),
                        ] {
                            let available =
                                !matches!(command, Action::Export) || self.export_job.is_none();
                            if ui
                                .add_enabled(available, egui::Button::new(label))
                                .clicked()
                            {
                                *action = Some(command);
                            }
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("tool_palettes")
            .exact_height(67.0)
            .frame(panel_frame(PANEL, 12, 7))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tool, label) in [
                        (Palette::Terrain, "Terrain"),
                        (Palette::Objects, "Objects"),
                        (Palette::Atmosphere, "Sky & Fog"),
                        (Palette::Water, "Water"),
                        (Palette::Materials, "Materials"),
                        (Palette::Camera, "Camera"),
                        (Palette::Output, "Output"),
                    ] {
                        if tool_button(ui, tool, label, self.palette == tool).clicked() {
                            self.palette = tool;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (label, command, enabled) in [
                            ("Redo", Action::Redo, !self.redo.is_empty()),
                            ("Undo", Action::Undo, !self.undo.is_empty()),
                        ] {
                            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                                *action = Some(command);
                            }
                        }
                    });
                });
            });
    }

    fn navigator(&mut self, ctx: &Context) {
        egui::SidePanel::left("navigator")
            .exact_width(206.0)
            .resizable(false)
            .frame(panel_frame(PANEL, 10, 10))
            .show(ctx, |ui| {
                section(ui, "NANO PREVIEW");
                Frame::new()
                    .fill(Color32::from_rgb(29, 34, 30))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(3)
                    .show(ui, |ui| {
                        let space = Vec2::new(177.0, 104.0);
                        let (rect, _) = ui.allocate_exact_size(space, egui::Sense::hover());
                        viewport::draw_texture(ui, rect, &self.preview);
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Camera").clicked() {
                        self.palette = Palette::Camera;
                    }
                    if ui.button("Home View").clicked() {
                        self.scene.camera = Camera::default();
                    }
                });
                ui.add_space(12.0);
                section(ui, "SCENE");
                ui.menu_button("+ Create Object", |ui| {
                    if ui.button("All Objects…").clicked() {
                        self.show_object_library = true;
                        ui.close();
                    }
                    ui.separator();
                    for shape in Shape::ALL
                        .into_iter()
                        .filter(|shape| *shape != Shape::Decagon)
                    {
                        if ui
                            .add_enabled(
                                self.scene.objects.len() < crate::scene::MAX_ITEMS,
                                egui::Button::new(shape.label()),
                            )
                            .clicked()
                        {
                            self.add_object(shape);
                            self.palette = Palette::Objects;
                            ui.close();
                        }
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("scene_objects")
                    .show(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.palette == Palette::Terrain && self.hill.is_none(),
                                if self.scene.terrain.visible {
                                    "Terrain"
                                } else {
                                    "Terrain (hidden)"
                                },
                            )
                            .clicked()
                        {
                            self.palette = Palette::Terrain;
                            self.hill = None;
                        }
                        for (index, hill) in self.scene.terrain.hills.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_space(12.0);
                                if ui
                                    .selectable_label(
                                        self.palette == Palette::Terrain
                                            && self.hill == Some(index),
                                        format!("• {}", hill.name),
                                    )
                                    .clicked()
                                {
                                    self.palette = Palette::Terrain;
                                    self.hill = Some(index);
                                }
                            });
                        }
                        if ui
                            .selectable_label(
                                self.palette == Palette::Water,
                                if self.scene.water.visible {
                                    "Water Plane"
                                } else {
                                    "Water Plane (hidden)"
                                },
                            )
                            .clicked()
                        {
                            self.palette = Palette::Water;
                        }
                        if ui
                            .selectable_label(self.palette == Palette::Atmosphere, "Sky & Fog")
                            .clicked()
                        {
                            self.palette = Palette::Atmosphere;
                        }
                        for (index, object) in self.scene.objects.iter().enumerate() {
                            let marker = object.shape.label();
                            let suffix = if object.visible { "" } else { " (hidden)" };
                            ui.push_id(index, |ui| {
                                let id = ui.make_persistent_id("object_details");
                                egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ui.ctx(),
                                    id,
                                    false,
                                )
                                .show_header(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            self.object == Some(index),
                                            format!("{}{suffix}", object.name),
                                        )
                                        .on_hover_text(marker)
                                        .clicked()
                                    {
                                        self.palette = Palette::Objects;
                                        self.object = Some(index);
                                    }
                                })
                                .body(|ui| {
                                    if ui
                                        .button("Material…")
                                        .on_hover_text("Edit this object's material")
                                        .clicked()
                                    {
                                        self.object = Some(index);
                                        self.palette = Palette::Objects;
                                        self.scroll_to_object_material = true;
                                    }
                                });
                            });
                        }
                    });
            });
    }

    fn footer(&self, ctx: &Context) {
        egui::TopBottomPanel::bottom("status")
            .exact_height(29.0)
            .frame(panel_frame(DARK, 12, 6))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let activity = if self.export_job.is_some() {
                        "Rendering image…"
                    } else if !self.message.is_empty() {
                        &self.message
                    } else if self.preview_job.is_some() || self.preview_dirty {
                        "Updating preview…"
                    } else {
                        "Ready"
                    };
                    ui.label(RichText::new(activity).monospace().color(PAPER).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} × {} px",
                                self.scene.width, self.scene.height
                            ))
                            .monospace()
                            .color(GREEN)
                            .size(12.0),
                        );
                    });
                });
            });
    }

    fn document_title(&self) -> String {
        let title = self.file.as_deref().and_then(Path::file_stem).map_or_else(
            || "Untitled Landscape".into(),
            |name| name.to_string_lossy(),
        );
        let mark = if self.scene != self.saved { " *" } else { "" };
        format!("{title}{mark}")
    }

    fn capture_edits(&mut self, pointer_down: bool) {
        if self.scene != self.snapshot {
            if self.gesture.is_none() {
                self.gesture = Some(self.snapshot.clone());
            }
            self.redo.clear();
            self.invalidate_scene();
        }
        if !pointer_down
            && let Some(before) = self.gesture.take()
            && before != self.scene
        {
            if self.undo.len() == HISTORY_SIZE {
                self.undo.remove(0);
            }
            self.undo.push(before);
        }
    }

    fn invalidate_scene(&mut self) {
        self.heightmap_dirty |=
            self.scene.terrain != self.snapshot.terrain || self.scene.water != self.snapshot.water;
        self.snapshot = self.scene.clone();
        self.preview_dirty = true;
        self.hill = self
            .hill
            .filter(|&index| index < self.scene.terrain.hills.len());
        self.object = self
            .object
            .filter(|&index| index < self.scene.objects.len());
    }

    fn replace_document(&mut self, scene: Scene, path: Option<PathBuf>) {
        self.scene = scene;
        self.saved = self.scene.clone();
        self.invalidate_scene();
        self.file = path;
        self.undo.clear();
        self.redo.clear();
        self.gesture = None;
        self.hill = None;
        self.object = None;
        self.mode = ViewMode::Rendered;
        self.palette = Palette::Terrain;
        self.message.clear();
    }

    fn confirm_discard(&self) -> bool {
        self.scene == self.saved
            || MessageDialog::new()
                .set_level(MessageLevel::Warning)
                .set_title("Discard changes?")
                .set_description("This landscape has unsaved changes.")
                .set_buttons(MessageButtons::OkCancelCustom(
                    "Discard".into(),
                    "Keep Editing".into(),
                ))
                .show()
                == MessageDialogResult::Custom("Discard".into())
    }

    fn save(&mut self, save_as: bool) {
        let path = if save_as || self.file.is_none() {
            FileDialog::new()
                .set_title("Save Landscape")
                .add_filter("TerraCry Scene", &["terra", "json"])
                .set_file_name(
                    self.file
                        .as_ref()
                        .and_then(|path| path.file_name())
                        .and_then(|name| name.to_str())
                        .unwrap_or("untitled.terra"),
                )
                .save_file()
        } else {
            self.file.clone()
        };
        if let Some(path) = path {
            let path = with_extension(path, "terra");
            match self.scene.save(&path) {
                Ok(()) => {
                    self.message = format!("Saved {}", file_name(&path));
                    self.saved = self.scene.clone();
                    self.file = Some(path);
                }
                Err(error) => self.message = format!("Save failed — {error}"),
            }
        }
    }

    fn handle_action(&mut self, ctx: &Context, action: Action) {
        match action {
            Action::Home if self.confirm_discard() => {
                self.replace_document(Scene::blank(), None);
                self.show_object_library = false;
                self.show_settings = false;
                self.show_templates = false;
                self.show_home = true;
            }
            Action::New if self.confirm_discard() => {
                self.replace_document(Scene::blank(), None);
            }
            Action::Open if self.confirm_discard() => {
                if let Some(path) = FileDialog::new()
                    .set_title("Open Landscape")
                    .add_filter("TerraCry Scene", &["terra", "json"])
                    .pick_file()
                {
                    match Scene::open(&path) {
                        Ok(scene) => self.replace_document(scene, Some(path)),
                        Err(error) => self.message = format!("Open failed — {error}"),
                    }
                }
            }
            Action::Close if self.confirm_discard() => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::Save => self.save(false),
            Action::SaveAs => self.save(true),
            Action::Export if self.export_job.is_none() => {
                if let Some(path) = FileDialog::new()
                    .set_title("Render Bitmap")
                    .set_file_name("landscape.bmp")
                    .add_filter("Bitmap image", &["bmp"])
                    .save_file()
                {
                    let path = with_extension(path, "bmp");
                    let scene = self.scene.clone();
                    let distance = self.render_distance;
                    self.export_job = Some(background_job(ctx, move || {
                        bitmap::render_with_distance(&scene, &path, distance)?;
                        Ok(path)
                    }));
                }
            }
            Action::Undo => {
                if let Some(scene) = self.undo.pop() {
                    self.redo.push(std::mem::replace(&mut self.scene, scene));
                    self.invalidate_scene();
                    self.message = "Undid scene edit".into();
                }
            }
            Action::Redo => {
                if let Some(scene) = self.redo.pop() {
                    self.undo.push(std::mem::replace(&mut self.scene, scene));
                    self.invalidate_scene();
                    self.message = "Redid scene edit".into();
                }
            }
            _ => {}
        }
    }

    fn update_jobs(&mut self, ctx: &Context) {
        if let Some(job) = &self.preview_job {
            match job.try_recv() {
                Ok(image) => {
                    self.preview.set(image, TextureOptions::LINEAR);
                    self.preview_job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.preview_job = None;
                    self.message = "Preview renderer stopped".into();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        // Keep edits pending while another view is visible. Ray tracing an unseen
        // preview competes with wireframe navigation for CPU time.
        if self.mode == ViewMode::Rendered && self.preview_job.is_none() && self.preview_dirty {
            self.preview_dirty = false;
            let scene = self.scene.clone();
            let distance = self.render_distance;
            self.preview_job = Some(background_job(ctx, move || {
                preview_image_with_distance(&scene, 520.0, 390.0, distance)
            }));
        }
        if let Some(job) = &self.export_job {
            let result = match job.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err(io::Error::other("Render worker stopped"))
                }
                Err(mpsc::TryRecvError::Empty) => return,
            };
            self.message = match result {
                Ok(path) => format!("Rendered {}", file_name(&path)),
                Err(error) => format!("Render failed — {error}"),
            };
            self.export_job = None;
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.show_home {
            self.home(ctx);
            return;
        }
        self.update_jobs(ctx);
        let mut action = None;
        self.camera_navigation = false;
        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_close
            && self.saved != self.scene
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            action = Some(Action::Close);
        }
        self.header(ctx, &mut action);
        self.footer(ctx);
        self.navigator(ctx);
        self.inspector(ctx);
        self.viewport(ctx);
        self.object_library(ctx);
        self.settings_window(ctx);
        if action.is_none() && !self.show_settings {
            action = keyboard_action(ctx, self.camera_navigation);
        }
        let keyboard_edit = !ctx.wants_keyboard_input();
        self.capture_edits(ctx.input(|input| {
            input.pointer.any_down()
                || input.smooth_scroll_delta.length_sq() > 0.01
                || ([Key::W, Key::A, Key::S, Key::D]
                    .into_iter()
                    .any(|key| input.key_down(key))
                    && keyboard_edit)
        }));
        if let Some(action) = action {
            self.handle_action(ctx, action);
        }
        if self.mode == ViewMode::Rendered && self.preview_dirty && self.preview_job.is_none() {
            ctx.request_repaint();
        }
    }
}

fn keyboard_action(ctx: &Context, camera_navigation: bool) -> Option<Action> {
    ctx.input_mut(|input| {
        for (modifiers, key, action) in [
            (
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::S,
                Action::SaveAs,
            ),
            (Modifiers::COMMAND | Modifiers::SHIFT, Key::Z, Action::Redo),
            (Modifiers::COMMAND, Key::Z, Action::Undo),
            (Modifiers::COMMAND, Key::Y, Action::Redo),
            (Modifiers::COMMAND, Key::N, Action::New),
            (Modifiers::COMMAND, Key::O, Action::Open),
            (Modifiers::COMMAND, Key::S, Action::Save),
        ] {
            if camera_navigation
                && key == Key::S
                && input.modifiers.ctrl
                && !input.modifiers.mac_cmd
            {
                continue;
            }
            if input.consume_key(modifiers, key) {
                return Some(action);
            }
        }
        None
    })
}

fn with_extension(mut path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    path
}

fn preview_image_with_distance(
    scene: &Scene,
    max_width: f32,
    max_height: f32,
    distance: f32,
) -> egui::ColorImage {
    let scale = (max_width / scene.width as f32).min(max_height / scene.height as f32);
    let width = ((scene.width as f32 * scale).round() as u32).max(1);
    let height = ((scene.height as f32 * scale).round() as u32).max(1);
    let rgb = Renderer::new(scene, true)
        .with_distance(distance)
        .rgb(width, height);
    egui::ColorImage::from_rgb([width as usize, height as usize], &rgb)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn background_job<T: Send + 'static>(
    ctx: &Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        if let Ok(result) = result {
            let _ = send.send(result);
        }
        drop(send);
        ctx.request_repaint();
    });
    receive
}

#[cfg(test)]
#[path = "../Testing/unit/editor.rs"]
mod tests;

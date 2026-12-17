use egui::{
    Align2, Color32, Context, CornerRadius, Key, Modifiers, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Theme, Ui, Vec2, ViewportCommand,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::config::{AppConfig, ThemeMode, MAX_ZOOM, MIN_ZOOM};
use crate::editor::{detect_editors, open_in_editor, DetectedEditor};
use crate::icons::{icon_button, paint_icon, toolbar_divider, Icon};
use crate::images::ImageCache;
use crate::markdown::{parse_markdown, slugify, Document};
use crate::pdf::{export_pdf, print_document};
use crate::renderer::Renderer;
use crate::theme::Palette;
use crate::watcher::FileWatcher;

#[derive(Debug, Clone)]
enum NavTarget {
    Top,
    Slug(String),
}

pub struct MarkdownApp {
    config: AppConfig,
    current_file: Option<PathBuf>,
    document: Option<Document>,
    error_msg: Option<String>,
    toast: Option<(String, Instant)>,

    renderer: Renderer,
    images: ImageCache,
    watcher: FileWatcher,
    detected_editors: Vec<DetectedEditor>,

    last_applied_dark: Option<bool>,
    zen_mode: bool,
    show_settings: bool,
    assoc_status: Option<(bool, String)>,

    // Search state
    search_open: bool,
    search_focus_requested: bool,
    search_query: String,
    search_case_sensitive: bool,
    scroll_to_match: Option<usize>,

    // Navigation state (F7)
    scroll_to_slug: Option<String>,
    scroll_to_top: bool,
    nav_history: Vec<(PathBuf, NavTarget)>,
    nav_index: usize,

    // Debounced config save
    config_dirty: bool,
    last_config_save: Instant,
    last_rect: Option<(Option<f32>, Option<f32>, f32, f32)>,
}

impl MarkdownApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: AppConfig,
        initial_file: Option<PathBuf>,
    ) -> Self {
        crate::theme::setup_fonts(&cc.egui_ctx);
        cc.egui_ctx.options_mut(|o| {
            o.line_scroll_speed = 100.0;
        });

        let mut app = Self {
            config,
            current_file: None,
            document: None,
            error_msg: None,
            toast: None,
            renderer: Renderer::default(),
            images: ImageCache::default(),
            watcher: FileWatcher::new(),
            detected_editors: detect_editors(),
            last_applied_dark: None,
            zen_mode: false,
            show_settings: false,
            assoc_status: None,
            search_open: false,
            search_focus_requested: false,
            search_query: String::new(),
            search_case_sensitive: false,
            scroll_to_match: None,
            scroll_to_slug: None,
            scroll_to_top: false,
            nav_history: Vec::new(),
            nav_index: 0,
            config_dirty: false,
            last_config_save: Instant::now(),
            last_rect: None,
        };

        if let Some(path) = initial_file {
            app.open_file(path, &cc.egui_ctx, true);
        }

        app
    }

    fn resolved_dark(&self, ctx: &Context) -> bool {
        match self.config.theme {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::Auto => ctx.system_theme() == Some(Theme::Dark),
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn open_file(&mut self, path: PathBuf, ctx: &Context, push_history: bool) {
        let canonical = clean_path(path.canonicalize().unwrap_or(path));
        match fs::read_to_string(&canonical) {
            Ok(content) => {
                let doc = parse_markdown(&content);
                let title = canonical
                    .file_name()
                    .map(|n| format!("{} — Markdown Preview", n.to_string_lossy()))
                    .unwrap_or_else(|| "Markdown Preview".to_string());
                ctx.send_viewport_cmd(ViewportCommand::Title(title));

                self.watcher.watch(&canonical, ctx);
                self.document = Some(doc);
                self.current_file = Some(canonical.clone());
                self.error_msg = None;
                self.renderer.clear_selection();
                self.renderer.invalidate_search();
                self.images.clear();
                self.scroll_to_top = true;

                self.config.add_recent(canonical.clone());
                self.config_dirty = true;

                if push_history {
                    self.push_nav(canonical, NavTarget::Top);
                }
            }
            Err(e) => {
                self.error_msg = Some(format!(
                    "Impossibile aprire '{}': {e}",
                    canonical.display()
                ));
            }
        }
    }

    fn reload_current_file(&mut self) {
        let Some(path) = self.current_file.clone() else {
            return;
        };
        if let Ok(content) = fs::read_to_string(&path) {
            self.document = Some(parse_markdown(&content));
            self.renderer.invalidate_search();
            self.show_toast("File aggiornato");
        }
    }

    fn push_nav(&mut self, path: PathBuf, target: NavTarget) {
        if !self.nav_history.is_empty() && self.nav_index + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_index + 1);
        }
        self.nav_history.push((path, target));
        self.nav_index = self.nav_history.len() - 1;
    }

    fn can_go_back(&self) -> bool {
        self.nav_index > 0 && !self.nav_history.is_empty()
    }

    fn can_go_forward(&self) -> bool {
        self.nav_index + 1 < self.nav_history.len()
    }

    fn go_back(&mut self, ctx: &Context) {
        if !self.can_go_back() {
            return;
        }
        self.nav_index -= 1;
        let (path, target) = self.nav_history[self.nav_index].clone();
        self.apply_nav(path, target, ctx);
    }

    fn go_forward(&mut self, ctx: &Context) {
        if !self.can_go_forward() {
            return;
        }
        self.nav_index += 1;
        let (path, target) = self.nav_history[self.nav_index].clone();
        self.apply_nav(path, target, ctx);
    }

    fn apply_nav(&mut self, path: PathBuf, target: NavTarget, ctx: &Context) {
        if self.current_file.as_ref() != Some(&path) {
            self.open_file(path, ctx, false);
        }
        match target {
            NavTarget::Top => self.scroll_to_top = true,
            NavTarget::Slug(s) => self.scroll_to_slug = Some(s),
        }
    }

    fn pick_and_open_file(&mut self, ctx: &Context) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown", "mdown", "mkd", "txt"])
            .add_filter("Tutti i file", &["*"]);
        if let Some(cur) = &self.current_file {
            if let Some(parent) = cur.parent() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.pick_file() {
            self.open_file(path, ctx, true);
        }
    }

    fn trigger_export_pdf(&mut self) {
        let Some(doc) = &self.document else {
            return;
        };
        let default_name = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| format!("{}.pdf", s.to_string_lossy()))
            .unwrap_or_else(|| "documento.pdf".to_string());
        let mut dialog = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(&default_name);
        if let Some(parent) = self.current_file.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(parent);
        }
        if let Some(dest) = dialog.save_file() {
            let title = self.doc_title();
            match export_pdf(doc, &title, &dest) {
                Ok(()) => self.show_toast(format!("PDF salvato: {}", dest.display())),
                Err(e) => self.error_msg = Some(e),
            }
        }
    }

    fn trigger_print(&mut self) {
        let Some(doc) = &self.document else {
            return;
        };
        let title = self.doc_title();
        match print_document(doc, &title) {
            Ok(()) => self.show_toast("Inviato alla stampa"),
            Err(e) => self.show_toast(e),
        }
    }

    fn trigger_open_in_editor(&mut self, override_cmd: Option<&str>) {
        let Some(file) = &self.current_file else {
            return;
        };
        let cmd = override_cmd.unwrap_or(&self.config.editor_command);
        let args = if override_cmd.is_some() {
            ""
        } else {
            &self.config.editor_args
        };
        match open_in_editor(file, cmd, args) {
            Ok(()) => self.show_toast("Aperto nell'editor"),
            Err(e) => self.error_msg = Some(e),
        }
    }

    fn doc_title(&self) -> String {
        self.current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Documento".to_string())
    }

    fn adjust_zoom(&mut self, delta: f32) {
        self.config.zoom = (self.config.zoom + delta).clamp(MIN_ZOOM, MAX_ZOOM);
        self.config_dirty = true;
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        let typing_in_input = ctx.wants_keyboard_input();

        ctx.input_mut(|i| {
            // Ctrl + Scroll wheel zoom
            if i.modifiers.command_only() && i.raw_scroll_delta.y != 0.0 {
                let step = if i.raw_scroll_delta.y > 0.0 { 0.1 } else { -0.1 };
                self.config.zoom = (self.config.zoom + step).clamp(MIN_ZOOM, MAX_ZOOM);
                self.config_dirty = true;
                i.raw_scroll_delta.y = 0.0;
                i.smooth_scroll_delta.y = 0.0;
            }
        });

        let open_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O));
        let find_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F));
        let print_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P));
        let edit_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::E));
        let toc_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::B));
        let zoom_in = ctx.input_mut(|i| {
            i.consume_key(Modifiers::COMMAND, Key::Plus)
                || i.consume_key(Modifiers::COMMAND, Key::Equals)
        });
        let zoom_out = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Minus));
        let zoom_reset = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num0));
        let esc_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let f11_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11));
        let nav_back = ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft));
        let nav_fwd = ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowRight));

        if open_pressed {
            self.pick_and_open_file(ctx);
        }
        if find_pressed && self.document.is_some() {
            self.search_open = true;
            self.search_focus_requested = true;
        }
        if print_pressed && self.document.is_some() {
            self.trigger_print();
        }
        if edit_pressed && self.current_file.is_some() {
            self.trigger_open_in_editor(None);
        }
        if toc_pressed {
            self.config.show_toc = !self.config.show_toc;
            self.config_dirty = true;
        }
        if zoom_in {
            self.adjust_zoom(0.1);
        }
        if zoom_out {
            self.adjust_zoom(-0.1);
        }
        if zoom_reset {
            self.config.zoom = 1.0;
            self.config_dirty = true;
        }
        if f11_pressed {
            self.zen_mode = !self.zen_mode;
            if self.zen_mode {
                self.show_toast("Modalità Zen (premi F11 o Esc per uscire)");
            }
        }
        if esc_pressed {
            if self.show_settings {
                self.show_settings = false;
            } else if self.search_open {
                self.search_open = false;
                self.search_query.clear();
                self.renderer.invalidate_search();
            } else if self.zen_mode {
                self.zen_mode = false;
            } else {
                self.renderer.clear_selection();
            }
        }
        if nav_back {
            self.go_back(ctx);
        }
        if nav_fwd {
            self.go_forward(ctx);
        }

        if !typing_in_input && self.document.is_some() {
            let copy_pressed = ctx.input_mut(|i| {
                i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                    || i.consume_key(Modifiers::COMMAND, Key::C)
            });
            let select_all = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A));
            if copy_pressed {
                if let Some(txt) = self.renderer.selected_text() {
                    ctx.copy_text(txt);
                    self.show_toast("Testo copiato");
                }
            }
            if select_all {
                self.renderer.select_all();
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(first) = dropped.into_iter().next() {
            self.open_file(first, ctx, true);
        }
    }

    fn track_window_geometry(&mut self, ctx: &Context) {
        let (outer, inner) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
        let Some(inner) = inner else {
            return;
        };
        let (x, y) = outer.map(|r| (Some(r.min.x), Some(r.min.y))).unwrap_or((None, None));
        let cur = (x, y, inner.width(), inner.height());
        if self.last_rect != Some(cur) && cur.2 >= 360.0 && cur.3 >= 280.0 {
            self.last_rect = Some(cur);
            self.config.window_x = x;
            self.config.window_y = y;
            self.config.window_width = cur.2;
            self.config.window_height = cur.3;
            self.config_dirty = true;
        }
        if self.config_dirty && self.last_config_save.elapsed() >= Duration::from_millis(600) {
            self.config.save();
            self.config_dirty = false;
            self.last_config_save = Instant::now();
        }
    }

    fn ui_toolbar(&mut self, ui: &mut Ui, ctx: &Context, palette: &Palette) {
        let has_doc = self.document.is_some();
        let row_h = 30.0;
        ui.set_min_height(row_h);

        let bar_rect = ui.available_rect_before_wrap();

        // Subtle centered document filename (Obsidian / Preview style)
        if bar_rect.width() > 620.0 {
            if let Some(path) = &self.current_file {
                let raw_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let display_name = truncate_label(&raw_name, 36);
                let center = Pos2::new(bar_rect.center().x, bar_rect.top() + row_h * 0.5);
                ui.painter().text(
                    center,
                    Align2::CENTER_CENTER,
                    display_name,
                    egui::FontId::proportional(13.0),
                    palette.muted,
                );
            }
        }

        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);

            // --- LEFT: Navigation & File menu ---
            if icon_button(
                ui,
                Icon::Sidebar,
                Vec2::splat(28.0),
                self.config.show_toc,
                true,
                palette,
            )
            .on_hover_text("Sommario (Ctrl+B)")
            .clicked()
            {
                self.config.show_toc = !self.config.show_toc;
                self.config_dirty = true;
            }

            if icon_button(
                ui,
                Icon::ChevronLeft,
                Vec2::new(26.0, 28.0),
                false,
                self.can_go_back(),
                palette,
            )
            .on_hover_text("Indietro (Alt+Left)")
            .clicked()
            {
                self.go_back(ctx);
            }

            if icon_button(
                ui,
                Icon::ChevronRight,
                Vec2::new(26.0, 28.0),
                false,
                self.can_go_forward(),
                palette,
            )
            .on_hover_text("Avanti (Alt+Right)")
            .clicked()
            {
                self.go_forward(ctx);
            }

            toolbar_divider(ui, palette, 22.0);

            let file_btn = ghost_dropdown_button(ui, None, "File", palette);
            let file_popup_id = ui.make_persistent_id("file_menu_popup");
            if file_btn.clicked() {
                ui.memory_mut(|m| m.toggle_popup(file_popup_id));
            }
            egui::popup_below_widget(
                ui,
                file_popup_id,
                &file_btn,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    ui.set_min_width(220.0);
                    if menu_item(ui, "Apri file…", "Ctrl+O", true, palette) {
                        ui.memory_mut(|m| m.close_popup());
                        self.pick_and_open_file(ctx);
                    }

                    if !self.config.recent_files.is_empty() {
                        ui.add_space(2.0);
                        ui.menu_button(RichText::new("  File recenti").size(13.0), |ui| {
                            ui.set_min_width(210.0);
                            let recents = self.config.recent_files.clone();
                            for path in recents {
                                let label = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path.display().to_string());
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 24.0],
                                        egui::Button::new(RichText::new(truncate_label(&label, 34)).size(13.0)),
                                    )
                                    .on_hover_text(path.display().to_string())
                                    .clicked()
                                {
                                    self.open_file(path, ctx, true);
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            if menu_item(ui, "Cancella elenco", "", true, palette) {
                                self.config.recent_files.clear();
                                self.config_dirty = true;
                                ui.close_menu();
                            }
                        });
                    }

                    ui.separator();

                    if menu_item(ui, "Esporta in PDF…", "", has_doc, palette) {
                        ui.memory_mut(|m| m.close_popup());
                        self.trigger_export_pdf();
                    }
                    if menu_item(ui, "Stampa…", "Ctrl+P", has_doc, palette) {
                        ui.memory_mut(|m| m.close_popup());
                        self.trigger_print();
                    }
                },
            );

            // --- RIGHT: Search, Edit pill, Theme dropdown, Overflow menu ---
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

                // Overflow menu (⋯)
                let more_popup_id = ui.make_persistent_id("more_menu_popup");
                let more_open = ui.memory(|m| m.is_popup_open(more_popup_id));
                let more_btn = icon_button(
                    ui,
                    Icon::MoreHoriz,
                    Vec2::splat(28.0),
                    more_open,
                    true,
                    palette,
                )
                .on_hover_text("Altre opzioni");
                if more_btn.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(more_popup_id));
                }
                egui::popup_below_widget(
                    ui,
                    more_popup_id,
                    &more_btn,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(220.0);
                        if menu_check_item(ui, "Larghezza piena", "", self.config.full_width, true, palette) {
                            self.config.full_width = !self.config.full_width;
                            self.config_dirty = true;
                        }
                        if menu_check_item(ui, "Barra di stato", "", self.config.show_status_bar, true, palette) {
                            self.config.show_status_bar = !self.config.show_status_bar;
                            self.config_dirty = true;
                        }
                        if menu_item(ui, "Modalità Zen", "F11", true, palette) {
                            self.zen_mode = true;
                            ui.memory_mut(|m| m.close_popup());
                        }
                        ui.separator();
                        // Zoom controls inside overflow menu (also available when status bar is hidden)
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(RichText::new("Zoom").size(13.0).color(palette.muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(ui, Icon::Plus, Vec2::splat(22.0), false, true, palette).clicked() {
                                    self.adjust_zoom(0.1);
                                }
                                let pct = format!("{}%", (self.config.zoom * 100.0).round() as i32);
                                if ui
                                    .button(RichText::new(pct).size(12.5))
                                    .on_hover_text("Ripristina 100%")
                                    .clicked()
                                {
                                    self.config.zoom = 1.0;
                                    self.config_dirty = true;
                                }
                                if icon_button(ui, Icon::Minus, Vec2::splat(22.0), false, true, palette).clicked() {
                                    self.adjust_zoom(-0.1);
                                }
                            });
                        });
                        ui.separator();
                        if menu_item(ui, "Impostazioni…", "", true, palette) {
                            self.detected_editors = detect_editors();
                            self.show_settings = true;
                            ui.memory_mut(|m| m.close_popup());
                        }
                    },
                );

                // Theme dropdown menu (Auto / Light / Dark)
                let theme_icon = match self.config.theme {
                    ThemeMode::Auto => Icon::ThemeAuto,
                    ThemeMode::Light => Icon::Sun,
                    ThemeMode::Dark => Icon::Moon,
                };
                let theme_popup_id = ui.make_persistent_id("theme_menu_popup");
                let theme_btn = ghost_dropdown_button(
                    ui,
                    Some(theme_icon),
                    self.config.theme.label(),
                    palette,
                )
                .on_hover_text("Scegli tema");
                if theme_btn.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(theme_popup_id));
                }
                egui::popup_below_widget(
                    ui,
                    theme_popup_id,
                    &theme_btn,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(155.0);
                        for (mode, label) in [
                            (ThemeMode::Auto, "Auto (sistema)"),
                            (ThemeMode::Light, "Light"),
                            (ThemeMode::Dark, "Dark"),
                        ] {
                            if menu_check_item(ui, label, "", self.config.theme == mode, true, palette) {
                                self.config.theme = mode;
                                self.config_dirty = true;
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                    },
                );

                toolbar_divider(ui, palette, 22.0);

                // Primary split pill: [✏ Modifica | ▾]
                let edit_popup_id = ui.make_persistent_id("edit_menu_popup");
                let (edit_main_clicked, edit_drop_resp) =
                    edit_split_button(ui, has_doc, palette);
                if edit_main_clicked {
                    self.trigger_open_in_editor(None);
                }
                if edit_drop_resp.clicked() && has_doc {
                    self.detected_editors = detect_editors();
                    ui.memory_mut(|m| m.toggle_popup(edit_popup_id));
                }
                egui::popup_below_widget(
                    ui,
                    edit_popup_id,
                    &edit_drop_resp,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(210.0);
                        let configured_name = if self.config.editor_command.is_empty() {
                            "Predefinito di sistema".to_string()
                        } else {
                            self.detected_editors
                                .iter()
                                .find(|e| e.command == self.config.editor_command)
                                .map(|e| e.name.clone())
                                .unwrap_or_else(|| truncate_label(&self.config.editor_command, 22))
                        };
                        if menu_item(ui, &format!("Apri con {configured_name}"), "Ctrl+E", has_doc, palette) {
                            self.trigger_open_in_editor(None);
                            ui.memory_mut(|m| m.close_popup());
                        }
                        if !self.detected_editors.is_empty() {
                            ui.separator();
                            let editors = self.detected_editors.clone();
                            for ed in editors {
                                if menu_item(ui, &ed.name, "", has_doc, palette) {
                                    self.trigger_open_in_editor(Some(&ed.command));
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "Configura editor…", "", true, palette) {
                            self.detected_editors = detect_editors();
                            self.show_settings = true;
                            ui.memory_mut(|m| m.close_popup());
                        }
                    },
                );

                ui.add_space(2.0);

                // Search icon button (opens floating overlay)
                if icon_button(
                    ui,
                    Icon::Search,
                    Vec2::splat(28.0),
                    self.search_open,
                    has_doc,
                    palette,
                )
                .on_hover_text("Cerca nel documento (Ctrl+F)")
                .clicked()
                {
                    self.search_open = !self.search_open;
                    if self.search_open {
                        self.search_focus_requested = true;
                    } else {
                        self.search_query.clear();
                        self.renderer.invalidate_search();
                    }
                }
            });
        });
    }

    fn ui_floating_search(&mut self, ctx: &Context, palette: &Palette) {
        let top_offset = if self.zen_mode { 14.0 } else { 52.0 };
        egui::Area::new(egui::Id::new("floating_search"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-18.0, top_offset))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(palette.panel_bg)
                    .stroke(Stroke::new(1.0_f32, palette.hr))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(egui::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 0,
                        color: Color32::from_black_alpha(if palette.is_dark { 100 } else { 36 }),
                    })
                    .inner_margin(Vec2::new(10.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                            let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            paint_icon(ui.painter(), ic_rect, Icon::Search, palette.muted);
                            ui.add_space(2.0);

                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .desired_width(200.0)
                                    .frame(false)
                                    .hint_text("Cerca nel documento…"),
                            );
                            if self.search_focus_requested {
                                resp.request_focus();
                                self.search_focus_requested = false;
                            }
                            if resp.changed() {
                                self.renderer
                                    .update_search(&self.search_query, self.search_case_sensitive);
                                if !self.renderer.search_matches.is_empty() {
                                    self.scroll_to_match = Some(0);
                                }
                            }
                            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            let shift = ui.input(|i| i.modifiers.shift);
                            if enter {
                                resp.request_focus();
                                if shift {
                                    self.prev_match();
                                } else {
                                    self.next_match();
                                }
                            }

                            let total = self.renderer.search_matches.len();
                            if !self.search_query.is_empty() {
                                let counter = if total == 0 {
                                    "0/0".to_string()
                                } else {
                                    format!("{}/{}", self.renderer.active_match + 1, total)
                                };
                                ui.label(
                                    RichText::new(counter)
                                        .size(12.0)
                                        .color(if total == 0 {
                                            Color32::from_rgb(220, 38, 38)
                                        } else {
                                            palette.muted
                                        }),
                                );
                            }

                            let aa_btn = ui
                                .add_sized(
                                    [24.0, 24.0],
                                    egui::Button::new(RichText::new("Aa").size(12.0).color(
                                        if self.search_case_sensitive {
                                            palette.accent
                                        } else {
                                            palette.muted
                                        },
                                    ))
                                    .fill(if self.search_case_sensitive {
                                        palette.active_pill
                                    } else {
                                        Color32::TRANSPARENT
                                    }),
                                )
                                .on_hover_text("Distingui maiuscole/minuscole");
                            if aa_btn.clicked() {
                                self.search_case_sensitive = !self.search_case_sensitive;
                                self.renderer
                                    .update_search(&self.search_query, self.search_case_sensitive);
                                if !self.renderer.search_matches.is_empty() {
                                    self.scroll_to_match = Some(0);
                                }
                            }

                            if icon_button(ui, Icon::ChevronUp, Vec2::splat(24.0), false, total > 0, palette)
                                .on_hover_text("Precedente (Shift+Invio)")
                                .clicked()
                            {
                                self.prev_match();
                            }
                            if icon_button(ui, Icon::ChevronDown, Vec2::splat(24.0), false, total > 0, palette)
                                .on_hover_text("Successivo (Invio)")
                                .clicked()
                            {
                                self.next_match();
                            }
                            if icon_button(ui, Icon::Close, Vec2::splat(24.0), false, true, palette)
                                .on_hover_text("Chiudi (Esc)")
                                .clicked()
                            {
                                self.search_open = false;
                                self.search_query.clear();
                                self.renderer.invalidate_search();
                            }
                        });
                    });
            });
    }

    fn next_match(&mut self) {
        let total = self.renderer.search_matches.len();
        if total == 0 {
            return;
        }
        self.renderer.active_match = (self.renderer.active_match + 1) % total;
        self.scroll_to_match = Some(self.renderer.active_match);
    }

    fn prev_match(&mut self) {
        let total = self.renderer.search_matches.len();
        if total == 0 {
            return;
        }
        self.renderer.active_match = (self.renderer.active_match + total - 1) % total;
        self.scroll_to_match = Some(self.renderer.active_match);
    }

    fn ui_toc(&mut self, ui: &mut Ui, palette: &Palette) {
        ui.heading("Sommario");
        ui.separator();
        let Some(doc) = &self.document else {
            ui.label(RichText::new("Nessun documento aperto").color(palette.muted));
            return;
        };
        if doc.toc.is_empty() {
            ui.label(RichText::new("Nessun titolo trovato").color(palette.muted));
            return;
        }
        let entries = doc.toc.clone();
        ScrollArea::vertical().id_salt("toc_scroll").show(ui, |ui| {
            for entry in entries {
                let indent = (entry.level.saturating_sub(1) as f32) * 12.0;
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    let text = RichText::new(&entry.title).size(13.5);
                    if ui.selectable_label(false, text).clicked() {
                        self.scroll_to_slug = Some(entry.slug.clone());
                        if let Some(cur) = self.current_file.clone() {
                            self.push_nav(cur, NavTarget::Slug(entry.slug));
                        }
                    }
                });
            }
        });
    }

    fn ui_settings(&mut self, ctx: &Context) {
        let mut open = self.show_settings;
        egui::Window::new("Impostazioni")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(440.0)
            .show(ctx, |ui| {
                ui.heading("Editor esterno");
                ui.add_space(4.0);

                // Auto-detected dropdown (D4-B)
                let current_label = if self.config.editor_command.is_empty() {
                    "Predefinito di sistema".to_string()
                } else {
                    self.detected_editors
                        .iter()
                        .find(|e| e.command == self.config.editor_command)
                        .map(|e| e.name.clone())
                        .unwrap_or_else(|| "Personalizzato".to_string())
                };
                egui::ComboBox::from_label("Editor rilevati")
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.config.editor_command.is_empty(),
                                "Predefinito di sistema",
                            )
                            .clicked()
                        {
                            self.config.editor_command.clear();
                            self.config_dirty = true;
                        }
                        for ed in &self.detected_editors {
                            if ui
                                .selectable_label(self.config.editor_command == ed.command, &ed.name)
                                .clicked()
                            {
                                self.config.editor_command = ed.command.clone();
                                self.config_dirty = true;
                            }
                        }
                    });

                ui.add_space(6.0);
                ui.label("Percorso o comando personalizzato:");
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.config.editor_command)
                            .desired_width(320.0)
                            .hint_text("Es. C:\\...\\Code.exe oppure vuoto per predefinito"),
                    );
                    if resp.changed() {
                        self.config_dirty = true;
                    }
                    if ui.button("Sfoglia…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                            self.config.editor_command = p.to_string_lossy().to_string();
                            self.config_dirty = true;
                        }
                    }
                });

                ui.add_space(4.0);
                ui.label("Argomenti opzionali (usa {file} se vuoi posizionare il percorso):");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.editor_args)
                            .desired_width(400.0)
                            .hint_text("Es. --reuse-window {file}"),
                    )
                    .changed()
                {
                    self.config_dirty = true;
                }

                ui.separator();
                ui.heading("Visualizzazione");
                if ui
                    .checkbox(
                        &mut self.config.allow_remote_images,
                        "Carica immagini remote (HTTP/HTTPS)",
                    )
                    .changed()
                {
                    self.images.clear();
                    self.config_dirty = true;
                }
                if ui
                    .checkbox(
                        &mut self.config.show_status_bar,
                        "Mostra barra di stato (parole e tempo di lettura)",
                    )
                    .changed()
                {
                    self.config_dirty = true;
                }

                ui.separator();
                egui::ComboBox::from_label("Tema")
                    .selected_text(match self.config.theme {
                        ThemeMode::Auto => "Auto (sistema)",
                        ThemeMode::Light => "Light",
                        ThemeMode::Dark => "Dark",
                    })
                    .show_ui(ui, |ui| {
                        for (mode, label) in [
                            (ThemeMode::Auto, "Auto (sistema)"),
                            (ThemeMode::Light, "Light"),
                            (ThemeMode::Dark, "Dark"),
                        ] {
                            if ui.selectable_label(self.config.theme == mode, label).clicked() {
                                self.config.theme = mode;
                                self.config_dirty = true;
                            }
                        }
                    });

                ui.separator();
                ui.heading("Associazione file");
                ui.add_space(4.0);
                let btn = egui::Button::new("Imposta come app predefinita per .md")
                    .stroke(Stroke::new(1.0_f32, ctx.style().visuals.widgets.noninteractive.bg_stroke.color))
                    .corner_radius(CornerRadius::same(6));
                if ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    match crate::assoc::register_default_markdown_app() {
                        Ok(msg) => self.assoc_status = Some((true, msg)),
                        Err(err) => self.assoc_status = Some((false, err)),
                    }
                }
                if let Some((ok, msg)) = &self.assoc_status {
                    let color = if *ok {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        Color32::from_rgb(220, 38, 38)
                    };
                    ui.add_space(4.0);
                    ui.label(RichText::new(msg).small().color(color));
                }

                ui.add_space(8.0);
                if let Some(cfg_path) = AppConfig::config_path() {
                    ui.label(
                        RichText::new(format!("File config: {}", cfg_path.display()))
                            .small()
                            .weak(),
                    );
                }
            });
        self.show_settings = open;
    }

    fn ui_welcome(&mut self, ui: &mut Ui, ctx: &Context, palette: &Palette) {
        ui.vertical_centered(|ui| {
            ui.add_space(90.0);
            ui.label(
                RichText::new("Markdown Preview")
                    .size(32.0)
                    .strong()
                    .color(palette.heading),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("Trascina qui un file .md oppure clicca per aprirlo.")
                    .size(15.0)
                    .color(palette.muted),
            );
            ui.add_space(20.0);
            if ui
                .add_sized(
                    [210.0, 38.0],
                    egui::Button::new(RichText::new("Apri file Markdown…").color(Color32::WHITE).size(14.0))
                        .fill(palette.accent_bg)
                        .corner_radius(CornerRadius::same(8)),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.pick_and_open_file(ctx);
            }

            if !self.config.recent_files.is_empty() {
                ui.add_space(36.0);
                ui.label(RichText::new("File recenti").size(15.0).strong().color(palette.heading));
                ui.add_space(8.0);
                let recents = self.config.recent_files.clone();
                for path in recents.into_iter().take(6) {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string());
                    if ui
                        .link(name)
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        self.open_file(path, ctx, true);
                    }
                }
            }
        });
    }

    fn handle_clicked_link(&mut self, url: &str, ctx: &Context) {
        if let Some(anchor) = url.strip_prefix('#') {
            let slug = slugify(anchor);
            self.scroll_to_slug = Some(slug.clone());
            if let Some(cur) = self.current_file.clone() {
                self.push_nav(cur, NavTarget::Slug(slug));
            }
            return;
        }
        if url.starts_with("http://")
            || url.starts_with("https://")
            || url.starts_with("mailto:")
        {
            if let Err(e) = open::that(url) {
                self.error_msg = Some(format!("Impossibile aprire il link '{url}': {e}"));
            }
            return;
        }
        // Relative local file link
        let base_dir = self.current_file.as_ref().and_then(|p| p.parent());
        let target = if let Some(dir) = base_dir {
            dir.join(url)
        } else {
            PathBuf::from(url)
        };
        if target.exists() {
            let is_md = target
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "md" | "markdown" | "mdown" | "mkd"
                    )
                });
            if is_md {
                self.open_file(target, ctx, true);
            } else {
                let _ = open::that(target);
            }
        }
    }
}

impl eframe::App for MarkdownApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // Apply theme when changed
        let is_dark = self.resolved_dark(ctx);
        let palette = if is_dark {
            Palette::dark()
        } else {
            Palette::light()
        };
        if self.last_applied_dark != Some(is_dark) {
            palette.apply_to_ctx(ctx);
            self.last_applied_dark = Some(is_dark);
        }

        // Poll async images & hot-reload watcher
        self.images.poll(ctx);
        if self.watcher.poll_changed() {
            self.reload_current_file();
        }

        // Expire toast after 3 seconds
        if let Some((_, at)) = &self.toast {
            if at.elapsed() >= Duration::from_secs(3) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);
        self.track_window_geometry(ctx);

        // Top toolbar (hidden in Zen mode)
        if !self.zen_mode {
            egui::TopBottomPanel::top("toolbar")
                .show_separator_line(false)
                .frame(
                    egui::Frame::side_top_panel(&ctx.style())
                        .fill(palette.panel_bg)
                        .stroke(Stroke::new(1.0_f32, palette.hr))
                        .inner_margin(Vec2::new(12.0, 6.0)),
                )
                .show(ctx, |ui| {
                    self.ui_toolbar(ui, ctx, &palette);
                });
        }

        // Error banner
        if let Some(err) = self.error_msg.clone() {
            egui::TopBottomPanel::top("error_bar").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(err).color(egui::Color32::from_rgb(220, 38, 38)));
                    if icon_button(ui, Icon::Close, Vec2::splat(20.0), false, true, &palette).clicked() {
                        self.error_msg = None;
                    }
                });
            });
        }

        // Bottom status bar (F10)
        if self.config.show_status_bar && !self.zen_mode {
            egui::TopBottomPanel::bottom("status_bar")
                .show_separator_line(false)
                .frame(
                    egui::Frame::side_top_panel(&ctx.style())
                        .fill(palette.panel_bg)
                        .stroke(Stroke::new(1.0_f32, palette.hr))
                        .inner_margin(Vec2::new(12.0, 3.0)),
                )
                .show(ctx, |ui| {
                    ui.set_min_height(22.0);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                        if let Some(path) = &self.current_file {
                            ui.label(
                                RichText::new(path.display().to_string())
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                        }
                        if let Some((msg, _)) = &self.toast {
                            ui.label(RichText::new("·").size(11.5).color(palette.muted));
                            ui.label(RichText::new(msg).size(11.5).color(palette.accent));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            if icon_button(ui, Icon::Plus, Vec2::splat(20.0), false, true, &palette)
                                .on_hover_text("Aumenta zoom (Ctrl++)")
                                .clicked()
                            {
                                self.adjust_zoom(0.1);
                            }
                            let zoom_pct =
                                format!("{}%", (self.config.zoom * 100.0).round() as i32);
                            if ui
                                .add_sized(
                                    [40.0, 20.0],
                                    egui::Button::new(
                                        RichText::new(zoom_pct).size(11.5).color(palette.muted),
                                    ),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Ripristina zoom 100% (Ctrl+0)")
                                .clicked()
                            {
                                self.config.zoom = 1.0;
                                self.config_dirty = true;
                            }
                            if icon_button(ui, Icon::Minus, Vec2::splat(20.0), false, true, &palette)
                                .on_hover_text("Riduci zoom (Ctrl+-)")
                                .clicked()
                            {
                                self.adjust_zoom(-0.1);
                            }

                            if let Some(doc) = &self.document {
                                toolbar_divider(ui, &palette, 16.0);
                                let info = format!(
                                    "{} parole  ·  ~{} min",
                                    doc.word_count, doc.reading_minutes
                                );
                                ui.label(RichText::new(info).size(11.5).color(palette.muted));
                            }
                        });
                    });
                });
        }

        // Left TOC panel (F2)
        if self.config.show_toc && !self.zen_mode {
            egui::SidePanel::left("toc_panel")
                .resizable(true)
                .default_width(230.0)
                .width_range(160.0..=420.0)
                .frame(
                    egui::Frame::side_top_panel(&ctx.style())
                        .fill(palette.panel_bg)
                        .inner_margin(10.0),
                )
                .show(ctx, |ui| {
                    self.ui_toc(ui, &palette);
                });
        }

        // Main document viewport
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(palette.bg).inner_margin(0.0))
            .show(ctx, |ui| {
                let Some(doc) = self.document.clone() else {
                    self.ui_welcome(ui, ctx, &palette);
                    return;
                };

                let base_dir: Option<PathBuf> =
                    self.current_file.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
                let scroll_slug = self.scroll_to_slug.take();
                let scroll_match = self.scroll_to_match.take();

                let mut scroll = ScrollArea::vertical()
                    .id_salt("doc_scroll")
                    .drag_to_scroll(false)
                    .auto_shrink([false, false]);
                if self.scroll_to_top {
                    scroll = scroll.vertical_scroll_offset(0.0);
                    self.scroll_to_top = false;
                }

                let mut clicked_link = None;
                let mut copied_code = None;

                let area_out = scroll.show(ui, |ui| {
                    let out = self.renderer.render_document(
                        ui,
                        &doc,
                        &palette,
                        self.config.zoom,
                        self.config.full_width,
                        base_dir.as_deref(),
                        self.config.allow_remote_images,
                        &mut self.images,
                        scroll_slug.as_deref(),
                        scroll_match,
                    );
                    clicked_link = out.clicked_link;
                    copied_code = out.copied_code;
                });

                // Context menu on document viewport
                let resp = ui.interact(
                    area_out.inner_rect,
                    egui::Id::new("doc_ctx_menu"),
                    egui::Sense::click(),
                );
                resp.context_menu(|ui| {
                    let has_sel = self.renderer.selected_text().is_some();
                    if ui.add_enabled(has_sel, egui::Button::new("Copia")).clicked() {
                        if let Some(txt) = self.renderer.selected_text() {
                            ctx.copy_text(txt);
                            self.show_toast("Testo copiato");
                        }
                        ui.close_menu();
                    }
                    if ui.button("Seleziona tutto").clicked() {
                        self.renderer.select_all();
                        ui.close_menu();
                    }
                });

                if self.search_open && !self.search_query.is_empty() {
                    self.renderer
                        .update_search(&self.search_query, self.search_case_sensitive);
                }

                if let Some(code) = copied_code {
                    ctx.copy_text(code);
                    self.show_toast("Codice copiato");
                }
                if let Some(url) = clicked_link {
                    self.handle_clicked_link(&url, ctx);
                }
            });

        if self.search_open {
            self.ui_floating_search(ctx, &palette);
        }

        if self.zen_mode && !self.search_open {
            egui::Area::new(egui::Id::new("zen_exit_pill"))
                .order(egui::Order::Foreground)
                .anchor(Align2::RIGHT_TOP, Vec2::new(-16.0, 12.0))
                .show(ctx, |ui| {
                    let btn = egui::Button::new(
                        RichText::new("Esci da Zen (F11)").size(11.5).color(palette.muted),
                    )
                    .fill(palette.panel_bg.gamma_multiply(0.85))
                    .stroke(Stroke::new(1.0_f32, palette.hr))
                    .corner_radius(CornerRadius::same(12));
                    if ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.zen_mode = false;
                    }
                });
        }

        if self.show_settings {
            self.ui_settings(ctx);
        }

        // Visual hint when dragging a file over the window
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            let screen = ctx.screen_rect();
            painter.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(120));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Rilascia il file Markdown per aprirlo",
                egui::FontId::proportional(22.0),
                egui::Color32::WHITE,
            );
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.config.save();
    }
}

fn ghost_dropdown_button(
    ui: &mut Ui,
    leading: Option<Icon>,
    label: &str,
    palette: &Palette,
) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, palette.text);
    let pad_x = 8.0;
    let icon_w = if leading.is_some() { 15.0 + 5.0 } else { 0.0 };
    let chev_w = 12.0 + 3.0;
    let total_w = pad_x + icon_w + galley.size().x + chev_w + pad_x * 0.7;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 28.0), Sense::click());

    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), palette.hover_strong);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), palette.hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let fg = if resp.hovered() { palette.heading } else { palette.text };
    let mut x = rect.left() + pad_x;
    let cy = rect.center().y;
    if let Some(ic) = leading {
        let ir = Rect::from_center_size(Pos2::new(x + 7.5, cy), Vec2::splat(14.5));
        paint_icon(ui.painter(), ir, ic, fg);
        x += icon_w;
    }
    ui.painter().text(
        Pos2::new(x, cy),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        fg,
    );
    x += galley.size().x + 4.0;
    let cr = Rect::from_center_size(Pos2::new(x + 5.0, cy + 0.5), Vec2::splat(11.0));
    paint_icon(ui.painter(), cr, Icon::ChevronDown, palette.muted);
    resp
}

fn edit_split_button(ui: &mut Ui, enabled: bool, palette: &Palette) -> (bool, egui::Response) {
    let total_h = 28.0;
    let main_w = 88.0;
    let drop_w = 24.0;
    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(main_w + drop_w, total_h), Sense::hover());

    let main_rect = Rect::from_min_size(full_rect.min, Vec2::new(main_w, total_h));
    let drop_rect = Rect::from_min_size(Pos2::new(full_rect.min.x + main_w, full_rect.min.y), Vec2::new(drop_w, total_h));

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let main_resp = ui
        .interact(main_rect, ui.make_persistent_id("edit_split_main"), sense)
        .on_hover_text("Apri nell'editor esterno (Ctrl+E)");
    let drop_resp = ui
        .interact(drop_rect, ui.make_persistent_id("edit_split_drop"), sense)
        .on_hover_text("Scegli editor…");

    let (base_bg, hover_bg, fg) = if enabled {
        (palette.accent_bg, palette.accent_bg_hover, Color32::WHITE)
    } else {
        (
            palette.hover_bg,
            palette.hover_bg,
            palette.muted.gamma_multiply(0.5),
        )
    };

    let main_fill = if enabled && main_resp.hovered() { hover_bg } else { base_bg };
    let drop_fill = if enabled && drop_resp.hovered() { hover_bg } else { base_bg };

    ui.painter().rect_filled(
        main_rect,
        CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 },
        main_fill,
    );
    ui.painter().rect_filled(
        drop_rect,
        CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 },
        drop_fill,
    );

    if enabled && (main_resp.hovered() || drop_resp.hovered()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Subtle divider between main button and dropdown arrow
    let sep_color = if enabled {
        Color32::from_white_alpha(65)
    } else {
        palette.hr
    };
    ui.painter().line_segment(
        [
            Pos2::new(drop_rect.left(), drop_rect.top() + 5.0),
            Pos2::new(drop_rect.left(), drop_rect.bottom() - 5.0),
        ],
        Stroke::new(1.0_f32, sep_color),
    );

    let ir = Rect::from_center_size(Pos2::new(main_rect.left() + 17.0, main_rect.center().y), Vec2::splat(13.0));
    paint_icon(ui.painter(), ir, Icon::Edit, fg);
    ui.painter().text(
        Pos2::new(main_rect.left() + 28.0, main_rect.center().y),
        Align2::LEFT_CENTER,
        "Modifica",
        egui::FontId::proportional(13.0),
        fg,
    );

    let cr = Rect::from_center_size(drop_rect.center() + Vec2::new(0.0, 0.5), Vec2::splat(11.0));
    paint_icon(ui.painter(), cr, Icon::ChevronDown, fg);

    let _ = StrokeKind::Middle;
    (enabled && main_resp.clicked(), drop_resp)
}

fn menu_item(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool, palette: &Palette) -> bool {
    menu_item_inner(ui, label, shortcut, None, enabled, palette)
}

fn menu_check_item(
    ui: &mut Ui,
    label: &str,
    shortcut: &str,
    checked: bool,
    enabled: bool,
    palette: &Palette,
) -> bool {
    menu_item_inner(ui, label, shortcut, Some(checked), enabled, palette)
}

fn menu_item_inner(
    ui: &mut Ui,
    label: &str,
    shortcut: &str,
    checked: Option<bool>,
    enabled: bool,
    palette: &Palette,
) -> bool {
    let w = ui.available_width().max(140.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), sense);

    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(5), palette.hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let fg = if !enabled {
        palette.muted.gamma_multiply(0.45)
    } else if resp.hovered() {
        palette.heading
    } else {
        palette.text
    };

    let text_x = if let Some(is_checked) = checked {
        if is_checked {
            let ic_rect = Rect::from_center_size(
                Pos2::new(rect.left() + 14.0, rect.center().y),
                Vec2::splat(13.0),
            );
            paint_icon(ui.painter(), ic_rect, Icon::Check, palette.accent);
        }
        rect.left() + 26.0
    } else {
        rect.left() + 8.0
    };

    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        fg,
    );
    if !shortcut.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            egui::FontId::proportional(11.5),
            palette.muted,
        );
    }
    enabled && resp.clicked()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars.saturating_sub(1)].iter().collect();
        out.push('…');
        out
    }
}

fn clean_path(path: PathBuf) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(s) = path.to_str() {
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(stripped);
            }
        }
    }
    path
}

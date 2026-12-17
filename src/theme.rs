use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::sync::Arc;

pub const FONT_REGULAR: &str = "inter_regular";
pub const FONT_BOLD: &str = "inter_bold";
pub const FONT_ITALIC: &str = "inter_italic";
pub const FONT_BOLD_ITALIC: &str = "inter_bold_italic";
pub const FONT_MONO: &str = "jb_mono";
pub const FONT_MONO_BOLD: &str = "jb_mono_bold";

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        FONT_REGULAR.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_BOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Bold.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_ITALIC.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Italic.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_BOLD_ITALIC.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-BoldItalic.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_MONO.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        FONT_MONO_BOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Bold.ttf"
        ))),
    );

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    // Primary Proportional & Monospace
    let mut prop = vec![FONT_REGULAR.to_owned()];
    prop.extend(default_prop.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop);

    let mut mono = vec![FONT_MONO.to_owned()];
    mono.extend(default_mono.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, mono);

    // Explicit weight/style families (with fallback to Inter Regular and egui defaults for Unicode)
    for (name, primary, is_mono) in [
        (FONT_BOLD, FONT_BOLD, false),
        (FONT_ITALIC, FONT_ITALIC, false),
        (FONT_BOLD_ITALIC, FONT_BOLD_ITALIC, false),
        (FONT_MONO_BOLD, FONT_MONO_BOLD, true),
    ] {
        let mut list = vec![primary.to_owned()];
        if is_mono {
            list.push(FONT_MONO.to_owned());
            list.extend(default_mono.iter().cloned());
        } else {
            list.push(FONT_REGULAR.to_owned());
            list.extend(default_prop.iter().cloned());
        }
        fonts.families.insert(FontFamily::Name(name.into()), list);
    }

    ctx.set_fonts(fonts);
}

pub fn font_id(size: f32, bold: bool, italic: bool, code: bool) -> FontId {
    let family = match (code, bold, italic) {
        (true, true, _) => FontFamily::Name(FONT_MONO_BOLD.into()),
        (true, false, _) => FontFamily::Monospace,
        (false, true, true) => FontFamily::Name(FONT_BOLD_ITALIC.into()),
        (false, true, false) => FontFamily::Name(FONT_BOLD.into()),
        (false, false, true) => FontFamily::Name(FONT_ITALIC.into()),
        (false, false, false) => FontFamily::Proportional,
    };
    FontId::new(size, family)
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub panel_bg: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub heading: Color32,
    pub link: Color32,
    pub code_bg: Color32,
    pub code_inline_bg: Color32,
    pub code_border: Color32,
    pub quote_bg: Color32,
    pub quote_border: Color32,
    pub hr: Color32,
    pub table_header_bg: Color32,
    pub table_alt_bg: Color32,
    pub table_border: Color32,
    pub selection_bg: Color32,
    pub search_bg: Color32,
    pub search_active_bg: Color32,
    pub accent: Color32,
    pub accent_bg: Color32,
    pub accent_bg_hover: Color32,
    pub hover_bg: Color32,
    pub hover_strong: Color32,
    pub active_pill: Color32,
    pub card_bg: Color32,
    pub syntect_theme: &'static str,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: Color32::from_rgb(252, 252, 253),
            panel_bg: Color32::from_rgb(243, 244, 246),
            text: Color32::from_rgb(31, 41, 55),
            muted: Color32::from_rgb(107, 114, 128),
            heading: Color32::from_rgb(17, 24, 39),
            link: Color32::from_rgb(37, 99, 235),
            code_bg: Color32::from_rgb(246, 248, 250),
            code_inline_bg: Color32::from_rgb(237, 240, 244),
            code_border: Color32::from_rgb(218, 222, 227),
            quote_bg: Color32::from_rgb(245, 247, 250),
            quote_border: Color32::from_rgb(147, 197, 253),
            hr: Color32::from_rgb(220, 224, 229),
            table_header_bg: Color32::from_rgb(241, 245, 249),
            table_alt_bg: Color32::from_rgb(248, 250, 252),
            table_border: Color32::from_rgb(212, 218, 224),
            selection_bg: Color32::from_rgba_unmultiplied(59, 130, 246, 75),
            search_bg: Color32::from_rgba_unmultiplied(250, 204, 21, 120),
            search_active_bg: Color32::from_rgba_unmultiplied(249, 115, 22, 185),
            accent: Color32::from_rgb(37, 99, 235),
            accent_bg: Color32::from_rgb(37, 99, 235),
            accent_bg_hover: Color32::from_rgb(29, 78, 216),
            hover_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 16),
            hover_strong: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
            active_pill: Color32::from_rgba_unmultiplied(37, 99, 235, 24),
            card_bg: Color32::from_rgb(246, 247, 249),
            syntect_theme: "InspiredGitHub",
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: Color32::from_rgb(22, 24, 29),
            panel_bg: Color32::from_rgb(29, 32, 38),
            text: Color32::from_rgb(226, 232, 240),
            muted: Color32::from_rgb(148, 163, 184),
            heading: Color32::from_rgb(248, 250, 252),
            link: Color32::from_rgb(96, 165, 250),
            code_bg: Color32::from_rgb(17, 19, 23),
            code_inline_bg: Color32::from_rgb(38, 42, 51),
            code_border: Color32::from_rgb(51, 56, 68),
            quote_bg: Color32::from_rgb(28, 32, 40),
            quote_border: Color32::from_rgb(59, 130, 246),
            hr: Color32::from_rgb(55, 60, 72),
            table_header_bg: Color32::from_rgb(32, 36, 44),
            table_alt_bg: Color32::from_rgb(26, 29, 36),
            table_border: Color32::from_rgb(52, 57, 68),
            selection_bg: Color32::from_rgba_unmultiplied(96, 165, 250, 85),
            search_bg: Color32::from_rgba_unmultiplied(234, 179, 8, 95),
            search_active_bg: Color32::from_rgba_unmultiplied(249, 115, 22, 180),
            accent: Color32::from_rgb(96, 165, 250),
            accent_bg: Color32::from_rgb(37, 99, 235),
            accent_bg_hover: Color32::from_rgb(59, 130, 246),
            hover_bg: Color32::from_rgba_unmultiplied(248, 250, 252, 18),
            hover_strong: Color32::from_rgba_unmultiplied(248, 250, 252, 30),
            active_pill: Color32::from_rgba_unmultiplied(96, 165, 250, 32),
            card_bg: Color32::from_rgb(29, 33, 40),
            syntect_theme: "base16-ocean.dark",
        }
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = self.panel_bg;
        visuals.window_fill = self.panel_bg;
        visuals.window_corner_radius = egui::CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0_f32, self.hr);
        visuals.menu_corner_radius = egui::CornerRadius::same(8);
        visuals.popup_shadow = egui::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(if self.is_dark { 90 } else { 32 }),
        };
        visuals.extreme_bg_color = self.bg;
        visuals.override_text_color = Some(self.text);
        visuals.hyperlink_color = self.link;
        visuals.selection.bg_fill = self.selection_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.hr);
        visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.hovered.weak_bg_fill = self.hover_bg;
        visuals.widgets.hovered.bg_stroke = Stroke::NONE;
        visuals.widgets.active.weak_bg_fill = self.hover_strong;
        visuals.widgets.active.bg_stroke = Stroke::NONE;
        ctx.set_visuals(visuals);
    }
}

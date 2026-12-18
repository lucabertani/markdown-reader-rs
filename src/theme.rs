use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::path::PathBuf;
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

    let system_fallbacks = load_system_fallback_fonts(&mut fonts);
    let prop_fallbacks = with_system_fallbacks(&default_prop, &system_fallbacks);
    let mono_fallbacks = with_system_fallbacks(&default_mono, &system_fallbacks);

    // Primary Proportional & Monospace
    let mut prop = vec![FONT_REGULAR.to_owned()];
    prop.extend(prop_fallbacks.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop);

    let mut mono = vec![FONT_MONO.to_owned()];
    mono.extend(mono_fallbacks.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, mono);

    // Explicit weight/style families (with fallback to primary, egui defaults, and system Unicode fonts)
    for (name, primary, is_mono) in [
        (FONT_BOLD, FONT_BOLD, false),
        (FONT_ITALIC, FONT_ITALIC, false),
        (FONT_BOLD_ITALIC, FONT_BOLD_ITALIC, false),
        (FONT_MONO_BOLD, FONT_MONO_BOLD, true),
    ] {
        let mut list = vec![primary.to_owned()];
        if is_mono {
            list.push(FONT_MONO.to_owned());
            list.extend(mono_fallbacks.iter().cloned());
        } else {
            list.push(FONT_REGULAR.to_owned());
            list.extend(prop_fallbacks.iter().cloned());
        }
        fonts.families.insert(FontFamily::Name(name.into()), list);
    }

    ctx.set_fonts(fonts);
}

/// Inserts system fallback fonts before egui's `emoji-icon-font` so technical
/// symbols (e.g. `⌘⌥⌃⇧`) render with a consistent crisp outline while keeping
/// `NotoEmoji-Regular` for emoji.
fn with_system_fallbacks(defaults: &[String], system: &[String]) -> Vec<String> {
    if system.is_empty() {
        return defaults.to_vec();
    }
    let mut out = Vec::with_capacity(defaults.len() + system.len());
    let mut inserted = false;
    for name in defaults {
        if !inserted && name == "emoji-icon-font" {
            out.extend(system.iter().cloned());
            inserted = true;
        }
        out.push(name.clone());
    }
    if !inserted {
        out.extend(system.iter().cloned());
    }
    out
}

/// Loads platform-native symbol and Unicode fallback fonts from disk at runtime
/// so glyphs missing from the bundled Latin subsets (such as `⌥`, `⌃`, `⇧`, `⌘`,
/// box-drawing, math symbols, and arrows) render properly without bloating the
/// binary. Each file is validated with `ab_glyph` before insertion because
/// `epaint` panics on unparseable font data.
fn load_system_fallback_fonts(fonts: &mut FontDefinitions) -> Vec<String> {
    let mut loaded = Vec::new();
    let mut loaded_paths: Vec<(PathBuf, u32)> = Vec::new();
    for (group, candidates) in system_fallback_candidates() {
        for (path, index) in candidates {
            if loaded_paths.iter().any(|(p, i)| *p == path && *i == index) {
                break;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if ab_glyph::FontRef::try_from_slice_and_index(&bytes, index).is_err() {
                continue;
            }
            let key = format!("sys_fallback_{group}");
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            fonts.font_data.insert(key.clone(), Arc::new(data));
            loaded.push(key);
            loaded_paths.push((path, index));
            break;
        }
    }
    loaded
}

#[cfg(target_os = "windows")]
fn system_fallback_candidates() -> Vec<(&'static str, Vec<(PathBuf, u32)>)> {
    let fonts_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    vec![
        (
            "symbols",
            vec![
                (fonts_dir.join("seguisym.ttf"), 0),
                (fonts_dir.join("cambria.ttc"), 0),
                (fonts_dir.join("arial.ttf"), 0),
            ],
        ),
        (
            "text",
            vec![
                (fonts_dir.join("segoeui.ttf"), 0),
                (fonts_dir.join("arial.ttf"), 0),
            ],
        ),
    ]
}

#[cfg(target_os = "macos")]
fn system_fallback_candidates() -> Vec<(&'static str, Vec<(PathBuf, u32)>)> {
    vec![
        (
            "symbols",
            vec![
                (PathBuf::from("/System/Library/Fonts/Apple Symbols.ttf"), 0),
                (
                    PathBuf::from("/System/Library/Fonts/Supplemental/Apple Symbols.ttf"),
                    0,
                ),
                (PathBuf::from("/System/Library/Fonts/Symbol.ttf"), 0),
            ],
        ),
        (
            "text",
            vec![
                (PathBuf::from("/System/Library/Fonts/LucidaGrande.ttc"), 0),
                (
                    PathBuf::from("/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
                    0,
                ),
                (PathBuf::from("/System/Library/Fonts/SFNS.ttf"), 0),
            ],
        ),
    ]
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_fallback_candidates() -> Vec<(&'static str, Vec<(PathBuf, u32)>)> {
    vec![
        (
            "symbols2",
            vec![
                (
                    PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/google-noto/NotoSansSymbols2-Regular.ttf"),
                    0,
                ),
            ],
        ),
        (
            "symbols",
            vec![
                (
                    PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/noto/NotoSansSymbols-Regular.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/google-noto/NotoSansSymbols-Regular.ttf"),
                    0,
                ),
            ],
        ),
        (
            "math",
            vec![
                (
                    PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/noto/NotoSansMath-Regular.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/google-noto/NotoSansMath-Regular.ttf"),
                    0,
                ),
            ],
        ),
        (
            "text",
            vec![
                (
                    PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                    0,
                ),
                (PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"), 0),
                (
                    PathBuf::from("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf"),
                    0,
                ),
                (
                    PathBuf::from("/usr/share/fonts/truetype/freefont/FreeSans.ttf"),
                    0,
                ),
            ],
        ),
    ]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_system_fallbacks_inserts_before_emoji_icon_font() {
        let defaults = vec![
            "Ubuntu-Light".to_owned(),
            "NotoEmoji-Regular".to_owned(),
            "emoji-icon-font".to_owned(),
        ];
        let sys = vec!["sys_a".to_owned(), "sys_b".to_owned()];
        assert_eq!(
            with_system_fallbacks(&defaults, &sys),
            vec![
                "Ubuntu-Light",
                "NotoEmoji-Regular",
                "sys_a",
                "sys_b",
                "emoji-icon-font",
            ]
        );
        assert_eq!(with_system_fallbacks(&defaults, &[]), defaults);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_system_fallback_covers_unicode_symbols() {
        let ctx = egui::Context::default();
        setup_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});

        let families = [
            FontFamily::Proportional,
            FontFamily::Monospace,
            FontFamily::Name(FONT_BOLD.into()),
            FontFamily::Name(FONT_ITALIC.into()),
            FontFamily::Name(FONT_BOLD_ITALIC.into()),
            FontFamily::Name(FONT_MONO_BOLD.into()),
        ];
        let required = [
            '⌘', '⌥', '⌃', '⇧', '⎋', '⏎', '⌫', '⌦', '─', '│', '►', '✓', '✗', '√', '∑', '∞', 'α',
            'β', 'ʸ', 'ˣ', 'ᵢ', 'ⱼ',
        ];
        ctx.fonts(|fonts| {
            for family in &families {
                let fid = FontId::new(14.0, family.clone());
                for ch in required {
                    assert!(
                        fonts.has_glyph(&fid, ch),
                        "missing glyph for {ch:?} (U+{:04X}) in family {family:?}",
                        ch as u32
                    );
                }
            }
        });
    }
}

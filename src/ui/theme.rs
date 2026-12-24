//! Paleta monocroma adaptable (oscuro/claro), tipografía del sistema y visuales de `egui`.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke};
use std::fs;

/// Paleta semántica monocroma con soporte para interpolación suave entre temas.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub inv_bg: Color32,
    pub inv_ink: Color32,
    pub ok: Color32,
    pub err: Color32,
}

impl Palette {
    /// Paleta minimalista oscura de alto contraste.
    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(12, 12, 14),
            panel: Color32::from_rgb(20, 20, 23),
            panel_alt: Color32::from_rgb(28, 28, 32),
            ink: Color32::from_rgb(246, 246, 244),
            muted: Color32::from_rgb(152, 152, 158),
            border: Color32::from_rgb(44, 44, 50),
            border_strong: Color32::from_rgb(76, 76, 84),
            inv_bg: Color32::from_rgb(246, 246, 244),
            inv_ink: Color32::from_rgb(12, 12, 14),
            ok: Color32::from_rgb(74, 222, 128),
            err: Color32::from_rgb(248, 113, 113),
        }
    }

    /// Paleta minimalista clara de tonos neutros cálidos.
    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(245, 245, 243),
            panel: Color32::from_rgb(255, 255, 255),
            panel_alt: Color32::from_rgb(240, 240, 236),
            ink: Color32::from_rgb(18, 18, 20),
            muted: Color32::from_rgb(98, 98, 102),
            border: Color32::from_rgb(224, 224, 218),
            border_strong: Color32::from_rgb(160, 160, 156),
            inv_bg: Color32::from_rgb(18, 18, 20),
            inv_ink: Color32::from_rgb(250, 250, 248),
            ok: Color32::from_rgb(21, 128, 61),
            err: Color32::from_rgb(185, 28, 28),
        }
    }

    /// Interpola linealmente entre dos paletas para transiciones animadas de tema.
    pub fn lerp(a: Self, b: Self, t: f32) -> Self {
        Self {
            bg: lerp_color(a.bg, b.bg, t),
            panel: lerp_color(a.panel, b.panel, t),
            panel_alt: lerp_color(a.panel_alt, b.panel_alt, t),
            ink: lerp_color(a.ink, b.ink, t),
            muted: lerp_color(a.muted, b.muted, t),
            border: lerp_color(a.border, b.border, t),
            border_strong: lerp_color(a.border_strong, b.border_strong, t),
            inv_bg: lerp_color(a.inv_bg, b.inv_bg, t),
            inv_ink: lerp_color(a.inv_ink, b.inv_ink, t),
            ok: lerp_color(a.ok, b.ok, t),
            err: lerp_color(a.err, b.err, t),
        }
    }
}

/// Curva de desaceleración cúbica para animaciones suaves de paneles y modales.
pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// Interpolación RGB acotada entre dos colores.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| {
        ((x as f32) + ((y as f32) - (x as f32)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Aplica los estilos visuales y tamaños tipográficos al contexto de `egui`.
pub fn apply_visuals(ctx: &egui::Context, p: Palette, dark_mode: bool) {
    let mut visuals = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = p.panel_alt;
    visuals.faint_bg_color = p.panel_alt;
    visuals.override_text_color = None;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.window_rounding = Rounding::same(16.0);
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);
    visuals.widgets.inactive.bg_fill = p.panel_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);
    visuals.widgets.hovered.bg_fill = p.panel;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);
    visuals.widgets.active.bg_fill = p.inv_bg;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.inv_ink);
    visuals.widgets.active.rounding = Rounding::same(8.0);
    visuals.widgets.open.bg_fill = p.panel_alt;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.open.rounding = Rounding::same(8.0);
    visuals.selection.bg_fill = if dark_mode {
        Color32::from_rgb(76, 76, 72)
    } else {
        Color32::from_rgb(206, 204, 196)
    };
    visuals.selection.stroke = Stroke::new(1.0_f32, p.ink);
    ctx.set_visuals(visuals);
    ctx.style_mut(|s| {
        s.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(13.0, FontFamily::Proportional),
        );
        s.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(12.5, FontFamily::Proportional),
        );
        s.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::new(12.5, FontFamily::Monospace),
        );
        s.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(11.0, FontFamily::Proportional),
        );
    });
}

/// Configura la fuente minimalista principal del sistema y carga respaldo CJK bajo demanda
/// para ahorrar ~20 MB de RAM cuando no se usan idiomas chinos o japonés.
pub fn configure_fonts(ctx: &egui::Context, load_cjk: bool) {
    let mut fonts = FontDefinitions::default();

    let ui_font_candidates = [
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    for path in ui_font_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("ui_sans".into(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "ui_sans".into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "ui_sans".into());
            break;
        }
    }

    if load_cjk {
        let cjk_candidates = [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\YuGothR.ttc",
            r"C:\Windows\Fonts\msjh.ttc",
            r"C:\Windows\Fonts\meiryo.ttc",
            r"C:\Windows\Fonts\simsun.ttc",
            r"C:\Windows\Fonts\malgun.ttf",
        ];
        for path in cjk_candidates {
            if let Ok(bytes) = fs::read(path) {
                fonts
                    .font_data
                    .insert("cjk_fallback".into(), FontData::from_owned(bytes));
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .push("cjk_fallback".into());
                fonts
                    .families
                    .entry(FontFamily::Monospace)
                    .or_default()
                    .push("cjk_fallback".into());
                break;
            }
        }
    }

    ctx.set_fonts(fonts);
}

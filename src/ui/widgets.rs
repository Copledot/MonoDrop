//! Widgets personalizados de MonoDrop (dropdowns animados, barra de progreso,
//! botones uniformes, etiquetas y logo vectorial).

use super::theme::{ease_out_cubic, lerp_color, Palette};
use eframe::egui::{
    self, Color32, FontFamily, Id, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2,
};

/// Dibuja un chevron que rota suavemente al abrir o cerrar un control desplegable.
pub fn draw_rotating_chevron(painter: &egui::Painter, center: Pos2, open_t: f32, color: Color32) {
    let angle = open_t * std::f32::consts::PI;
    let rot = |v: Vec2| -> Pos2 {
        let c = angle.cos();
        let s = angle.sin();
        center + Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
    };
    let stroke = Stroke::new(1.5_f32, color);
    painter.line_segment(
        [rot(Vec2::new(-4.0, -2.0)), rot(Vec2::new(0.0, 2.2))],
        stroke,
    );
    painter.line_segment(
        [rot(Vec2::new(0.0, 2.2)), rot(Vec2::new(4.0, -2.0))],
        stroke,
    );
}

/// Menú desplegable minimalista con animación de apertura, sombra y cierre al hacer clic fuera.
pub fn editorial_dropdown(
    ui: &mut Ui,
    p: Palette,
    id_str: &str,
    width: f32,
    selected: &mut String,
    options: &[(String, String)],
    open_dropdown: &mut Option<String>,
) {
    let is_open = open_dropdown.as_deref() == Some(id_str);
    let anim_t = ui.ctx().animate_value_with_time(
        Id::new(format!("{id_str}_anim")),
        if is_open { 1.0_f32 } else { 0.0_f32 },
        0.16,
    );

    let current_label = options
        .iter()
        .find(|(v, _)| v == selected)
        .map(|(_, l)| l.as_str())
        .unwrap_or(selected.as_str());

    let (btn_rect, btn_resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hover_t = ui.ctx().animate_value_with_time(
        Id::new(format!("{id_str}_hov")),
        if btn_resp.hovered() || is_open {
            1.0_f32
        } else {
            0.0_f32
        },
        0.14,
    );

    let border_col = lerp_color(p.border, p.ink, hover_t);
    ui.painter().rect_filled(btn_rect, 8.0, p.panel_alt);
    ui.painter()
        .rect_stroke(btn_rect, 8.0, Stroke::new(1.0_f32, border_col));

    let text_clip = Rect::from_min_max(
        Pos2::new(btn_rect.left() + 8.0, btn_rect.top()),
        Pos2::new(btn_rect.right() - 24.0, btn_rect.bottom()),
    );
    let font = egui::FontId::new(12.5, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(current_label.to_string(), font.clone(), p.ink);
    ui.painter().with_clip_rect(text_clip).galley(
        Pos2::new(
            btn_rect.left() + 8.0,
            btn_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        p.ink,
    );

    draw_rotating_chevron(
        ui.painter(),
        Pos2::new(btn_rect.right() - 12.0, btn_rect.center().y),
        anim_t,
        lerp_color(p.muted, p.ink, hover_t),
    );

    if btn_resp.clicked() {
        if is_open {
            *open_dropdown = None;
        } else {
            *open_dropdown = Some(id_str.to_string());
        }
    }

    if anim_t > 0.01 {
        let row_h = 28.0;
        let max_h = ((options.len() as f32) * row_h + 6.0).min(190.0);
        let cur_h = (max_h * ease_out_cubic(anim_t)).max(4.0);
        let screen = ui.ctx().screen_rect();
        let mut popup_pos = Pos2::new(btn_rect.left(), btn_rect.bottom() + 2.0);
        if popup_pos.y + max_h > screen.bottom() - 8.0 {
            popup_pos.y = (btn_rect.top() - cur_h - 2.0).max(8.0);
        }

        let area_resp = egui::Area::new(Id::new(format!("{id_str}_popup")))
            .order(egui::Order::Tooltip)
            .fixed_pos(popup_pos)
            .show(ui.ctx(), |ui| {
                ui.set_opacity(anim_t);
                egui::Frame::none()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0_f32, p.border_strong))
                    .rounding(Rounding::same(10.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 20.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(75),
                    })
                    .inner_margin(Margin::same(4.0))
                    .show(ui, |ui| {
                        ui.set_width(width - 8.0);
                        ui.set_max_height(cur_h);
                        egui::ScrollArea::vertical()
                            .id_salt(format!("{id_str}_scroll"))
                            .max_height(cur_h)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                for (val, label) in options {
                                    let is_sel = val == selected;
                                    let (r, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), row_h - 2.0),
                                        Sense::click(),
                                    );
                                    let bg = if is_sel {
                                        p.inv_bg
                                    } else if resp.hovered() {
                                        p.panel_alt
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let fg = if is_sel { p.inv_ink } else { p.ink };
                                    ui.painter().rect_filled(r, 6.0, bg);
                                    let g = ui.painter().layout_no_wrap(
                                        label.clone(),
                                        font.clone(),
                                        fg,
                                    );
                                    ui.painter()
                                        .with_clip_rect(r.shrink2(Vec2::new(6.0, 0.0)))
                                        .galley(
                                            Pos2::new(
                                                r.left() + 6.0,
                                                r.center().y - g.size().y * 0.5,
                                            ),
                                            g,
                                            fg,
                                        );
                                    if resp.clicked() {
                                        *selected = val.clone();
                                        *open_dropdown = None;
                                    }
                                }
                            });
                    });
            });

        if is_open && ui.ctx().input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                if !btn_rect.contains(pos) && !area_resp.response.rect.contains(pos) {
                    *open_dropdown = None;
                }
            }
        }
    }
}

/// Dibuja el logotipo vectorial monocromo de MonoDrop con micro-rebote en hover.
pub fn draw_monodrop_logo(ui: &mut Ui, size: f32) {
    let (base_rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let hov = ui.ctx().animate_value_with_time(
        Id::new(format!("logo_hov_{:?}", base_rect.min)),
        if resp.hovered() { 1.0_f32 } else { 0.0_f32 },
        0.18,
    );
    let rect = base_rect.translate(Vec2::new(0.0, -1.5 * hov));
    let painter = ui.painter();
    let r = size * 0.25;
    painter.rect_filled(rect, Rounding::same(r), Color32::from_rgb(18, 18, 18));
    painter.rect_stroke(
        rect.shrink(0.8),
        Rounding::same(r),
        Stroke::new(1.4_f32, Color32::from_rgb(245, 245, 242)),
    );

    let fg = Color32::from_rgb(245, 245, 242);
    let cx = rect.center().x;
    let y0 = rect.top();
    let x0 = rect.left();
    let arrow_dy = hov * 1.6;

    let stroke = Stroke::new((size * 0.085).max(1.8), fg);
    painter.line_segment(
        [
            Pos2::new(cx, y0 + size * 0.26 + arrow_dy),
            Pos2::new(cx, y0 + size * 0.58 + arrow_dy),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(x0 + size * 0.34, y0 + size * 0.46 + arrow_dy),
            Pos2::new(cx, y0 + size * 0.60 + arrow_dy),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(x0 + size * 0.66, y0 + size * 0.46 + arrow_dy),
            Pos2::new(cx, y0 + size * 0.60 + arrow_dy),
        ],
        stroke,
    );
    let tray = Stroke::new((size * 0.078).max(1.6), fg);
    let lx = x0 + size * 0.27;
    let rx = x0 + size * 0.73;
    let ty = y0 + size * 0.65;
    let by = y0 + size * 0.75;
    painter.line_segment([Pos2::new(lx, ty), Pos2::new(lx, by)], tray);
    painter.line_segment([Pos2::new(lx, by), Pos2::new(rx, by)], tray);
    painter.line_segment([Pos2::new(rx, by), Pos2::new(rx, ty)], tray);
}

/// Dibuja el indicador de estado de motores (`MOTORES LISTOS`).
pub fn draw_status_pill(
    ui: &mut Ui,
    p: Palette,
    text: &str,
    dot_col: Color32,
    border_col: Color32,
    text_col: Color32,
) {
    let font = egui::FontId::new(11.0, FontFamily::Monospace);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, text_col);
    let total_w = galley.size().x + 30.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 30.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, p.panel);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, border_col));

    painter.circle_filled(Pos2::new(rect.left() + 13.0, rect.center().y), 3.5, dot_col);
    painter.galley(
        Pos2::new(rect.left() + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
}

/// Selector segmentado animado (`VIDEO` / `SOLO AUDIO`) con bordes independientes.
pub fn draw_sliding_segmented(
    ui: &mut Ui,
    p: Palette,
    w: f32,
    is_audio: &mut bool,
    left_label: &str,
    right_label: &str,
) {
    let gap = 8.0;
    let btn_w = (w - gap) * 0.5;
    let h = 36.0;

    let anim_audio = ui.ctx().animate_value_with_time(
        Id::new("mode_toggle_anim"),
        if *is_audio { 1.0_f32 } else { 0.0_f32 },
        0.18,
    );

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        let left_active = 1.0 - anim_audio;
        let (l_rect, l_resp) = ui.allocate_exact_size(Vec2::new(btn_w, h), Sense::click());
        let l_bg = lerp_color(p.panel_alt, p.inv_bg, left_active);
        let l_fg = lerp_color(p.muted, p.inv_ink, left_active);
        let l_border = if l_resp.hovered() || !*is_audio {
            p.ink
        } else {
            p.border_strong
        };
        ui.painter().rect_filled(l_rect, 10.0, l_bg);
        ui.painter()
            .rect_stroke(l_rect, 10.0, Stroke::new(1.0_f32, l_border));
        ui.painter().text(
            l_rect.center(),
            egui::Align2::CENTER_CENTER,
            left_label,
            egui::FontId::new(12.0, FontFamily::Monospace),
            l_fg,
        );
        if l_resp.clicked() {
            *is_audio = false;
        }

        let right_active = anim_audio;
        let (r_rect, r_resp) = ui.allocate_exact_size(Vec2::new(btn_w, h), Sense::click());
        let r_bg = lerp_color(p.panel_alt, p.inv_bg, right_active);
        let r_fg = lerp_color(p.muted, p.inv_ink, right_active);
        let r_border = if r_resp.hovered() || *is_audio {
            p.ink
        } else {
            p.border_strong
        };
        ui.painter().rect_filled(r_rect, 10.0, r_bg);
        ui.painter()
            .rect_stroke(r_rect, 10.0, Stroke::new(1.0_f32, r_border));
        ui.painter().text(
            r_rect.center(),
            egui::Align2::CENTER_CENTER,
            right_label,
            egui::FontId::new(12.0, FontFamily::Monospace),
            r_fg,
        );
        if r_resp.clicked() {
            *is_audio = true;
        }
    });
}

/// Barra de progreso minimalista con rayado diagonal animado cuando hay actividad.
pub fn draw_editorial_progress(
    ui: &mut Ui,
    p: Palette,
    progress: f32,
    active: bool,
    done: bool,
    is_err: bool,
) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 7.0), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, 4.0, p.panel_alt);
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0_f32, p.border));

    let fill_w = (rect.width() * progress.clamp(0.0, 1.0)).max(if active { 4.0 } else { 0.0 });
    if fill_w <= 0.0 {
        return;
    }
    let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
    let color = if done {
        p.ok
    } else if is_err {
        p.err
    } else {
        p.ink
    };

    if active {
        let clipped = painter.with_clip_rect(fill_rect);
        let time = ui.ctx().input(|i| i.time) as f32;
        let offset = (time * 32.0) % 14.0;
        let mut x = fill_rect.left() - 14.0 + offset;
        while x < fill_rect.right() + 14.0 {
            clipped.line_segment(
                [
                    Pos2::new(x, fill_rect.bottom()),
                    Pos2::new(x + 7.0, fill_rect.top()),
                ],
                Stroke::new(4.0_f32, color),
            );
            x += 14.0;
        }
    } else {
        painter.rect_filled(fill_rect, 4.0, color);
    }
}

/// Botón cuadrado con ícono vectorial personalizado y transición de hover.
pub fn icon_square_btn<F>(ui: &mut Ui, p: Palette, tooltip: &str, draw: F) -> bool
where
    F: FnOnce(&egui::Painter, Rect, Color32),
{
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hov = ui.ctx().animate_value_with_time(
        Id::new(format!("icon_hov_{tooltip}")),
        if resp.hovered() { 1.0_f32 } else { 0.0_f32 },
        0.14,
    );
    let bg = lerp_color(p.panel, p.inv_bg, hov);
    let fg = lerp_color(p.ink, p.inv_ink, hov);
    let border = lerp_color(p.border, p.inv_bg, hov);
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, bg);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, border));
    draw(painter, rect, fg);
    resp.on_hover_text(tooltip).clicked()
}

/// Botón primario invertido de alto contraste.
pub fn primary_btn(text: &str, p: Palette, size: f32) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.to_string())
            .family(FontFamily::Monospace)
            .size(size)
            .strong()
            .color(p.inv_ink),
    )
    .fill(p.inv_bg)
    .stroke(Stroke::new(1.0_f32, p.inv_bg))
    .rounding(Rounding::same(6.0))
}

/// Botón secundario sutil con borde fino uniforme.
pub fn secondary_btn(text: &str, p: Palette, size: f32) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.to_string())
            .family(FontFamily::Monospace)
            .size(size)
            .strong()
            .color(p.ink),
    )
    .fill(p.panel_alt)
    .stroke(Stroke::new(1.0_f32, p.border))
    .rounding(Rounding::same(6.0))
}

/// Etiqueta de sección en mayúsculas suaves.
pub fn mono_label(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .family(FontFamily::Monospace)
            .size(10.5)
            .strong()
            .color(p.muted),
    );
    ui.add_space(2.0);
}

/// Etiqueta sólida de alto contraste para formato/calidad.
pub fn solid_tag(ui: &mut Ui, p: Palette, text: &str) {
    egui::Frame::none()
        .fill(p.inv_bg)
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .family(FontFamily::Monospace)
                    .size(10.0)
                    .strong()
                    .color(p.inv_ink),
            );
        });
}

/// Etiqueta delineada secundaria (plataforma/duración).
pub fn outline_tag(ui: &mut Ui, p: Palette, text: &str) {
    egui::Frame::none()
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .family(FontFamily::Monospace)
                    .size(10.0)
                    .strong()
                    .color(p.ink),
            );
        });
}

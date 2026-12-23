#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod i18n;

use eframe::egui::{
    self, Align, Color32, ColorImage, FontData, FontDefinitions, FontFamily, Id, Layout, Margin,
    Pos2, Rect, RichText, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2,
};
use engine::{
    cancel_job, check_github_update, clear_finished_jobs, enqueue_download, inspect_url_task,
    open_in_explorer, open_url, pause_all_active_jobs, pause_job, resume_job, run_setup_tools,
    DownloadParams, JobStatus, MediaInfo, SharedCore, APP_VERSION, GITHUB_REPO,
};
use i18n::{tr, Lang};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn default_rate_limit() -> String {
    "unlimited".into()
}
fn default_fragments() -> u8 {
    4
}
fn default_retries() -> String {
    "5".into()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UserSettings {
    dark_mode: bool,
    lang: Lang,
    output_dir: String,
    #[serde(default = "default_rate_limit")]
    rate_limit: String,
    #[serde(default = "default_fragments")]
    concurrent_fragments: u8,
    #[serde(default = "default_retries")]
    retries: String,
    #[serde(default)]
    proxy: String,
    #[serde(default = "default_true")]
    embed_metadata: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            dark_mode: true,
            lang: Lang::Es,
            output_dir: String::new(),
            rate_limit: default_rate_limit(),
            concurrent_fragments: default_fragments(),
            retries: default_retries(),
            proxy: String::new(),
            embed_metadata: true,
        }
    }
}

fn settings_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MonoDrop")
        .join("settings.json")
}

fn load_settings() -> UserSettings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(s: &UserSettings) {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = fs::write(path, json);
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    panel: Color32,
    panel_alt: Color32,
    ink: Color32,
    muted: Color32,
    border: Color32,
    border_strong: Color32,
    inv_bg: Color32,
    inv_ink: Color32,
    ok: Color32,
    err: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(10, 10, 10),
            panel: Color32::from_rgb(16, 16, 16),
            panel_alt: Color32::from_rgb(22, 22, 22),
            ink: Color32::from_rgb(245, 245, 242),
            muted: Color32::from_rgb(154, 154, 148),
            border: Color32::from_rgb(42, 42, 40),
            border_strong: Color32::from_rgb(74, 74, 70),
            inv_bg: Color32::from_rgb(245, 245, 242),
            inv_ink: Color32::from_rgb(10, 10, 10),
            ok: Color32::from_rgb(74, 222, 128),
            err: Color32::from_rgb(248, 113, 113),
        }
    }

    fn light() -> Self {
        Self {
            bg: Color32::from_rgb(247, 246, 242),
            panel: Color32::from_rgb(255, 255, 255),
            panel_alt: Color32::from_rgb(239, 238, 233),
            ink: Color32::from_rgb(17, 17, 17),
            muted: Color32::from_rgb(90, 89, 85),
            border: Color32::from_rgb(216, 214, 206),
            border_strong: Color32::from_rgb(17, 17, 17),
            inv_bg: Color32::from_rgb(17, 17, 17),
            inv_ink: Color32::from_rgb(247, 246, 242),
            ok: Color32::from_rgb(21, 128, 61),
            err: Color32::from_rgb(185, 28, 28),
        }
    }

    fn lerp(a: Self, b: Self, t: f32) -> Self {
        let lc = |c1: Color32, c2: Color32| -> Color32 {
            let mix = |x: u8, y: u8| -> u8 {
                ((x as f32) + ((y as f32) - (x as f32)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            Color32::from_rgb(
                mix(c1.r(), c2.r()),
                mix(c1.g(), c2.g()),
                mix(c1.b(), c2.b()),
            )
        };
        Self {
            bg: lc(a.bg, b.bg),
            panel: lc(a.panel, b.panel),
            panel_alt: lc(a.panel_alt, b.panel_alt),
            ink: lc(a.ink, b.ink),
            muted: lc(a.muted, b.muted),
            border: lc(a.border, b.border),
            border_strong: lc(a.border_strong, b.border_strong),
            inv_bg: lc(a.inv_bg, b.inv_bg),
            inv_ink: lc(a.inv_ink, b.inv_ink),
            ok: lc(a.ok, b.ok),
            err: lc(a.err, b.err),
        }
    }
}

struct MonoDropApp {
    rt: tokio::runtime::Runtime,
    core: Arc<SharedCore>,
    settings: UserSettings,

    url_input: String,
    is_audio: bool,
    video_quality: String,
    video_format: String,
    audio_format: String,
    audio_quality: String,
    cookies_browser: String,
    allow_playlist: bool,
    embed_subs: bool,
    show_advanced: bool,
    show_settings: bool,
    show_exit_confirm: bool,
    allow_close: bool,

    inspected: Option<MediaInfo>,
    thumb_tex: Option<TextureHandle>,
    inline_error: Option<String>,

    toast: Option<(String, Instant)>,
    download_confirm_until: Option<Instant>,
    open_dropdown: Option<String>,
    preview_appear_at: Option<Instant>,
    cjk_fonts_loaded: bool,
}

impl MonoDropApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("No se pudo iniciar Tokio");
        let core = SharedCore::new();

        let mut settings = load_settings();
        if settings.output_dir.trim().is_empty() {
            settings.output_dir = core.default_download_dir.to_string_lossy().to_string();
        }

        let needs_cjk = lang_needs_cjk(settings.lang);
        configure_fonts(&cc.egui_ctx, needs_cjk);

        // Comprobación silenciosa de actualizaciones al iniciar
        let core_upd = core.clone();
        rt.spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            check_github_update(core_upd).await;
        });

        Self {
            rt,
            core,
            settings,
            url_input: String::new(),
            is_audio: false,
            video_quality: "best".into(),
            video_format: "mp4".into(),
            audio_format: "mp3".into(),
            audio_quality: "0".into(),
            cookies_browser: "none".into(),
            allow_playlist: false,
            embed_subs: false,
            show_advanced: false,
            show_settings: false,
            show_exit_confirm: false,
            allow_close: false,
            inspected: None,
            thumb_tex: None,
            inline_error: None,
            toast: None,
            download_confirm_until: None,
            open_dropdown: None,
            preview_appear_at: None,
            cjk_fonts_loaded: needs_cjk,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_millis(2600)));
    }

    fn trigger_inspect(&mut self) {
        let url = self.url_input.trim().to_string();
        if url.is_empty() {
            self.inline_error = Some(tr(self.settings.lang).err_empty_url.to_string());
            return;
        }
        self.inline_error = None;
        let core = self.core.clone();
        let cookies = self.cookies_browser.clone();
        let playlist = self.allow_playlist;
        let proxy = self.settings.proxy.clone();
        self.rt.spawn(async move {
            inspect_url_task(core, url, cookies, playlist, proxy).await;
        });
    }

    fn trigger_download(&mut self) {
        let url = self.url_input.trim().to_string();
        if url.is_empty() {
            self.inline_error = Some(tr(self.settings.lang).err_empty_url.to_string());
            return;
        }
        self.inline_error = None;

        let (title, platform) = match &self.inspected {
            Some(info) if info.url == url => (info.title.clone(), info.platform.clone()),
            _ => (url.clone(), String::new()),
        };

        let params = DownloadParams {
            url,
            title,
            platform,
            is_audio: self.is_audio,
            quality: if self.is_audio {
                "best".into()
            } else {
                self.video_quality.clone()
            },
            format: if self.is_audio {
                self.audio_format.clone()
            } else {
                self.video_format.clone()
            },
            audio_quality: self.audio_quality.clone(),
            output_dir: self.settings.output_dir.clone(),
            cookies_browser: self.cookies_browser.clone(),
            allow_playlist: self.allow_playlist,
            embed_subs: self.embed_subs,
            rate_limit: self.settings.rate_limit.clone(),
            concurrent_fragments: self.settings.concurrent_fragments,
            retries: self.settings.retries.clone(),
            proxy: self.settings.proxy.clone(),
            embed_metadata: self.settings.embed_metadata,
        };

        enqueue_download(self.rt.handle(), self.core.clone(), params);
        self.download_confirm_until = Some(Instant::now() + Duration::from_millis(1100));
        self.show_toast(tr(self.settings.lang).toast_download_started);
    }

    fn apply_visuals(&self, ctx: &egui::Context, p: Palette) {
        let mut visuals = if self.settings.dark_mode {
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
        visuals.window_rounding = Rounding::same(2.0);
        visuals.widgets.noninteractive.bg_fill = p.panel;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.noninteractive.rounding = Rounding::same(2.0);
        visuals.widgets.inactive.bg_fill = p.panel_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.inactive.rounding = Rounding::same(2.0);
        visuals.widgets.hovered.bg_fill = p.panel;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.hovered.rounding = Rounding::same(2.0);
        visuals.widgets.active.bg_fill = p.inv_bg;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.inv_ink);
        visuals.widgets.active.rounding = Rounding::same(2.0);
        visuals.widgets.open.bg_fill = p.panel_alt;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.selection.bg_fill = if self.settings.dark_mode {
            Color32::from_rgb(76, 76, 72)
        } else {
            Color32::from_rgb(206, 204, 196)
        };
        visuals.selection.stroke = Stroke::new(1.0_f32, p.ink);
        ctx.set_visuals(visuals);
    }
}

impl eframe::App for MonoDropApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Recoger resultado de análisis si llegó
        if let Some(res) = self.core.inspect_result.lock().unwrap().take() {
            match res {
                Ok(info) => {
                    if let Some((w, h, rgba)) = &info.thumb_rgba {
                        let img = ColorImage::from_rgba_unmultiplied([*w, *h], rgba);
                        self.thumb_tex =
                            Some(ctx.load_texture("preview_thumb", img, TextureOptions::LINEAR));
                    } else {
                        self.thumb_tex = None;
                    }
                    self.video_quality = "best".into();
                    self.inspected = Some(info);
                    self.preview_appear_at = Some(Instant::now());
                    self.inline_error = None;
                }
                Err(e) => {
                    self.inline_error = Some(e);
                    self.inspected = None;
                    self.thumb_tex = None;
                }
            }
        }

        // Solo repintar activamente cuando hay trabajo en curso o temporizadores activos (0% CPU en reposo)
        let inspecting = *self.core.inspecting.lock().unwrap();
        let setup_state = self.core.setup.lock().unwrap().clone();
        let update_state = self.core.update.lock().unwrap().clone();
        let jobs = self.core.jobs.lock().unwrap().clone();
        let has_active_jobs = jobs.iter().any(|j| {
            matches!(
                j.status,
                JobStatus::Queued | JobStatus::Downloading | JobStatus::Processing
            )
        });
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));

        // Interceptar cierre de ventana si hay descargas activas
        if ctx.input(|i| i.viewport().close_requested()) && has_active_jobs && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_exit_confirm = true;
        }

        if has_active_jobs || setup_state.running {
            let interval = if minimized {
                Duration::from_millis(500)
            } else {
                Duration::from_millis(33)
            };
            ctx.request_repaint_after(interval);
        } else if inspecting || update_state.checking {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if self.toast.is_some() || self.download_confirm_until.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        if let Some((_, until)) = &self.toast {
            if Instant::now() >= *until {
                self.toast = None;
            }
        }
        if let Some(until) = self.download_confirm_until {
            if Instant::now() >= until {
                self.download_confirm_until = None;
            }
        }

        // Animación suave de transición entre tema oscuro y claro
        let theme_target = if self.settings.dark_mode {
            0.0_f32
        } else {
            1.0_f32
        };
        let theme_t = ctx.animate_value_with_time(Id::new("theme_fade"), theme_target, 0.28);
        let p = Palette::lerp(Palette::dark(), Palette::light(), theme_t);
        self.apply_visuals(ctx, p);
        let t = tr(self.settings.lang);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                // ===== TOP BAR =====
                ui.horizontal(|ui| {
                    // Logo amigable blanco y negro
                    draw_monodrop_logo(ui, 34.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("MONODROP").size(16.0).strong().color(p.ink));
                        ui.label(
                            RichText::new(t.sub)
                                .family(FontFamily::Monospace)
                                .size(9.5)
                                .color(p.muted),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Botón tema oscuro/claro
                        if icon_square_btn(ui, p, t.tip_theme, |painter, rect, fg| {
                            let c = rect.center();
                            if self.settings.dark_mode {
                                painter.circle_stroke(c, 4.2, Stroke::new(1.5_f32, fg));
                                for i in 0..8 {
                                    let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                                    let p1 = c + Vec2::new(a.cos(), a.sin()) * 6.2;
                                    let p2 = c + Vec2::new(a.cos(), a.sin()) * 8.0;
                                    painter.line_segment([p1, p2], Stroke::new(1.4_f32, fg));
                                }
                            } else {
                                // Luna creciente vectorial nítida (sin máscara, funciona en hover y ambos temas)
                                let mut pts = Vec::with_capacity(28);
                                let outer_r = 6.2_f32;
                                let start_a = -std::f32::consts::FRAC_PI_2 - 0.15;
                                let end_a = 0.22_f32;
                                let steps = 16;
                                for i in 0..=steps {
                                    let t = i as f32 / steps as f32;
                                    let a =
                                        start_a - t * (std::f32::consts::TAU - (end_a - start_a));
                                    pts.push(c + Vec2::new(a.cos(), a.sin()) * outer_r);
                                }
                                let ic = c + Vec2::new(2.7, -2.3);
                                let inner_r = 5.1_f32;
                                let p_end = *pts.last().unwrap() - ic;
                                let p_start = pts[0] - ic;
                                let a0 = p_end.y.atan2(p_end.x);
                                let mut a1 = p_start.y.atan2(p_start.x);
                                if a1 < a0 {
                                    a1 += std::f32::consts::TAU;
                                }
                                let inner_steps = 12;
                                for i in 1..inner_steps {
                                    let t = i as f32 / inner_steps as f32;
                                    let a = a0 + (a1 - a0) * t;
                                    pts.push(ic + Vec2::new(a.cos(), a.sin()) * inner_r);
                                }
                                painter
                                    .add(egui::Shape::closed_line(pts, Stroke::new(1.5_f32, fg)));
                            }
                        }) {
                            self.settings.dark_mode = !self.settings.dark_mode;
                            save_settings(&self.settings);
                        }

                        // Botón Ajustes (engranaje minimalista vectorial de 8 dientes)
                        if icon_square_btn(ui, p, t.tip_settings, |painter, rect, fg| {
                            let c = rect.center();
                            let teeth = 8;
                            let r_in = 5.1_f32;
                            let r_out = 7.3_f32;
                            let step = std::f32::consts::TAU / (teeth as f32);
                            let mut pts = Vec::with_capacity(teeth * 4);
                            for i in 0..teeth {
                                let base = (i as f32) * step;
                                let a0 = base - step * 0.19;
                                let a1 = base - step * 0.13;
                                let a2 = base + step * 0.13;
                                let a3 = base + step * 0.19;
                                pts.push(c + Vec2::new(a0.cos(), a0.sin()) * r_in);
                                pts.push(c + Vec2::new(a1.cos(), a1.sin()) * r_out);
                                pts.push(c + Vec2::new(a2.cos(), a2.sin()) * r_out);
                                pts.push(c + Vec2::new(a3.cos(), a3.sin()) * r_in);
                            }
                            painter.add(egui::Shape::closed_line(pts, Stroke::new(1.4_f32, fg)));
                            painter.circle_stroke(c, 2.3, Stroke::new(1.4_f32, fg));
                        }) {
                            if !self.cjk_fonts_loaded {
                                configure_fonts(ctx, true);
                                self.cjk_fonts_loaded = true;
                            }
                            self.show_settings = true;
                        }

                        // Botón Abrir carpeta
                        if icon_square_btn(ui, p, t.tip_open_folder, |painter, rect, fg| {
                            let c = rect.center();
                            let r = Rect::from_center_size(
                                c + Vec2::new(0.0, 1.0),
                                Vec2::new(13.0, 9.0),
                            );
                            painter.rect_stroke(r, 1.0, Stroke::new(1.5_f32, fg));
                            painter.line_segment(
                                [
                                    r.left_top() + Vec2::new(0.0, -2.0),
                                    r.left_top() + Vec2::new(5.5, -2.0),
                                ],
                                Stroke::new(1.5_f32, fg),
                            );
                        }) {
                            open_in_explorer(
                                &self.settings.output_dir,
                                &self.core.default_download_dir,
                            );
                        }

                        // Botón Actualizar yt-dlp
                        if icon_square_btn(ui, p, t.tip_update_engine, |painter, rect, fg| {
                            let c = rect.center();
                            painter.circle_stroke(c, 5.5, Stroke::new(1.5_f32, fg));
                            painter.line_segment(
                                [c + Vec2::new(2.5, -5.5), c + Vec2::new(6.2, -5.5)],
                                Stroke::new(1.5_f32, fg),
                            );
                            painter.line_segment(
                                [c + Vec2::new(6.2, -5.5), c + Vec2::new(6.2, -1.8)],
                                Stroke::new(1.5_f32, fg),
                            );
                        }) {
                            let core = self.core.clone();
                            self.rt
                                .spawn(async move { run_setup_tools(core, true).await });
                            self.show_toast(t.toast_updating_engine);
                        }

                        // Badge actualización disponible
                        if update_state.update_available {
                            let btn = egui::Button::new(
                                RichText::new(format!(
                                    "{} v{}",
                                    t.update_pill, update_state.latest_version
                                ))
                                .family(FontFamily::Monospace)
                                .size(10.0)
                                .strong()
                                .color(Color32::from_rgb(5, 46, 22)),
                            )
                            .fill(p.ok)
                            .stroke(Stroke::new(1.0_f32, p.ok))
                            .rounding(Rounding::same(2.0));
                            if ui.add_sized([0.0, 30.0], btn).clicked() {
                                if !self.cjk_fonts_loaded {
                                    configure_fonts(ctx, true);
                                    self.cjk_fonts_loaded = true;
                                }
                                self.show_settings = true;
                            }
                        }

                        // Estado de motores (compacto, ajustado al texto)
                        let ready = self.core.engines_ready();
                        let (status_txt, dot_col, border_col) = if setup_state.running {
                            (t.installing, p.muted, p.border)
                        } else if ready {
                            (t.engines_ready, p.ok, p.border_strong)
                        } else {
                            (t.engines_missing, p.err, p.err)
                        };
                        draw_status_pill(
                            ui,
                            p,
                            status_txt,
                            dot_col,
                            border_col,
                            if ready { p.ink } else { dot_col },
                        );
                    });
                });

                ui.add_space(6.0);
                let sep_rect =
                    Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 1.0));
                ui.painter().rect_filled(sep_rect, 0.0, p.border);
                ui.add_space(10.0);

                // ===== BANNER SETUP SI FALTAN MOTORES =====
                if !self.core.engines_ready() || setup_state.running {
                    egui::Frame::none()
                        .fill(p.panel)
                        .stroke(Stroke::new(1.0_f32, p.border_strong))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(t.setup_title)
                                            .family(FontFamily::Monospace)
                                            .size(10.5)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    let msg = if let Some(err) = &setup_state.error {
                                        err.as_str()
                                    } else if setup_state.running {
                                        setup_state.message.as_str()
                                    } else {
                                        t.setup_msg
                                    };
                                    ui.label(RichText::new(msg).size(11.5).color(p.muted));
                                    if setup_state.running {
                                        ui.add_space(4.0);
                                        draw_editorial_progress(
                                            ui,
                                            p,
                                            setup_state.progress,
                                            true,
                                            false,
                                            false,
                                        );
                                    }
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add_enabled(
                                            !setup_state.running,
                                            primary_btn(t.install_btn, p, 10.5),
                                        )
                                        .clicked()
                                    {
                                        let core = self.core.clone();
                                        self.rt.spawn(
                                            async move { run_setup_tools(core, false).await },
                                        );
                                        self.show_toast(t.toast_installing);
                                    }
                                });
                            });
                        });
                    ui.add_space(8.0);
                }

                // ===== WORKSPACE 2 COLUMNAS (calibrado exacto al ancho disponible) =====
                let avail = ui.available_size();
                let gap = 10.0;
                let left_outer = ((avail.x - gap) * 0.585).floor().max(320.0);
                let right_outer = (avail.x - gap - left_outer).floor().max(220.0);
                let inner_h = (avail.y - 28.0).max(200.0);

                ui.spacing_mut().item_spacing.x = gap;
                ui.horizontal_top(|ui| {
                    // --- PANEL IZQUIERDO ---
                    egui::Frame::none()
                        .fill(p.panel)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::same(13.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.vertical(|ui| {
                                let content_w = left_outer - 28.0;
                                ui.set_width(content_w);
                                ui.set_min_height(inner_h);
                                ui.set_max_height(inner_h);

                                egui::ScrollArea::vertical()
                                    .id_salt("left_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let full_w = ui.available_width();

                                        // URL + Pegar + Analizar (alineado exacto a full_w)
                                        ui.horizontal(|ui| {
                                            let paste_w = 58.0;
                                            let analyze_w = 82.0;
                                            let input_w =
                                                (full_w - paste_w - analyze_w - 28.0).max(120.0);
                                            let te =
                                                egui::TextEdit::singleline(&mut self.url_input)
                                                    .desired_width(input_w)
                                                    .hint_text(t.url_placeholder)
                                                    .margin(Vec2::new(8.0, 7.0));
                                            let resp = ui.add(te);
                                            if resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                            {
                                                self.trigger_inspect();
                                            }

                                            if ui
                                                .add_sized(
                                                    [paste_w, 30.0],
                                                    secondary_btn(t.paste, p, 10.0),
                                                )
                                                .clicked()
                                            {
                                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                                    if let Ok(text) = cb.get_text() {
                                                        self.url_input = text.trim().to_string();
                                                        if self.url_input.starts_with("http") {
                                                            self.trigger_inspect();
                                                        }
                                                    }
                                                }
                                            }

                                            let inspect_lbl =
                                                if inspecting { t.analyzing } else { t.analyze };
                                            if ui
                                                .add_enabled_ui(!inspecting, |ui| {
                                                    ui.add_sized(
                                                        [analyze_w, 30.0],
                                                        secondary_btn(inspect_lbl, p, 10.0),
                                                    )
                                                })
                                                .inner
                                                .clicked()
                                            {
                                                self.trigger_inspect();
                                            }
                                        });

                                        if let Some(err) = &self.inline_error {
                                            ui.add_space(6.0);
                                            egui::Frame::none()
                                                .fill(p.panel_alt)
                                                .stroke(Stroke::new(1.0_f32, p.err))
                                                .inner_margin(Margin::symmetric(8.0, 6.0))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(err).size(11.5).color(p.err),
                                                    );
                                                });
                                        }

                                        // Vista previa si hay metadata (con entrada animada)
                                        if let Some(info) = &self.inspected {
                                            let appear = self
                                                .preview_appear_at
                                                .map(|st| {
                                                    (st.elapsed().as_secs_f32() / 0.24)
                                                        .clamp(0.0, 1.0)
                                                })
                                                .unwrap_or(1.0);
                                            if appear < 1.0 {
                                                ctx.request_repaint();
                                            }
                                            ui.add_space(8.0 + (1.0 - appear) * 6.0);
                                            egui::Frame::none()
                                                .fill(p.panel_alt)
                                                .stroke(Stroke::new(1.0_f32, p.border))
                                                .inner_margin(Margin::same(7.0))
                                                .show(ui, |ui| {
                                                    ui.set_opacity(appear);
                                                    ui.horizontal(|ui| {
                                                        if let Some(tex) = &self.thumb_tex {
                                                            ui.image((
                                                                tex.id(),
                                                                Vec2::new(96.0, 54.0),
                                                            ));
                                                        }
                                                        ui.vertical(|ui| {
                                                            ui.horizontal(|ui| {
                                                                solid_tag(
                                                                    ui,
                                                                    p,
                                                                    &info.platform.to_uppercase(),
                                                                );
                                                                if !info.duration_text.is_empty() {
                                                                    outline_tag(
                                                                        ui,
                                                                        p,
                                                                        &info.duration_text,
                                                                    );
                                                                }
                                                                if info.is_playlist {
                                                                    outline_tag(
                                                                        ui,
                                                                        p,
                                                                        &format!(
                                                                            "PLAYLIST ({})",
                                                                            info.playlist_count
                                                                        ),
                                                                    );
                                                                }
                                                            });
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&info.title)
                                                                        .size(12.0)
                                                                        .strong()
                                                                        .color(p.ink),
                                                                )
                                                                .truncate(),
                                                            );
                                                            if !info.uploader.is_empty() {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(
                                                                            &info.uploader,
                                                                        )
                                                                        .size(10.5)
                                                                        .color(p.muted),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            }
                                                        });
                                                    });
                                                });
                                        }

                                        ui.add_space(10.0);

                                        // Selector deslizante animado VIDEO + AUDIO / SOLO AUDIO
                                        draw_sliding_segmented(
                                            ui,
                                            p,
                                            full_w,
                                            &mut self.is_audio,
                                            t.mode_video,
                                            t.mode_audio,
                                        );

                                        ui.add_space(10.0);

                                        // Opciones Video o Solo Audio (2 columnas alineadas exactas a full_w)
                                        let col_w = (full_w - 8.0) * 0.5;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            if !self.is_audio {
                                                ui.vertical(|ui| {
                                                    ui.set_width(col_w);
                                                    mono_label(ui, p, t.quality);
                                                    let mut opts: Vec<(String, String)> = vec![(
                                                        "best".into(),
                                                        t.best_available.into(),
                                                    )];
                                                    if let Some(info) = &self.inspected {
                                                        if !info.qualities.is_empty() {
                                                            for q in &info.qualities {
                                                                opts.push((
                                                                    q.value.clone(),
                                                                    q.label.clone(),
                                                                ));
                                                            }
                                                        }
                                                    }
                                                    if opts.len() == 1 {
                                                        for (v, l) in [
                                                            ("2160", "2160p (4K UHD)"),
                                                            ("1440", "1440p (2K QHD)"),
                                                            ("1080", "1080p (Full HD)"),
                                                            ("720", "720p (HD)"),
                                                            ("480", "480p (SD)"),
                                                            ("360", "360p"),
                                                        ] {
                                                            opts.push((v.into(), l.into()));
                                                        }
                                                    }
                                                    editorial_dropdown(
                                                        ui,
                                                        p,
                                                        "dd_video_q",
                                                        col_w,
                                                        &mut self.video_quality,
                                                        &opts,
                                                        &mut self.open_dropdown,
                                                    );
                                                });
                                                ui.vertical(|ui| {
                                                    ui.set_width(col_w);
                                                    mono_label(ui, p, t.format);
                                                    let opts = vec![
                                                        ("mp4".into(), t.opt_mp4.into()),
                                                        ("mkv".into(), t.opt_mkv.into()),
                                                        ("webm".into(), t.opt_webm.into()),
                                                    ];
                                                    editorial_dropdown(
                                                        ui,
                                                        p,
                                                        "dd_video_fmt",
                                                        col_w,
                                                        &mut self.video_format,
                                                        &opts,
                                                        &mut self.open_dropdown,
                                                    );
                                                });
                                            } else {
                                                ui.vertical(|ui| {
                                                    ui.set_width(col_w);
                                                    mono_label(ui, p, t.audio_format);
                                                    let opts = vec![
                                                        ("mp3".into(), t.opt_mp3.into()),
                                                        ("m4a".into(), "M4A / AAC".into()),
                                                        ("flac".into(), t.opt_flac.into()),
                                                        ("wav".into(), t.opt_wav.into()),
                                                        ("opus".into(), t.opt_opus.into()),
                                                        ("ogg".into(), "OGG (Vorbis)".into()),
                                                        ("aac".into(), "AAC".into()),
                                                    ];
                                                    editorial_dropdown(
                                                        ui,
                                                        p,
                                                        "dd_audio_fmt",
                                                        col_w,
                                                        &mut self.audio_format,
                                                        &opts,
                                                        &mut self.open_dropdown,
                                                    );
                                                });
                                                ui.vertical(|ui| {
                                                    ui.set_width(col_w);
                                                    mono_label(ui, p, t.audio_bitrate);
                                                    let opts = vec![
                                                        ("0".into(), t.best_original.into()),
                                                        ("320K".into(), "320 kbps".into()),
                                                        ("256K".into(), "256 kbps".into()),
                                                        ("192K".into(), "192 kbps".into()),
                                                        ("128K".into(), "128 kbps".into()),
                                                    ];
                                                    editorial_dropdown(
                                                        ui,
                                                        p,
                                                        "dd_audio_q",
                                                        col_w,
                                                        &mut self.audio_quality,
                                                        &opts,
                                                        &mut self.open_dropdown,
                                                    );
                                                });
                                            }
                                        });

                                        ui.add_space(10.0);

                                        // Carpeta de destino (alineada exacta a full_w y misma altura que CAMBIAR)
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(full_w, 30.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                let change_w = 76.0;
                                                let dest_outer_w =
                                                    (full_w - change_w - 6.0).max(120.0);
                                                egui::Frame::none()
                                                    .fill(p.panel_alt)
                                                    .stroke(Stroke::new(1.0_f32, p.border))
                                                    .inner_margin(Margin::symmetric(8.0, 0.0))
                                                    .show(ui, |ui| {
                                                        ui.set_width(dest_outer_w - 16.0);
                                                        ui.set_height(30.0);
                                                        ui.with_layout(
                                                            Layout::left_to_right(Align::Center),
                                                            |ui| {
                                                                ui.label(
                                                                    RichText::new(t.dest)
                                                                        .family(
                                                                            FontFamily::Monospace,
                                                                        )
                                                                        .size(9.5)
                                                                        .strong()
                                                                        .color(p.muted),
                                                                );
                                                                ui.add_space(4.0);
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(
                                                                            &self
                                                                                .settings
                                                                                .output_dir,
                                                                        )
                                                                        .size(11.0)
                                                                        .color(p.ink),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            },
                                                        );
                                                    });

                                                if ui
                                                    .add_sized(
                                                        [change_w, 30.0],
                                                        secondary_btn(t.change, p, 9.5),
                                                    )
                                                    .clicked()
                                                {
                                                    if let Some(dir) = rfd::FileDialog::new()
                                                        .set_directory(&self.settings.output_dir)
                                                        .pick_folder()
                                                    {
                                                        self.settings.output_dir =
                                                            dir.to_string_lossy().to_string();
                                                        save_settings(&self.settings);
                                                        self.show_toast(t.toast_folder_updated);
                                                    }
                                                }
                                            },
                                        );

                                        ui.add_space(8.0);

                                        // Opciones avanzadas plegables (alineadas exactas a full_w)
                                        let adv_t = ui.ctx().animate_value_with_time(
                                            Id::new("adv_open_anim"),
                                            if self.show_advanced { 1.0_f32 } else { 0.0_f32 },
                                            0.22,
                                        );
                                        let adv_inner_w = (full_w - 20.0).max(120.0);
                                        egui::Frame::none()
                                            .fill(p.panel_alt)
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                lerp_color(p.border, p.border_strong, adv_t),
                                            ))
                                            .inner_margin(Margin::symmetric(10.0, 8.0))
                                            .show(ui, |ui| {
                                                ui.set_width(adv_inner_w);
                                                let header_resp = ui.horizontal(|ui| {
                                                    ui.set_width(adv_inner_w);
                                                    ui.label(
                                                        RichText::new(t.advanced)
                                                            .family(FontFamily::Monospace)
                                                            .size(9.5)
                                                            .strong()
                                                            .color(lerp_color(
                                                                p.muted, p.ink, adv_t,
                                                            )),
                                                    );
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            let (chev_r, _) = ui
                                                                .allocate_exact_size(
                                                                    Vec2::splat(14.0),
                                                                    Sense::hover(),
                                                                );
                                                            draw_rotating_chevron(
                                                                ui.painter(),
                                                                chev_r.center(),
                                                                adv_t,
                                                                lerp_color(p.muted, p.ink, adv_t),
                                                            );
                                                        },
                                                    );
                                                });
                                                if header_resp
                                                    .response
                                                    .interact(Sense::click())
                                                    .clicked()
                                                {
                                                    self.show_advanced = !self.show_advanced;
                                                }

                                                if adv_t > 0.01 {
                                                    let body_h = 94.0 * ease_out_cubic(adv_t);
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(adv_inner_w, body_h),
                                                        Layout::top_down(Align::Min),
                                                        |ui| {
                                                            ui.set_clip_rect(
                                                                ui.max_rect()
                                                                    .intersect(ui.clip_rect()),
                                                            );
                                                            ui.set_opacity(adv_t);
                                                            ui.add_space(6.0);
                                                            mono_label(ui, p, t.cookies_label);
                                                            let ck_opts = vec![
                                                                (
                                                                    "none".into(),
                                                                    t.no_cookies.into(),
                                                                ),
                                                                (
                                                                    "edge".into(),
                                                                    "Microsoft Edge".into(),
                                                                ),
                                                                (
                                                                    "chrome".into(),
                                                                    "Google Chrome".into(),
                                                                ),
                                                                (
                                                                    "firefox".into(),
                                                                    "Mozilla Firefox".into(),
                                                                ),
                                                                ("brave".into(), "Brave".into()),
                                                                ("opera".into(), "Opera".into()),
                                                            ];
                                                            editorial_dropdown(
                                                                ui,
                                                                p,
                                                                "dd_cookies",
                                                                adv_inner_w,
                                                                &mut self.cookies_browser,
                                                                &ck_opts,
                                                                &mut self.open_dropdown,
                                                            );
                                                            ui.add_space(7.0);
                                                            ui.horizontal(|ui| {
                                                                ui.add_space(4.0);
                                                                ui.checkbox(
                                                                    &mut self.allow_playlist,
                                                                    t.playlist_full,
                                                                );
                                                                if !self.is_audio {
                                                                    ui.add_space(14.0);
                                                                    ui.checkbox(
                                                                        &mut self.embed_subs,
                                                                        t.subtitles,
                                                                    );
                                                                }
                                                            });
                                                            ui.add_space(4.0);
                                                        },
                                                    );
                                                }
                                            });

                                        ui.add_space(12.0);

                                        // Botón principal DESCARGAR AHORA (alineado exacto a full_w)
                                        let confirm_t = ui.ctx().animate_value_with_time(
                                            Id::new("dl_confirm_anim"),
                                            if self.download_confirm_until.is_some() {
                                                1.0_f32
                                            } else {
                                                0.0_f32
                                            },
                                            0.20,
                                        );
                                        let btn_fill = lerp_color(p.inv_bg, p.ok, confirm_t);
                                        let btn_ink = lerp_color(
                                            p.inv_ink,
                                            Color32::from_rgb(5, 46, 22),
                                            confirm_t,
                                        );
                                        let dl_txt = if self.download_confirm_until.is_some() {
                                            t.added_to_queue
                                        } else {
                                            t.download_now
                                        };
                                        let (dl_rect, dl_resp) = ui.allocate_exact_size(
                                            Vec2::new(full_w, 38.0),
                                            Sense::click(),
                                        );
                                        let hover_t = ui.ctx().animate_value_with_time(
                                            Id::new("dl_hover_anim"),
                                            if dl_resp.hovered() { 1.0_f32 } else { 0.0_f32 },
                                            0.16,
                                        );
                                        let lift = if dl_resp.is_pointer_button_down_on() {
                                            1.0
                                        } else {
                                            -hover_t
                                        };
                                        let draw_rect = dl_rect.translate(Vec2::new(0.0, lift));
                                        ui.painter().rect_filled(draw_rect, 2.0, btn_fill);
                                        ui.painter().rect_stroke(
                                            draw_rect,
                                            2.0,
                                            Stroke::new(1.0_f32, btn_fill),
                                        );
                                        let arrow_offset = hover_t * 2.0;
                                        let font = egui::FontId::new(12.0, FontFamily::Monospace);
                                        let galley = ui.painter().layout_no_wrap(
                                            dl_txt.to_string(),
                                            font.clone(),
                                            btn_ink,
                                        );
                                        let total_w = galley.size().x + 18.0;
                                        let start_x = draw_rect.center().x - total_w * 0.5;
                                        ui.painter().text(
                                            Pos2::new(
                                                start_x + 4.0,
                                                draw_rect.center().y + arrow_offset,
                                            ),
                                            egui::Align2::CENTER_CENTER,
                                            "↓",
                                            font,
                                            btn_ink,
                                        );
                                        ui.painter().galley(
                                            Pos2::new(
                                                start_x + 16.0,
                                                draw_rect.center().y - galley.size().y * 0.5,
                                            ),
                                            galley,
                                            btn_ink,
                                        );

                                        if dl_resp.clicked() {
                                            self.trigger_download();
                                        }
                                    });
                            });
                        });

                    // --- PANEL DERECHO: COLA DE DESCARGAS ---
                    egui::Frame::none()
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::same(13.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.vertical(|ui| {
                                let right_content_w = right_outer - 28.0;
                                ui.set_width(right_content_w);
                                ui.set_min_height(inner_h);
                                ui.set_max_height(inner_h);

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(t.downloads)
                                            .family(FontFamily::Monospace)
                                            .size(11.5)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    solid_tag(ui, p, &format!("{:02}", jobs.len()));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(t.clear)
                                                        .family(FontFamily::Monospace)
                                                        .size(9.5)
                                                        .color(p.muted),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            clear_finished_jobs(&self.core);
                                        }
                                    });
                                });

                                ui.add_space(5.0);
                                let line_r = Rect::from_min_size(
                                    ui.cursor().min,
                                    Vec2::new(ui.available_width(), 1.0),
                                );
                                ui.painter().rect_filled(line_r, 0.0, p.border);
                                ui.add_space(8.0);

                                if jobs.is_empty() {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space((ui.available_height() * 0.30).max(24.0));
                                        let (box_rect, _) = ui
                                            .allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                                        ui.painter().rect_stroke(
                                            box_rect,
                                            2.0,
                                            Stroke::new(1.0_f32, p.border),
                                        );
                                        ui.painter().text(
                                            box_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "↓",
                                            egui::FontId::new(16.0, FontFamily::Monospace),
                                            p.ink,
                                        );
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new(t.empty_title)
                                                .family(FontFamily::Monospace)
                                                .size(10.5)
                                                .strong()
                                                .color(p.ink),
                                        );
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(t.empty_sub).size(11.0).color(p.muted),
                                        );
                                    });
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("jobs_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            for job in &jobs {
                                                egui::Frame::none()
                                                    .fill(p.panel)
                                                    .stroke(Stroke::new(1.0_f32, p.border))
                                                    .inner_margin(Margin::same(9.0))
                                                    .show(ui, |ui| {
                                                        ui.set_width(ui.available_width());
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&job.title)
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(p.ink),
                                                            )
                                                            .truncate(),
                                                        );
                                                        ui.add_space(3.0);
                                                        ui.horizontal(|ui| {
                                                            let badge = if job.is_audio {
                                                                format!(
                                                                    "{} · {}",
                                                                    t.audio_tag,
                                                                    job.format.to_uppercase()
                                                                )
                                                            } else {
                                                                let q = if job.quality == "best" {
                                                                    t.best_tag.to_string()
                                                                } else {
                                                                    format!("{}P", job.quality)
                                                                };
                                                                format!(
                                                                    "{q} · {}",
                                                                    job.format.to_uppercase()
                                                                )
                                                            };
                                                            solid_tag(ui, p, &badge);
                                                            if !job.platform.is_empty() {
                                                                outline_tag(
                                                                    ui,
                                                                    p,
                                                                    &job.platform.to_uppercase(),
                                                                );
                                                            }
                                                        });

                                                        ui.add_space(5.0);
                                                        let active = matches!(
                                                            job.status,
                                                            JobStatus::Queued
                                                                | JobStatus::Downloading
                                                                | JobStatus::Processing
                                                        );
                                                        let done =
                                                            job.status == JobStatus::Completed;
                                                        let is_err = matches!(
                                                            job.status,
                                                            JobStatus::Error | JobStatus::Cancelled
                                                        );
                                                        draw_editorial_progress(
                                                            ui,
                                                            p,
                                                            if done { 1.0 } else { job.progress },
                                                            active,
                                                            done,
                                                            is_err,
                                                        );

                                                        ui.add_space(4.0);
                                                        let st_text = match job.status {
                                                            JobStatus::Queued => {
                                                                t.status_queued.to_string()
                                                            }
                                                            JobStatus::Downloading => {
                                                                format!(
                                                                    "{:.1}%",
                                                                    job.progress * 100.0
                                                                )
                                                            }
                                                            JobStatus::Processing => {
                                                                "FFMPEG...".to_string()
                                                            }
                                                            JobStatus::Paused => {
                                                                if job.progress > 0.0 {
                                                                    format!(
                                                                        "{} · {:.0}%",
                                                                        t.status_paused,
                                                                        job.progress * 100.0
                                                                    )
                                                                } else {
                                                                    t.status_paused.to_string()
                                                                }
                                                            }
                                                            JobStatus::Completed => {
                                                                t.status_done.to_string()
                                                            }
                                                            JobStatus::Cancelled => {
                                                                t.status_cancelled.to_string()
                                                            }
                                                            JobStatus::Error => {
                                                                t.status_error.to_string()
                                                            }
                                                        };
                                                        let mut stats = Vec::new();
                                                        if !job.size.is_empty() {
                                                            stats.push(job.size.clone());
                                                        }
                                                        if !job.speed.is_empty() {
                                                            stats.push(job.speed.clone());
                                                        }
                                                        if !job.eta.is_empty() {
                                                            stats.push(format!("ETA {}", job.eta));
                                                        }
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(st_text)
                                                                    .family(FontFamily::Monospace)
                                                                    .size(9.5)
                                                                    .color(p.muted),
                                                            );
                                                            ui.with_layout(
                                                                Layout::right_to_left(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.label(
                                                                        RichText::new(
                                                                            stats.join(" · "),
                                                                        )
                                                                        .family(
                                                                            FontFamily::Monospace,
                                                                        )
                                                                        .size(9.5)
                                                                        .color(p.muted),
                                                                    );
                                                                },
                                                            );
                                                        });

                                                        if !job.error.is_empty() {
                                                            ui.add_space(3.0);
                                                            ui.label(
                                                                RichText::new(&job.error)
                                                                    .size(10.5)
                                                                    .color(p.err),
                                                            );
                                                        }

                                                        let resumable = matches!(
                                                            job.status,
                                                            JobStatus::Paused | JobStatus::Error
                                                        );
                                                        if active || done || resumable {
                                                            ui.add_space(5.0);
                                                            ui.horizontal(|ui| {
                                                                if active {
                                                                    if ui
                                                                        .add(secondary_btn(
                                                                            t.pause, p, 9.5,
                                                                        ))
                                                                        .clicked()
                                                                    {
                                                                        pause_job(
                                                                            &self.core, &job.id,
                                                                        );
                                                                        self.show_toast(
                                                                            t.toast_paused,
                                                                        );
                                                                    }
                                                                    if ui
                                                                        .add(secondary_btn(
                                                                            t.cancel, p, 9.5,
                                                                        ))
                                                                        .clicked()
                                                                    {
                                                                        cancel_job(
                                                                            &self.core, &job.id,
                                                                        );
                                                                    }
                                                                }
                                                                if resumable {
                                                                    if ui
                                                                        .add(primary_btn(
                                                                            t.resume, p, 9.5,
                                                                        ))
                                                                        .clicked()
                                                                    {
                                                                        resume_job(
                                                                            self.rt.handle(),
                                                                            self.core.clone(),
                                                                            &job.id,
                                                                        );
                                                                        self.show_toast(
                                                                            t.toast_resumed,
                                                                        );
                                                                    }
                                                                    if ui
                                                                        .add(secondary_btn(
                                                                            t.cancel, p, 9.5,
                                                                        ))
                                                                        .clicked()
                                                                    {
                                                                        cancel_job(
                                                                            &self.core, &job.id,
                                                                        );
                                                                    }
                                                                }
                                                                if done
                                                                    && ui
                                                                        .add(primary_btn(
                                                                            t.show_file,
                                                                            p,
                                                                            9.5,
                                                                        ))
                                                                        .clicked()
                                                                {
                                                                    let target =
                                                                        if job.file_path.is_empty()
                                                                        {
                                                                            job.output_dir.as_str()
                                                                        } else {
                                                                            job.file_path.as_str()
                                                                        };
                                                                    let fallback = PathBuf::from(
                                                                        &job.output_dir,
                                                                    );
                                                                    open_in_explorer(
                                                                        target, &fallback,
                                                                    );
                                                                }
                                                            });
                                                        }
                                                    });
                                                ui.add_space(6.0);
                                            }
                                        });
                                }
                            });
                        });
                });
            });

        // ===== MODAL AJUSTES (con parámetros técnicos, idioma y actualizaciones) =====
        let settings_t = ctx.animate_value_with_time(
            Id::new("settings_modal_anim"),
            if self.show_settings { 1.0_f32 } else { 0.0_f32 },
            0.20,
        );
        if settings_t > 0.01 {
            let screen = ctx.screen_rect();
            let alpha = (175.0 * settings_t).round() as u8;
            egui::Area::new(Id::new("settings_backdrop"))
                .order(egui::Order::Middle)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let resp = ui.allocate_rect(screen, Sense::click());
                    ui.painter()
                        .rect_filled(screen, 0.0, Color32::from_black_alpha(alpha));
                    if resp.clicked() {
                        self.show_settings = false;
                        self.open_dropdown = None;
                    }
                });

            let slide_y = (1.0 - ease_out_cubic(settings_t)) * 16.0;
            egui::Window::new("settings_modal")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .resizable(false)
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, slide_y))
                .fixed_size(Vec2::new(470.0, 0.0))
                .frame(
                    egui::Frame::none()
                        .fill(p.panel)
                        .stroke(Stroke::new(1.0_f32, p.border_strong))
                        .inner_margin(Margin::same(16.0)),
                )
                .show(ctx, |ui| {
                    ui.set_opacity(settings_t);
                    ui.horizontal(|ui| {
                        draw_monodrop_logo(ui, 32.0);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(t.settings_title)
                                    .size(14.5)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "MONODROP · {} {APP_VERSION}",
                                    t.version_prefix
                                ))
                                .size(9.5)
                                .color(p.muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_square_btn(ui, p, "Cerrar", |painter, rect, fg| {
                                let r = rect.shrink(9.5);
                                let s = Stroke::new(1.8_f32, fg);
                                painter.line_segment([r.left_top(), r.right_bottom()], s);
                                painter.line_segment([r.right_top(), r.left_bottom()], s);
                            }) {
                                self.show_settings = false;
                                self.open_dropdown = None;
                            }
                        });
                    });

                    ui.add_space(10.0);

                    // Bloque 1: Idioma
                    let modal_w = ui.available_width();
                    egui::Frame::none()
                        .fill(p.panel_alt)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::symmetric(10.0, 7.0))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(modal_w - 22.0, 28.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(t.lang_label)
                                            .size(10.0)
                                            .strong()
                                            .color(p.muted),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let mut lang_key =
                                            lang_to_code(self.settings.lang).to_string();
                                        let prev_key = lang_key.clone();
                                        let lang_opts: Vec<(String, String)> = Lang::ALL
                                            .iter()
                                            .map(|&l| {
                                                (
                                                    lang_to_code(l).to_string(),
                                                    l.display_name().to_string(),
                                                )
                                            })
                                            .collect();
                                        editorial_dropdown(
                                            ui,
                                            p,
                                            "dd_lang",
                                            215.0,
                                            &mut lang_key,
                                            &lang_opts,
                                            &mut self.open_dropdown,
                                        );
                                        if lang_key != prev_key {
                                            self.settings.lang = code_to_lang(&lang_key);
                                            save_settings(&self.settings);
                                        }
                                    });
                                },
                            );
                        });

                    ui.add_space(8.0);

                    // Bloque 2: Velocidad y Parámetros Técnicos
                    egui::Frame::none()
                        .fill(p.panel_alt)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            let inner_w = modal_w - 22.0;
                            ui.set_width(inner_w);
                            let half_w = (inner_w - 10.0) * 0.5;

                            // Fila 1: Límite de velocidad + Fragmentos concurrentes
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.vertical(|ui| {
                                    ui.set_width(half_w);
                                    mono_label(ui, p, t.speed_limit);
                                    let prev_rl = self.settings.rate_limit.clone();
                                    let rl_opts = vec![
                                        ("unlimited".into(), t.unlimited.into()),
                                        ("500K".into(), "500 KB/s".into()),
                                        ("1M".into(), "1 MB/s".into()),
                                        ("2M".into(), "2 MB/s".into()),
                                        ("5M".into(), "5 MB/s".into()),
                                        ("10M".into(), "10 MB/s".into()),
                                        ("20M".into(), "20 MB/s".into()),
                                    ];
                                    editorial_dropdown(
                                        ui,
                                        p,
                                        "dd_rate_limit",
                                        half_w,
                                        &mut self.settings.rate_limit,
                                        &rl_opts,
                                        &mut self.open_dropdown,
                                    );
                                    if self.settings.rate_limit != prev_rl {
                                        save_settings(&self.settings);
                                    }
                                });

                                ui.vertical(|ui| {
                                    ui.set_width(half_w);
                                    mono_label(ui, p, t.concurrent_frags);
                                    let mut frag_str =
                                        self.settings.concurrent_fragments.to_string();
                                    let prev_frag = frag_str.clone();
                                    let frag_opts = vec![
                                        ("1".into(), "1".into()),
                                        ("2".into(), "2".into()),
                                        ("4".into(), "4 (Recomendado)".into()),
                                        ("8".into(), "8".into()),
                                        ("16".into(), "16".into()),
                                    ];
                                    editorial_dropdown(
                                        ui,
                                        p,
                                        "dd_frags",
                                        half_w,
                                        &mut frag_str,
                                        &frag_opts,
                                        &mut self.open_dropdown,
                                    );
                                    if frag_str != prev_frag {
                                        if let Ok(v) = frag_str.parse::<u8>() {
                                            self.settings.concurrent_fragments = v;
                                            save_settings(&self.settings);
                                        }
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            // Fila 2: Reintentos + Proxy opcional
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.vertical(|ui| {
                                    ui.set_width(half_w);
                                    mono_label(ui, p, t.retries_label);
                                    let prev_ret = self.settings.retries.clone();
                                    let ret_opts = vec![
                                        ("3".into(), "3".into()),
                                        ("5".into(), "5".into()),
                                        ("10".into(), "10".into()),
                                        ("infinite".into(), t.unlimited.into()),
                                    ];
                                    editorial_dropdown(
                                        ui,
                                        p,
                                        "dd_retries",
                                        half_w,
                                        &mut self.settings.retries,
                                        &ret_opts,
                                        &mut self.open_dropdown,
                                    );
                                    if self.settings.retries != prev_ret {
                                        save_settings(&self.settings);
                                    }
                                });

                                ui.vertical(|ui| {
                                    ui.set_width(half_w);
                                    mono_label(ui, p, t.proxy_label);
                                    let te = egui::TextEdit::singleline(&mut self.settings.proxy)
                                        .desired_width((half_w - 16.0).max(80.0))
                                        .hint_text("http://127.0.0.1:8080")
                                        .margin(Vec2::new(8.0, 6.0));
                                    if ui.add(te).changed() {
                                        save_settings(&self.settings);
                                    }
                                });
                            });

                            ui.add_space(8.0);
                            if ui
                                .checkbox(&mut self.settings.embed_metadata, t.embed_meta)
                                .changed()
                            {
                                save_settings(&self.settings);
                            }
                        });

                    ui.add_space(8.0);

                    // Bloque 3: Actualizaciones y GitHub
                    egui::Frame::none()
                        .fill(p.panel_alt)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.set_width(modal_w - 22.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(t.updates_title)
                                        .size(10.0)
                                        .strong()
                                        .color(p.ink),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let lbl = if update_state.checking {
                                        t.checking_updates
                                    } else {
                                        t.check_now
                                    };
                                    if ui
                                        .add_enabled(
                                            !update_state.checking,
                                            secondary_btn(lbl, p, 9.5),
                                        )
                                        .clicked()
                                    {
                                        let core = self.core.clone();
                                        self.rt
                                            .spawn(async move { check_github_update(core).await });
                                    }
                                });
                            });

                            ui.add_space(4.0);
                            let upd_msg = if let Some(err) = &update_state.error {
                                err.clone()
                            } else if update_state.update_available {
                                format!("{} v{}", t.update_avail, update_state.latest_version)
                            } else if update_state.checked {
                                t.up_to_date.to_string()
                            } else {
                                t.update_hint.to_string()
                            };
                            ui.label(RichText::new(upd_msg).size(11.0).color(p.muted));

                            if update_state.update_available
                                && !update_state.release_notes.is_empty()
                            {
                                ui.add_space(4.0);
                                egui::ScrollArea::vertical()
                                    .max_height(46.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(&update_state.release_notes)
                                                .size(9.5)
                                                .color(p.ink),
                                        );
                                    });
                            }

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if update_state.update_available
                                    && !update_state.installer_url.is_empty()
                                    && ui.add(primary_btn(t.install_update, p, 9.5)).clicked()
                                {
                                    open_url(&update_state.installer_url);
                                }
                                if ui.add(secondary_btn(t.view_github, p, 9.5)).clicked() {
                                    let url = if !update_state.release_url.is_empty() {
                                        update_state.release_url.clone()
                                    } else {
                                        format!("https://github.com/{GITHUB_REPO}/releases")
                                    };
                                    open_url(&url);
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new(t.about_desc).size(9.5).color(p.muted));
                        });
                });

            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_settings = false;
                self.open_dropdown = None;
            }
        }

        // ===== MODAL CONFIRMACIÓN AL CERRAR CON DESCARGAS ACTIVAS =====
        let exit_t = ctx.animate_value_with_time(
            Id::new("exit_confirm_anim"),
            if self.show_exit_confirm {
                1.0_f32
            } else {
                0.0_f32
            },
            0.18,
        );
        if exit_t > 0.01 {
            let screen = ctx.screen_rect();
            let alpha = (185.0 * exit_t).round() as u8;
            egui::Area::new(Id::new("exit_backdrop"))
                .order(egui::Order::Middle)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let resp = ui.allocate_rect(screen, Sense::click());
                    ui.painter()
                        .rect_filled(screen, 0.0, Color32::from_black_alpha(alpha));
                    if resp.clicked() {
                        self.show_exit_confirm = false;
                    }
                });

            egui::Window::new("exit_confirm_modal")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .resizable(false)
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(390.0, 0.0))
                .frame(
                    egui::Frame::none()
                        .fill(p.panel)
                        .stroke(Stroke::new(1.0_f32, p.border_strong))
                        .inner_margin(Margin::same(16.0)),
                )
                .show(ctx, |ui| {
                    ui.set_opacity(exit_t);
                    ui.label(RichText::new(t.exit_title).size(13.0).strong().color(p.ink));
                    ui.add_space(6.0);
                    ui.label(RichText::new(t.exit_msg).size(11.5).color(p.muted));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(primary_btn(t.exit_confirm, p, 10.0)).clicked() {
                                pause_all_active_jobs(&self.core);
                                self.allow_close = true;
                                self.show_exit_confirm = false;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            ui.add_space(6.0);
                            if ui.add(secondary_btn(t.exit_stay, p, 10.0)).clicked() {
                                self.show_exit_confirm = false;
                            }
                        });
                    });
                });
        }

        // ===== TOAST FLOTANTE ANIMADO =====
        let toast_t = ctx.animate_value_with_time(
            Id::new("toast_anim"),
            if self.toast.is_some() {
                1.0_f32
            } else {
                0.0_f32
            },
            0.18,
        );
        if toast_t > 0.01 {
            if let Some((msg, _)) = &self.toast {
                let y_off = -14.0 + (1.0 - ease_out_cubic(toast_t)) * 18.0;
                egui::Area::new(Id::new("toast_area"))
                    .order(egui::Order::Tooltip)
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, y_off))
                    .show(ctx, |ui| {
                        ui.set_opacity(toast_t);
                        egui::Frame::none()
                            .fill(p.inv_bg)
                            .inner_margin(Margin::symmetric(14.0, 7.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(msg)
                                        .family(FontFamily::Monospace)
                                        .size(10.5)
                                        .strong()
                                        .color(p.inv_ink),
                                );
                            });
                    });
            }
        }
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| {
        ((x as f32) + ((y as f32) - (x as f32)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn lang_to_code(l: Lang) -> &'static str {
    match l {
        Lang::Es => "es",
        Lang::En => "en",
        Lang::ZhCn => "zh-CN",
        Lang::ZhTw => "zh-TW",
        Lang::It => "it",
        Lang::Fr => "fr",
        Lang::Pt => "pt",
        Lang::Ja => "ja",
        Lang::De => "de",
    }
}

fn code_to_lang(code: &str) -> Lang {
    match code {
        "en" => Lang::En,
        "zh-CN" => Lang::ZhCn,
        "zh-TW" => Lang::ZhTw,
        "it" => Lang::It,
        "fr" => Lang::Fr,
        "pt" => Lang::Pt,
        "ja" => Lang::Ja,
        "de" => Lang::De,
        _ => Lang::Es,
    }
}

fn draw_rotating_chevron(painter: &egui::Painter, center: Pos2, open_t: f32, color: Color32) {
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

fn editorial_dropdown(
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

    let (btn_rect, btn_resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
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
    ui.painter().rect_filled(btn_rect, 2.0, p.panel_alt);
    ui.painter()
        .rect_stroke(btn_rect, 2.0, Stroke::new(1.0_f32, border_col));

    let text_clip = Rect::from_min_max(
        Pos2::new(btn_rect.left() + 8.0, btn_rect.top()),
        Pos2::new(btn_rect.right() - 24.0, btn_rect.bottom()),
    );
    let font = egui::FontId::new(11.5, FontFamily::Proportional);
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
        let row_h = 26.0;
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
                    .inner_margin(Margin::same(3.0))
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
                                    ui.painter().rect_filled(r, 1.0, bg);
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

        // Cerrar al hacer clic fuera del dropdown
        if is_open && ui.ctx().input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                if !btn_rect.contains(pos) && !area_resp.response.rect.contains(pos) {
                    *open_dropdown = None;
                }
            }
        }
    }
}

fn draw_monodrop_logo(ui: &mut Ui, size: f32) {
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

    // Flecha redondeada con micro-rebote en hover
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
    // Bandeja en U
    let tray = Stroke::new((size * 0.078).max(1.6), fg);
    let lx = x0 + size * 0.27;
    let rx = x0 + size * 0.73;
    let ty = y0 + size * 0.65;
    let by = y0 + size * 0.75;
    painter.line_segment([Pos2::new(lx, ty), Pos2::new(lx, by)], tray);
    painter.line_segment([Pos2::new(lx, by), Pos2::new(rx, by)], tray);
    painter.line_segment([Pos2::new(rx, by), Pos2::new(rx, ty)], tray);
}

fn draw_status_pill(
    ui: &mut Ui,
    p: Palette,
    text: &str,
    dot_col: Color32,
    border_col: Color32,
    text_col: Color32,
) {
    let font = egui::FontId::new(10.0, FontFamily::Monospace);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, text_col);
    let total_w = galley.size().x + 30.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 30.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, p.panel);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, border_col));

    let dot_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        Vec2::splat(6.0),
    );
    painter.rect_filled(dot_rect, 0.0, dot_col);
    painter.galley(
        Pos2::new(rect.left() + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
}

fn draw_sliding_segmented(
    ui: &mut Ui,
    p: Palette,
    w: f32,
    is_audio: &mut bool,
    left_label: &str,
    right_label: &str,
) {
    let gap = 8.0;
    let btn_w = (w - gap) * 0.5;
    let h = 34.0;

    let anim_audio = ui.ctx().animate_value_with_time(
        Id::new("mode_toggle_anim"),
        if *is_audio { 1.0_f32 } else { 0.0_f32 },
        0.18,
    );

    let mix_color = |a: Color32, b: Color32, t: f32| -> Color32 {
        let m = |x: u8, y: u8| {
            ((x as f32) + ((y as f32) - (x as f32)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Botón izquierdo: VIDEO + AUDIO
        let left_active = 1.0 - anim_audio;
        let (l_rect, l_resp) = ui.allocate_exact_size(Vec2::new(btn_w, h), Sense::click());
        let l_bg = mix_color(p.panel_alt, p.inv_bg, left_active);
        let l_fg = mix_color(p.muted, p.inv_ink, left_active);
        let l_border = if l_resp.hovered() || !*is_audio {
            p.ink
        } else {
            p.border_strong
        };
        ui.painter().rect_filled(l_rect, 2.0, l_bg);
        ui.painter()
            .rect_stroke(l_rect, 2.0, Stroke::new(1.0_f32, l_border));
        ui.painter().text(
            l_rect.center(),
            egui::Align2::CENTER_CENTER,
            left_label,
            egui::FontId::new(11.0, FontFamily::Monospace),
            l_fg,
        );
        if l_resp.clicked() {
            *is_audio = false;
        }

        // Botón derecho: SOLO AUDIO
        let right_active = anim_audio;
        let (r_rect, r_resp) = ui.allocate_exact_size(Vec2::new(btn_w, h), Sense::click());
        let r_bg = mix_color(p.panel_alt, p.inv_bg, right_active);
        let r_fg = mix_color(p.muted, p.inv_ink, right_active);
        let r_border = if r_resp.hovered() || *is_audio {
            p.ink
        } else {
            p.border_strong
        };
        ui.painter().rect_filled(r_rect, 2.0, r_bg);
        ui.painter()
            .rect_stroke(r_rect, 2.0, Stroke::new(1.0_f32, r_border));
        ui.painter().text(
            r_rect.center(),
            egui::Align2::CENTER_CENTER,
            right_label,
            egui::FontId::new(11.0, FontFamily::Monospace),
            r_fg,
        );
        if r_resp.clicked() {
            *is_audio = true;
        }
    });
}

fn draw_editorial_progress(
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

    painter.rect_filled(rect, 0.0, p.panel_alt);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, p.border));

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
        painter.rect_filled(fill_rect, 0.0, color);
    }
}

fn icon_square_btn<F>(ui: &mut Ui, p: Palette, tooltip: &str, draw: F) -> bool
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
    painter.rect_filled(rect, 2.0, bg);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, border));
    draw(painter, rect, fg);
    resp.on_hover_text(tooltip).clicked()
}

fn primary_btn(text: &str, p: Palette, size: f32) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.to_string())
            .family(FontFamily::Monospace)
            .size(size)
            .strong()
            .color(p.inv_ink),
    )
    .fill(p.inv_bg)
    .stroke(Stroke::new(1.0_f32, p.inv_bg))
    .rounding(Rounding::same(2.0))
}

fn secondary_btn(text: &str, p: Palette, size: f32) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.to_string())
            .family(FontFamily::Monospace)
            .size(size)
            .strong()
            .color(p.ink),
    )
    .fill(p.panel_alt)
    .stroke(Stroke::new(1.0_f32, p.border))
    .rounding(Rounding::same(2.0))
}

fn mono_label(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .family(FontFamily::Monospace)
            .size(9.5)
            .strong()
            .color(p.muted),
    );
    ui.add_space(2.0);
}

fn solid_tag(ui: &mut Ui, p: Palette, text: &str) {
    egui::Frame::none()
        .fill(p.inv_bg)
        .inner_margin(Margin::symmetric(5.0, 1.5))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .family(FontFamily::Monospace)
                    .size(9.0)
                    .strong()
                    .color(p.inv_ink),
            );
        });
}

fn outline_tag(ui: &mut Ui, p: Palette, text: &str) {
    egui::Frame::none()
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .inner_margin(Margin::symmetric(5.0, 1.5))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .family(FontFamily::Monospace)
                    .size(9.0)
                    .strong()
                    .color(p.ink),
            );
        });
}

fn lang_needs_cjk(lang: Lang) -> bool {
    matches!(lang, Lang::ZhCn | Lang::ZhTw | Lang::Ja)
}

fn configure_fonts(ctx: &egui::Context, load_cjk: bool) {
    let mut fonts = FontDefinitions::default();

    // Una sola fuente minimalista principal para toda la app (Segoe UI Variable en Win11 o Segoe UI en Win10)
    // compartida entre Proportional y Monospace para total armonía tipográfica.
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

    // Segunda fuente: respaldo universal CJK (Chino simplificado, tradicional y Japonés)
    // cargada bajo demanda para mantener la RAM mínima y garantizar 0 caracteres faltantes en cualquier país.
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

fn main() -> eframe::Result<()> {
    let icon = egui::IconData {
        rgba: WINDOW_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MonoDrop")
            .with_inner_size([960.0, 540.0])
            .with_min_inner_size([760.0, 460.0])
            .with_icon(icon),
        ..Default::default()
    };

    eframe::run_native(
        "MonoDrop",
        options,
        Box::new(|cc| Ok(Box::new(MonoDropApp::new(cc)))),
    )
}

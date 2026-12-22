#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Cursor,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{mpsc, Arc},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, WindowBuilder},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpListener,
    process::Command,
    sync::{Mutex, Notify, RwLock},
};
use uuid::Uuid;
use wry::{WebContext, WebViewBuilder};

#[derive(Debug)]
enum UserEvent {
    Quit,
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_REPO: &str = "Copledot/MonoDrop";

const INDEX_HTML: &str = include_str!("../web/index.html");
const STYLES_CSS: &str = include_str!("../web/styles.css");
const APP_JS: &str = include_str!("../web/app.js");
const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
struct DownloadJob {
    id: String,
    url: String,
    title: String,
    thumbnail: String,
    platform: String,
    mode: String,
    quality: String,
    format: String,
    audio_quality: String,
    output_dir: String,
    status: String, // queued, downloading, processing, completed, error, cancelled
    progress: f64,
    speed: String,
    eta: String,
    size: String,
    file_path: String,
    error: String,
    created_at: String,
}

#[derive(Debug, Clone, Serialize)]
struct SetupState {
    running: bool,
    status: String,
    message: String,
    progress: u8,
}

struct AppState {
    exe_bin_dir: PathBuf,
    user_bin_dir: PathBuf,
    default_download_dir: PathBuf,
    jobs: RwLock<HashMap<String, DownloadJob>>,
    job_order: RwLock<Vec<String>>,
    job_pids: Mutex<HashMap<String, u32>>,
    cancelled_jobs: Mutex<HashMap<String, bool>>,
    setup: RwLock<SetupState>,
    shutdown: Arc<Notify>,
    ui_proxy: Option<EventLoopProxy<UserEvent>>,
}

impl AppState {
    fn resolve_binary(&self, name: &str) -> Option<PathBuf> {
        let user_path = self.user_bin_dir.join(name);
        if user_path.exists() {
            return Some(user_path);
        }
        let exe_path = self.exe_bin_dir.join(name);
        if exe_path.exists() {
            return Some(exe_path);
        }
        None
    }

    fn ytdlp_path(&self) -> Option<PathBuf> {
        self.resolve_binary("yt-dlp.exe")
    }

    fn ffmpeg_path(&self) -> Option<PathBuf> {
        self.resolve_binary("ffmpeg.exe")
    }

    fn ffmpeg_dir(&self) -> PathBuf {
        self.ffmpeg_path()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| self.user_bin_dir.clone())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InspectReq {
    url: String,
    #[serde(default)]
    cookies_browser: String,
    #[serde(default)]
    allow_playlist: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DownloadReq {
    url: String,
    #[serde(default = "default_mode")]
    mode: String,
    #[serde(default = "default_quality")]
    quality: String,
    #[serde(default)]
    format: String,
    #[serde(default = "default_audio_q")]
    audio_quality: String,
    #[serde(default)]
    output_dir: String,
    #[serde(default)]
    cookies_browser: String,
    #[serde(default)]
    allow_playlist: bool,
    #[serde(default)]
    embed_subs: bool,
    #[serde(default)]
    title: String,
    #[serde(default)]
    thumbnail: String,
    #[serde(default)]
    platform: String,
}

fn default_mode() -> String {
    "video".into()
}
fn default_quality() -> String {
    "best".into()
}
fn default_audio_q() -> String {
    "0".into()
}

#[derive(Deserialize)]
struct CancelReq {
    id: String,
}

#[derive(Deserialize)]
struct FolderReq {
    #[serde(default)]
    current: String,
    #[serde(default)]
    path: String,
}

#[derive(Deserialize)]
struct OpenUrlReq {
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstallUpdateReq {
    installer_url: String,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let no_browser = args.iter().any(|a| a.eq_ignore_ascii_case("--no-browser"));
    let mut port: u16 = 8765;
    for arg in &args {
        if let Some(val) = arg.strip_prefix("--port=") {
            if let Ok(p) = val.parse::<u16>() {
                if p > 1024 {
                    port = p;
                }
            }
        }
    }

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let exe_bin_dir = exe_dir.join("bin");
    let local_app_dir = dirs::data_local_dir()
        .unwrap_or_else(|| exe_dir.clone())
        .join("MonoDrop");
    let user_bin_dir = local_app_dir.join("bin");
    let _ = fs::create_dir_all(&user_bin_dir);

    let default_download_dir = dirs::download_dir()
        .map(|d| d.join("MonoDrop"))
        .unwrap_or_else(|| exe_dir.join("Downloads"));

    let default_download_dir = if fs::create_dir_all(&default_download_dir).is_ok() {
        default_download_dir
    } else {
        let fallback = exe_dir.join("Downloads");
        let _ = fs::create_dir_all(&fallback);
        fallback
    };

    if no_browser {
        let rt = tokio::runtime::Runtime::new().expect("No se pudo iniciar Tokio");
        rt.block_on(async move {
            let shutdown = Arc::new(Notify::new());
            let state = Arc::new(AppState {
                exe_bin_dir,
                user_bin_dir,
                default_download_dir,
                jobs: RwLock::new(HashMap::new()),
                job_order: RwLock::new(Vec::new()),
                job_pids: Mutex::new(HashMap::new()),
                cancelled_jobs: Mutex::new(HashMap::new()),
                setup: RwLock::new(SetupState {
                    running: false,
                    status: "idle".into(),
                    message: String::new(),
                    progress: 0,
                }),
                shutdown: shutdown.clone(),
                ui_proxy: None,
            });
            let (listener, _) = bind_available_port(port)
                .await
                .expect("No se pudo iniciar el servidor local");
            axum::serve(listener, build_router(state))
                .with_graceful_shutdown(async move {
                    shutdown.notified().await;
                })
                .await
                .ok();
        });
        return;
    }

    // Modo app de escritorio nativa (ventana Win32 + WebView2 embebido, sin abrir Edge)
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let shutdown = Arc::new(Notify::new());

    let (port_tx, port_rx) = mpsc::channel::<u16>();
    let server_shutdown = shutdown.clone();
    let server_proxy = proxy.clone();

    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("No se pudo iniciar Tokio");
        rt.block_on(async move {
            let state = Arc::new(AppState {
                exe_bin_dir,
                user_bin_dir,
                default_download_dir,
                jobs: RwLock::new(HashMap::new()),
                job_order: RwLock::new(Vec::new()),
                job_pids: Mutex::new(HashMap::new()),
                cancelled_jobs: Mutex::new(HashMap::new()),
                setup: RwLock::new(SetupState {
                    running: false,
                    status: "idle".into(),
                    message: String::new(),
                    progress: 0,
                }),
                shutdown: server_shutdown.clone(),
                ui_proxy: Some(server_proxy),
            });

            let (listener, bound_port) = bind_available_port(port)
                .await
                .expect("No se pudo iniciar el servidor local");
            let _ = port_tx.send(bound_port);

            axum::serve(listener, build_router(state))
                .with_graceful_shutdown(async move {
                    server_shutdown.notified().await;
                })
                .await
                .ok();
        });
    });

    let bound_port = port_rx
        .recv()
        .expect("El servidor local no respondio con su puerto");
    let url = format!("http://127.0.0.1:{bound_port}/");

    let window_icon = Icon::from_rgba(WINDOW_ICON_RGBA.to_vec(), 64, 64).ok();

    let window = WindowBuilder::new()
        .with_title("MonoDrop")
        .with_window_icon(window_icon)
        .with_inner_size(LogicalSize::new(960.0, 540.0))
        .with_min_inner_size(LogicalSize::new(760.0, 460.0))
        .build(&event_loop)
        .expect("No se pudo crear la ventana nativa");

    let webview_data_dir = local_app_dir.join("webview2");
    let _ = fs::create_dir_all(&webview_data_dir);
    let mut web_context = WebContext::new(Some(webview_data_dir));

    let _webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_url(&url)
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .expect("No se pudo inicializar WebView2");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(UserEvent::Quit) => {
                shutdown.notify_one();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/app.js", get(serve_js))
        .route("/api/status", get(api_status))
        .route("/api/setup", post(api_setup))
        .route("/api/update-ytdlp", post(api_update_ytdlp))
        .route("/api/inspect", post(api_inspect))
        .route("/api/download", post(api_download))
        .route("/api/jobs", get(api_jobs))
        .route("/api/jobs/cancel", post(api_cancel_job))
        .route("/api/jobs/clear", post(api_clear_jobs))
        .route("/api/pick-folder", post(api_pick_folder))
        .route("/api/open-folder", post(api_open_folder))
        .route("/api/about", get(api_about))
        .route("/api/check-update", post(api_check_update))
        .route("/api/install-update", post(api_install_update))
        .route("/api/open-url", post(api_open_url))
        .route("/api/shutdown", post(api_shutdown))
        .with_state(state)
}

async fn bind_available_port(start_port: u16) -> Result<(TcpListener, u16), std::io::Error> {
    for offset in 0..20u16 {
        let p = start_port.saturating_add(offset);
        let addr = SocketAddr::from(([127, 0, 0, 1], p));
        if let Ok(listener) = TcpListener::bind(addr).await {
            return Ok((listener, p));
        }
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let listener = TcpListener::bind(addr).await?;
    let p = listener.local_addr()?.port();
    Ok((listener, p))
}

async fn serve_index() -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Html(INDEX_HTML),
    )
}

async fn serve_css() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        STYLES_CSS,
    )
}

async fn serve_js() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        APP_JS,
    )
}

async fn api_status(State(state): State<Arc<AppState>>) -> Json<Value> {
    let yt = state.ytdlp_path().is_some();
    let ff = state.ffmpeg_path().is_some();
    let setup = state.setup.read().await.clone();

    Json(json!({
        "ok": true,
        "ytDlpInstalled": yt,
        "ffmpegInstalled": ff,
        "ready": yt && ff,
        "defaultDownloadDir": state.default_download_dir.to_string_lossy(),
        "setup": setup
    }))
}

async fn api_setup(State(state): State<Arc<AppState>>) -> Json<Value> {
    if !state.setup.read().await.running {
        let st = state.clone();
        tokio::spawn(async move { run_setup_tools(st, false).await });
    }
    Json(json!({ "ok": true, "started": true }))
}

async fn api_update_ytdlp(State(state): State<Arc<AppState>>) -> Json<Value> {
    if !state.setup.read().await.running {
        let st = state.clone();
        tokio::spawn(async move { run_setup_tools(st, true).await });
    }
    Json(json!({ "ok": true, "started": true }))
}

async fn run_setup_tools(state: Arc<AppState>, force_update_ytdlp: bool) {
    {
        let mut s = state.setup.write().await;
        s.running = true;
        s.status = "running".into();
        s.progress = 5;
        s.message = "Preparando descarga de motores...".into();
    }

    let result: Result<(), String> = async {
        let client = reqwest::Client::builder()
            .user_agent("OmniDL-Rust/1.0")
            .build()
            .map_err(|e| e.to_string())?;

        fs::create_dir_all(&state.user_bin_dir).map_err(|e| e.to_string())?;

        if state.ytdlp_path().is_none() || force_update_ytdlp {
            {
                let mut s = state.setup.write().await;
                s.message = "Descargando yt-dlp (motor universal de descargas)...".into();
                s.progress = 20;
            }
            let bytes = client
                .get("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe")
                .send()
                .await
                .map_err(|e| e.to_string())?
                .error_for_status()
                .map_err(|e| e.to_string())?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;

            let target = state.user_bin_dir.join("yt-dlp.exe");
            let tmp = state.user_bin_dir.join("yt-dlp.exe.tmp");
            fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        }

        if state.ffmpeg_path().is_none() {
            {
                let mut s = state.setup.write().await;
                s.message = "Descargando FFmpeg (conversion de audio y video)...".into();
                s.progress = 55;
            }
            let bytes = client
                .get("https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip")
                .send()
                .await
                .map_err(|e| e.to_string())?
                .error_for_status()
                .map_err(|e| e.to_string())?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;

            {
                let mut s = state.setup.write().await;
                s.message = "Extrayendo FFmpeg y FFprobe...".into();
                s.progress = 85;
            }

            let out_dir = state.user_bin_dir.clone();
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let reader = Cursor::new(bytes);
                let mut archive = zip::ZipArchive::new(reader).map_err(|e| e.to_string())?;
                for i in 0..archive.len() {
                    let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
                    let name = Path::new(file.name())
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();

                    if name.eq_ignore_ascii_case("ffmpeg.exe")
                        || name.eq_ignore_ascii_case("ffprobe.exe")
                    {
                        let mut out =
                            fs::File::create(out_dir.join(&name)).map_err(|e| e.to_string())?;
                        std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
                    }
                }
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())??;
        }

        Ok(())
    }
    .await;

    let mut s = state.setup.write().await;
    s.running = false;
    match result {
        Ok(()) => {
            s.progress = 100;
            s.status = "done".into();
            s.message = "Motores listos.".into();
        }
        Err(err) => {
            s.status = "error".into();
            s.message = format!("Error al instalar motores: {err}");
        }
    }
}

async fn api_inspect(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InspectReq>,
) -> (StatusCode, Json<Value>) {
    let url = req.url.trim().to_string();
    if url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Ingresa una URL valida." })),
        );
    }

    let Some(ytdlp) = state.ytdlp_path() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "yt-dlp no esta instalado todavia. Haz clic en 'Instalar motores'." })),
        );
    };

    let mut args = vec![
        "--dump-single-json".to_string(),
        "--no-warnings".to_string(),
        "--skip-download".to_string(),
        "--encoding".to_string(),
        "utf-8".to_string(),
    ];

    if req.allow_playlist {
        args.push("--flat-playlist".into());
    } else {
        args.push("--no-playlist".into());
    }

    if !req.cookies_browser.is_empty() && req.cookies_browser != "none" {
        args.push("--cookies-from-browser".into());
        args.push(req.cookies_browser);
    }

    args.push(url);

    let mut cmd = Command::new(&ytdlp);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = match tokio::time::timeout(std::time::Duration::from_secs(45), cmd.output()).await
    {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": format!("No se pudo ejecutar yt-dlp: {e}") })),
            )
        }
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": "Tiempo de espera agotado al analizar la URL." })),
            )
        }
    };

    if !output.status.success() || output.stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = clean_error(&stderr);
        let msg = if msg.is_empty() {
            "No se pudo analizar el enlace. Verifica la URL o activa las cookies del navegador."
                .to_string()
        } else {
            msg
        };
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": msg })),
        );
    }

    let data: Value = match serde_json::from_slice(&output.stdout) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": format!("Error leyendo metadatos: {e}") })),
            )
        }
    };

    let is_playlist = data.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        || data.get("entries").and_then(|v| v.as_array()).is_some();
    let playlist_count = data
        .get("entries")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);

    let title = data
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Sin titulo");
    let uploader = data
        .get("uploader")
        .or_else(|| data.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let platform = data
        .get("extractor_key")
        .or_else(|| data.get("extractor"))
        .and_then(|v| v.as_str())
        .unwrap_or("Web");
    let thumbnail = data
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let duration = data.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);

    let mut quality_map: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    if let Some(formats) = data.get("formats").and_then(|v| v.as_array()) {
        for f in formats {
            let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
            if vcodec == "none" || vcodec.is_empty() {
                continue;
            }
            let height = f.get("height").and_then(|v| v.as_i64()).unwrap_or(0);
            if height <= 0 {
                continue;
            }
            let fps = f.get("fps").and_then(|v| v.as_f64()).unwrap_or(0.0).round();
            let size = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);

            let entry = quality_map.entry(height).or_insert((0.0, 0.0));
            if fps > entry.0 {
                entry.0 = fps;
            }
            if size > entry.1 {
                entry.1 = size;
            }
        }
    }

    let qualities: Vec<Value> = quality_map
        .into_iter()
        .rev()
        .map(|(h, (fps, sz))| {
            let tag = if h >= 2160 {
                "4K"
            } else if h >= 1440 {
                "2K"
            } else if h >= 1080 {
                "Full HD"
            } else if h >= 720 {
                "HD"
            } else {
                "SD"
            };
            let label = if fps >= 50.0 {
                format!("{h}p {tag} ({}fps)", fps as i64)
            } else {
                format!("{h}p {tag}")
            };
            json!({
                "value": h.to_string(),
                "label": label,
                "height": h,
                "fps": fps,
                "sizeText": if sz > 0.0 { format_bytes(sz) } else { String::new() }
            })
        })
        .collect();

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "info": {
                "title": title,
                "uploader": uploader,
                "platform": platform,
                "thumbnail": thumbnail,
                "duration": duration,
                "durationText": format_duration(duration),
                "isPlaylist": is_playlist,
                "playlistCount": playlist_count,
                "qualities": qualities
            }
        })),
    )
}

async fn api_download(
    State(state): State<Arc<AppState>>,
    Json(req): Json<DownloadReq>,
) -> (StatusCode, Json<Value>) {
    let url = req.url.trim().to_string();
    if url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "URL requerida." })),
        );
    }

    if state.ytdlp_path().is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "yt-dlp no esta instalado." })),
        );
    }

    let output_dir = if req.output_dir.trim().is_empty() {
        state.default_download_dir.clone()
    } else {
        let p = PathBuf::from(req.output_dir.trim());
        if fs::create_dir_all(&p).is_ok() {
            p
        } else {
            state.default_download_dir.clone()
        }
    };

    let format = if req.format.trim().is_empty() {
        if req.mode == "audio" {
            "mp3".to_string()
        } else {
            "mp4".to_string()
        }
    } else {
        req.format.trim().to_lowercase()
    };

    let id = Uuid::new_v4().simple().to_string()[..10].to_string();
    let job = DownloadJob {
        id: id.clone(),
        url: url.clone(),
        title: if req.title.trim().is_empty() {
            url.clone()
        } else {
            req.title.clone()
        },
        thumbnail: req.thumbnail.clone(),
        platform: req.platform.clone(),
        mode: req.mode.clone(),
        quality: req.quality.clone(),
        format,
        audio_quality: req.audio_quality.clone(),
        output_dir: output_dir.to_string_lossy().to_string(),
        status: "queued".into(),
        progress: 0.0,
        speed: String::new(),
        eta: String::new(),
        size: String::new(),
        file_path: String::new(),
        error: String::new(),
        created_at: Local::now().format("%H:%M:%S").to_string(),
    };

    {
        let mut jobs = state.jobs.write().await;
        jobs.insert(id.clone(), job.clone());
    }
    {
        let mut order = state.job_order.write().await;
        order.insert(0, id.clone());
    }

    let st = state.clone();
    tokio::spawn(async move {
        execute_download(
            st,
            id,
            req.cookies_browser,
            req.allow_playlist,
            req.embed_subs,
        )
        .await;
    });

    (StatusCode::OK, Json(json!({ "ok": true, "job": job })))
}

async fn execute_download(
    state: Arc<AppState>,
    job_id: String,
    cookies_browser: String,
    allow_playlist: bool,
    embed_subs: bool,
) {
    let Some(ytdlp) = state.ytdlp_path() else {
        return;
    };

    let job = match state.jobs.read().await.get(&job_id).cloned() {
        Some(j) => j,
        None => return,
    };

    {
        if let Some(j) = state.jobs.write().await.get_mut(&job_id) {
            j.status = "downloading".into();
        }
    }

    let output_template = PathBuf::from(&job.output_dir)
        .join("%(title).180B [%(id)s].%(ext)s")
        .to_string_lossy()
        .to_string();

    let mut args = vec![
        "--newline".to_string(),
        "--progress".to_string(),
        "--no-colors".to_string(),
        "--encoding".to_string(),
        "utf-8".to_string(),
        "--ffmpeg-location".to_string(),
        state.ffmpeg_dir().to_string_lossy().to_string(),
        "-o".to_string(),
        output_template,
    ];

    if allow_playlist {
        args.push("--yes-playlist".into());
    } else {
        args.push("--no-playlist".into());
    }

    if !cookies_browser.is_empty() && cookies_browser != "none" {
        args.push("--cookies-from-browser".into());
        args.push(cookies_browser);
    }

    if job.mode == "audio" {
        let fmt = job.format.as_str();
        args.extend([
            "-x".into(),
            "--audio-format".into(),
            fmt.into(),
            "--audio-quality".into(),
            job.audio_quality.clone(),
            "--add-metadata".into(),
        ]);
        if matches!(fmt, "mp3" | "m4a" | "flac" | "opus") {
            args.push("--embed-thumbnail".into());
        }
    } else {
        let container = job.format.as_str();
        let format_expr = if let Ok(max_h) = job.quality.parse::<u32>() {
            if container == "mp4" {
                format!(
                    "bestvideo[height<={max_h}][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<={max_h}]+bestaudio/best[height<={max_h}]/best"
                )
            } else {
                format!("bestvideo[height<={max_h}]+bestaudio/best[height<={max_h}]/best")
            }
        } else if container == "mp4" {
            "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best".into()
        } else {
            "bestvideo+bestaudio/best".into()
        };

        args.extend([
            "-f".into(),
            format_expr,
            "--merge-output-format".into(),
            container.into(),
            "--add-metadata".into(),
        ]);

        if embed_subs {
            args.extend([
                "--write-subs".into(),
                "--write-auto-subs".into(),
                "--sub-langs".into(),
                "es.*,en.*".into(),
                "--embed-subs".into(),
            ]);
        }
    }

    args.extend([
        "--print".into(),
        "after_move:FINAL_FILE:%(filepath)s".into(),
        job.url.clone(),
    ]);

    let mut cmd = Command::new(&ytdlp);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(j) = state.jobs.write().await.get_mut(&job_id) {
                j.status = "error".into();
                j.error = format!("Error iniciando yt-dlp: {e}");
            }
            return;
        }
    };

    if let Some(pid) = child.id() {
        state.job_pids.lock().await.insert(job_id.clone(), pid);
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let progress_re = Regex::new(
        r"\[download\]\s+(\d+(?:\.\d+)?)%(?:\s+of\s+~?(\S+))?(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?",
    )
    .unwrap();
    let dest_re = Regex::new(
        r#"\[(?:download|Merger|ExtractAudio)\]\s+(?:Destination:\s+|Merging formats into\s+"?)(.+?)"?$"#,
    )
    .unwrap();

    let st_out = state.clone();
    let jid_out = job_id.clone();
    let out_task = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(raw)) = lines.next_line().await {
                let line = raw.trim();
                if let Some(path) = line.strip_prefix("FINAL_FILE:") {
                    if let Some(j) = st_out.jobs.write().await.get_mut(&jid_out) {
                        j.file_path = path.trim().to_string();
                    }
                    continue;
                }

                if let Some(caps) = progress_re.captures(line) {
                    if let Some(j) = st_out.jobs.write().await.get_mut(&jid_out) {
                        if let Some(m) = caps.get(1) {
                            if let Ok(pct) = m.as_str().parse::<f64>() {
                                j.progress = pct;
                            }
                        }
                        if let Some(m) = caps.get(2) {
                            j.size = m.as_str().to_string();
                        }
                        if let Some(m) = caps.get(3) {
                            j.speed = m.as_str().to_string();
                        }
                        if let Some(m) = caps.get(4) {
                            j.eta = m.as_str().to_string();
                        }
                        j.status = "downloading".into();
                    }
                    continue;
                }

                if line.starts_with("[ExtractAudio]")
                    || line.starts_with("[Merger]")
                    || line.starts_with("[Metadata]")
                    || line.starts_with("[EmbedThumbnail]")
                    || line.starts_with("[VideoRemuxer]")
                {
                    if let Some(j) = st_out.jobs.write().await.get_mut(&jid_out) {
                        j.status = "processing".into();
                        j.progress = 99.0;
                    }
                }

                if let Some(caps) = dest_re.captures(line) {
                    if let Some(m) = caps.get(1) {
                        if let Some(j) = st_out.jobs.write().await.get_mut(&jid_out) {
                            if j.file_path.is_empty() {
                                j.file_path = m.as_str().trim().trim_matches('"').to_string();
                            }
                        }
                    }
                }
            }
        }
    });

    let err_task = tokio::spawn(async move {
        let mut collected = String::new();
        if let Some(err) = stderr {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                collected.push_str(&line);
                collected.push('\n');
            }
        }
        collected
    });

    let status = child.wait().await;
    let _ = out_task.await;
    let stderr_text = err_task.await.unwrap_or_default();

    state.job_pids.lock().await.remove(&job_id);
    let was_cancelled = state
        .cancelled_jobs
        .lock()
        .await
        .remove(&job_id)
        .unwrap_or(false);

    if let Some(j) = state.jobs.write().await.get_mut(&job_id) {
        if was_cancelled {
            j.status = "cancelled".into();
        } else if status.map(|s| s.success()).unwrap_or(false) {
            j.status = "completed".into();
            j.progress = 100.0;
            j.speed.clear();
            j.eta = "00:00".into();
        } else {
            j.status = "error".into();
            let cleaned = clean_error(&stderr_text);
            j.error = if cleaned.is_empty() {
                "La descarga fallo.".into()
            } else {
                cleaned
            };
        }
    }
}

async fn api_jobs(State(state): State<Arc<AppState>>) -> Json<Value> {
    let order = state.job_order.read().await;
    let jobs = state.jobs.read().await;
    let list: Vec<DownloadJob> = order
        .iter()
        .filter_map(|id| jobs.get(id).cloned())
        .collect();
    Json(json!({ "ok": true, "jobs": list }))
}

async fn api_cancel_job(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CancelReq>,
) -> Json<Value> {
    state
        .cancelled_jobs
        .lock()
        .await
        .insert(req.id.clone(), true);

    if let Some(j) = state.jobs.write().await.get_mut(&req.id) {
        j.status = "cancelled".into();
    }

    if let Some(pid) = state.job_pids.lock().await.get(&req.id).copied() {
        kill_process_tree(pid);
    }

    Json(json!({ "ok": true }))
}

async fn api_clear_jobs(State(state): State<Arc<AppState>>) -> Json<Value> {
    let mut order = state.job_order.write().await;
    let mut jobs = state.jobs.write().await;
    let mut keep = Vec::new();
    for id in order.iter() {
        let active = jobs
            .get(id)
            .map(|j| matches!(j.status.as_str(), "queued" | "downloading" | "processing"))
            .unwrap_or(false);
        if active {
            keep.push(id.clone());
        } else {
            jobs.remove(id);
        }
    }
    *order = keep;
    Json(json!({ "ok": true }))
}

async fn api_pick_folder(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FolderReq>,
) -> Json<Value> {
    let initial = if !req.current.trim().is_empty() && Path::new(&req.current).exists() {
        PathBuf::from(req.current)
    } else {
        state.default_download_dir.clone()
    };

    let selected = tokio::task::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_title("Selecciona la carpeta de descargas de MonoDrop")
            .set_directory(initial)
            .pick_folder()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten();

    Json(json!({ "ok": true, "path": selected }))
}

async fn api_open_folder(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FolderReq>,
) -> Json<Value> {
    let target = if req.path.trim().is_empty() {
        state.default_download_dir.clone()
    } else {
        PathBuf::from(req.path.trim())
    };

    #[cfg(windows)]
    {
        if target.is_file() {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", target.to_string_lossy()))
                .spawn();
        } else {
            let dir = if target.is_dir() {
                target
            } else {
                let _ = fs::create_dir_all(&state.default_download_dir);
                state.default_download_dir.clone()
            };
            let _ = std::process::Command::new("explorer.exe")
                .arg(dir)
                .spawn();
        }
    }

    Json(json!({ "ok": true }))
}

async fn api_about(State(state): State<Arc<AppState>>) -> Json<Value> {
    let configured = !GITHUB_REPO.is_empty() && !GITHUB_REPO.starts_with("TU_USUARIO/");
    let repo_url = if configured {
        format!("https://github.com/{GITHUB_REPO}")
    } else {
        String::new()
    };
    let releases_url = if configured {
        format!("https://github.com/{GITHUB_REPO}/releases")
    } else {
        String::new()
    };

    Json(json!({
        "ok": true,
        "name": "MonoDrop",
        "version": APP_VERSION,
        "description": "Descargador universal minimalista de video y audio para mas de 1,800 sitios y redes sociales.",
        "stack": "Rust · WebView2 · yt-dlp · FFmpeg",
        "repo": GITHUB_REPO,
        "repoConfigured": configured,
        "repoUrl": repo_url,
        "releasesUrl": releases_url,
        "ytDlpInstalled": state.ytdlp_path().is_some(),
        "ffmpegInstalled": state.ffmpeg_path().is_some()
    }))
}

async fn api_check_update() -> Json<Value> {
    if GITHUB_REPO.is_empty() || GITHUB_REPO.starts_with("TU_USUARIO/") {
        return Json(json!({
            "ok": true,
            "configured": false,
            "updateAvailable": false,
            "currentVersion": APP_VERSION,
            "message": "Configura tu repositorio de GitHub (GITHUB_REPO en src/main.rs) antes de publicar para activar las actualizaciones automaticas."
        }));
    }

    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let client = match reqwest::Client::builder()
        .user_agent(format!("MonoDrop/{APP_VERSION}"))
        .timeout(std::time::Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
    };

    let resp = match client.get(&api_url).send().await {
        Ok(r) => r,
        Err(e) => {
            return Json(json!({
                "ok": false,
                "error": format!("No se pudo conectar con GitHub: {e}")
            }))
        }
    };

    if !resp.status().is_success() {
        return Json(json!({
            "ok": false,
            "error": format!("GitHub respondio con estado {}. Verifica que exista al menos un Release publicado.", resp.status())
        }));
    }

    let body_text = match resp.text().await {
        Ok(t) => t,
        Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
    };
    let data: Value = match serde_json::from_str(&body_text) {
        Ok(v) => v,
        Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
    };

    let tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(APP_VERSION);
    let latest_version = tag.trim_start_matches(['v', 'V']);
    let release_notes = data
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let release_url = data
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut installer_url = String::new();
    if let Some(assets) = data.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            let dl = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.ends_with(".exe") && !dl.is_empty() {
                installer_url = dl.to_string();
                if name.contains("install") || name.contains("setup") {
                    break;
                }
            }
        }
    }

    let update_available = is_newer_version(latest_version, APP_VERSION);

    Json(json!({
        "ok": true,
        "configured": true,
        "updateAvailable": update_available,
        "currentVersion": APP_VERSION,
        "latestVersion": latest_version,
        "releaseNotes": release_notes,
        "releaseUrl": release_url,
        "installerUrl": installer_url
    }))
}

async fn api_install_update(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InstallUpdateReq>,
) -> Json<Value> {
    let url = req.installer_url.trim();
    if !url.starts_with("https://") {
        return Json(json!({ "ok": false, "error": "URL de instalador no valida." }));
    }

    let client = match reqwest::Client::builder()
        .user_agent(format!("MonoDrop/{APP_VERSION}"))
        .build()
    {
        Ok(c) => c,
        Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
    };

    let bytes = match client.get(url).send().await {
        Ok(r) => match r.error_for_status() {
            Ok(ok_r) => match ok_r.bytes().await {
                Ok(b) => b,
                Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
            },
            Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
        },
        Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
    };

    let temp_installer = std::env::temp_dir().join("MonoDrop-Update-install.exe");
    if let Err(e) = fs::write(&temp_installer, &bytes) {
        return Json(json!({ "ok": false, "error": format!("No se pudo guardar el instalador: {e}") }));
    }

    if let Err(e) = std::process::Command::new(&temp_installer).spawn() {
        return Json(json!({ "ok": false, "error": format!("No se pudo ejecutar el instalador: {e}") }));
    }

    let notify = state.shutdown.clone();
    let proxy = state.ui_proxy.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        notify.notify_one();
        if let Some(p) = proxy {
            let _ = p.send_event(UserEvent::Quit);
        }
    });

    Json(json!({ "ok": true }))
}

async fn api_open_url(Json(req): Json<OpenUrlReq>) -> Json<Value> {
    let url = req.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Json(json!({ "ok": false, "error": "URL invalida." }));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    Json(json!({ "ok": true }))
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let l = parse(latest);
    let c = parse(current);
    let max_len = l.len().max(c.len());
    for i in 0..max_len {
        let lv = *l.get(i).unwrap_or(&0);
        let cv = *c.get(i).unwrap_or(&0);
        if lv > cv {
            return true;
        }
        if lv < cv {
            return false;
        }
    }
    false
}

async fn api_shutdown(State(state): State<Arc<AppState>>) -> Json<Value> {
    let notify = state.shutdown.clone();
    let proxy = state.ui_proxy.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(180)).await;
        notify.notify_one();
        if let Some(p) = proxy {
            let _ = p.send_event(UserEvent::Quit);
        }
    });
    Json(json!({ "ok": true }))
}

fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

fn clean_error(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.to_ascii_uppercase().starts_with("WARNING:"))
        .collect();

    let picked = lines
        .iter()
        .rev()
        .find(|l| l.contains("ERROR:"))
        .or_else(|| lines.last())
        .copied()
        .unwrap_or("");

    picked.replace("ERROR:", "").trim().to_string()
}

fn format_duration(seconds: f64) -> String {
    if seconds <= 0.0 {
        return String::new();
    }
    let total = seconds as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn format_bytes(mut bytes: f64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut idx = 0;
    while bytes >= 1024.0 && idx < units.len() - 1 {
        bytes /= 1024.0;
        idx += 1;
    }
    format!("{bytes:.1} {}", units[idx])
}

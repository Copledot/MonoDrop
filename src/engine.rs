use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard, OnceLock,
    },
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::Notify,
};
use tracing::{error, info, warn};
use uuid::Uuid;

/// Versión de la aplicación tomada directamente de `Cargo.toml`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Repositorio oficial usado para comprobar nuevas versiones y notas de release.
pub const GITHUB_REPO: &str = "Copledot/MonoDrop";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Recupera el guard de un `Mutex` aunque otro hilo haya entrado en pánico,
/// evitando caídas en cascada en la UI o el motor de descargas.
pub fn lock_unpoisoned<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Escribe un archivo de texto de forma atómica (`*.tmp` + `rename`) para
/// evitar corrupción de `settings.json` o `history.json` ante cierres bruscos.
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    if let Err(err) = fs::rename(&tmp, path) {
        // En Windows `rename` puede fallar si el destino está brevemente bloqueado;
        // respaldar con escritura directa y limpiar temporal.
        warn!("atomic rename fallback for {}: {err}", path.display());
        let _ = fs::remove_file(&tmp);
        fs::write(path, contents)?;
    }
    Ok(())
}

/// Extrae el ID numérico de un enlace de Twitter/X (`x.com`, `twitter.com`, `fxtwitter`, `vxtwitter`).
pub fn extract_twitter_status_id(url: &str) -> Option<String> {
    let lower = url.trim().to_lowercase();
    if !(lower.contains("twitter.com/")
        || lower.contains("x.com/")
        || lower.contains("fxtwitter.com/")
        || lower.contains("vxtwitter.com/")
        || lower.contains("fixupx.com/"))
    {
        return None;
    }
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let re = RE
        .get_or_init(|| Regex::new(r"(?i)/status(?:es)?/(\d{5,})").ok())
        .as_ref()?;
    re.captures(url.trim())
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

/// Comprueba si una URL apunta directamente a un archivo `.gif` (Tenor, Giphy, CDN, etc.).
pub fn is_direct_gif_url(url: &str) -> bool {
    let clean = url.trim().split(['?', '#']).next().unwrap_or("");
    clean.to_lowercase().ends_with(".gif")
}

/// Resuelve la URL directa de video/GIF de un tweet mediante FxTwitter (con respaldo VxTwitter)
/// cuando `yt-dlp` no logra extraer `animated_gif` o tweets restringidos sin cookies.
async fn resolve_twitter_media_url(
    http: &reqwest::Client,
    tweet_id: &str,
) -> Option<(String, Option<String>)> {
    // 1) FxTwitter API pública
    let fx_url = format!("https://api.fxtwitter.com/status/{tweet_id}");
    if let Ok(resp) = http
        .get(&fx_url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(text) = resp.text().await {
                if let Ok(data) = serde_json::from_str::<Value>(&text) {
                    if let Some(tweet) = data.get("tweet") {
                        let author = tweet
                            .pointer("/author/screen_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("x");
                        let text = tweet
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim();
                        let title = if text.is_empty() {
                            Some(format!("@{author} ({tweet_id})"))
                        } else {
                            Some(format!(
                                "@{author} - {}",
                                text.chars().take(60).collect::<String>()
                            ))
                        };

                        let candidates = [
                            tweet.pointer("/media/videos/0/url"),
                            tweet.pointer("/quote/media/videos/0/url"),
                        ];
                        for cand in candidates.into_iter().flatten() {
                            if let Some(u) = cand.as_str() {
                                if is_valid_http_url(u) {
                                    return Some((u.to_string(), title));
                                }
                            }
                        }
                        if let Some(all) = tweet.pointer("/media/all").and_then(|v| v.as_array()) {
                            for item in all {
                                let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
                                if matches!(kind, "gif" | "video") {
                                    if let Some(u) = item.get("url").and_then(|v| v.as_str()) {
                                        if is_valid_http_url(u) {
                                            return Some((u.to_string(), title));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2) Respaldo VxTwitter API pública
    let vx_url = format!("https://api.vxtwitter.com/Twitter/status/{tweet_id}");
    if let Ok(resp) = http
        .get(&vx_url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(text) = resp.text().await {
                if let Ok(data) = serde_json::from_str::<Value>(&text) {
                    let author = data
                        .get("user_screen_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("x");
                    let title = Some(format!("@{author} ({tweet_id})"));
                    let arrays = [
                        data.get("media_extended").and_then(|v| v.as_array()),
                        data.pointer("/qrt/media_extended")
                            .and_then(|v| v.as_array()),
                    ];
                    for arr in arrays.into_iter().flatten() {
                        for item in arr {
                            let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
                            if matches!(kind, "gif" | "video") {
                                if let Some(u) = item.get("url").and_then(|v| v.as_str()) {
                                    if is_valid_http_url(u) {
                                        return Some((u.to_string(), title));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

/// Descarga un archivo `.gif` directo por HTTP cuando `yt-dlp` no lo trata como video.
async fn download_direct_gif(
    http: &reqwest::Client,
    url: &str,
    output_dir: &str,
    job_id: &str,
) -> Result<String, String> {
    let resp = http
        .get(url)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Error descargando GIF: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Error HTTP descargando GIF: {e}"))?;
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Error leyendo GIF: {e}"))?;
    let clean_path = url.trim().split(['?', '#']).next().unwrap_or("");
    let raw_name = clean_path.rsplit('/').next().unwrap_or("animation.gif");
    let safe_name: String = raw_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let final_name = if safe_name.to_lowercase().ends_with(".gif") && safe_name.len() > 4 {
        safe_name
    } else {
        format!("monodrop_{job_id}.gif")
    };
    let dest = PathBuf::from(output_dir).join(final_name);
    fs::write(&dest, &bytes).map_err(|e| format!("No se pudo guardar GIF: {e}"))?;
    Ok(dest.to_string_lossy().to_string())
}

/// Determina si un error de `yt-dlp` es transitorio/recuperable (caché en frío, HTTP 403,
/// timeout, corte de red, etc.) frente a errores permanentes (video privado, 404, cookies).
pub fn is_retryable_error(stderr: &str) -> bool {
    let lower = stderr.to_lowercase();
    let permanent = [
        "private video",
        "video unavailable",
        "this video has been removed",
        "has been removed by the uploader",
        "sign in to confirm your age",
        "sign in to confirm you",
        "unsupported url",
        "could not copy",
        "cookie",
        "http error 404",
        "http error 410",
        "members-only",
        "join this channel",
        "drm protected",
    ];
    !permanent.iter().any(|p| lower.contains(p))
}

/// Valida que una URL use esquema HTTP/HTTPS y no pueda interpretarse como flag de CLI.
pub fn is_valid_http_url(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("http://") || u.starts_with("https://"))
        && !u.contains('\n')
        && !u.contains('\r')
        && u.len() > 10
}

/// Valida que un proxy opcional use un esquema de red soportado por `yt-dlp`.
pub fn is_valid_proxy_url(proxy: &str) -> bool {
    let p = proxy.trim();
    p.is_empty()
        || p.starts_with("http://")
        || p.starts_with("https://")
        || p.starts_with("socks4://")
        || p.starts_with("socks5://")
        || p.starts_with("socks5h://")
}

fn progress_regex() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\[download\]\s+(\d+(?:\.\d+)?)%(?:\s+of\s+~?(\S+))?(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?",
        )
        .ok()
    })
    .as_ref()
}

fn dest_regex() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"\[(?:download|Merger|ExtractAudio)\]\s+(?:Destination:\s+|Merging formats into\s+"?)(.+?)"?$"#,
        )
        .ok()
    })
    .as_ref()
}

#[derive(Debug, Clone)]
pub struct QualityOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub url: String,
    pub title: String,
    pub uploader: String,
    pub platform: String,
    pub duration_text: String,
    pub is_playlist: bool,
    pub playlist_count: usize,
    pub qualities: Vec<QualityOption>,
    pub thumb_rgba: Option<(usize, usize, Vec<u8>)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Queued,
    Downloading,
    Processing,
    Paused,
    Completed,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadJob {
    pub id: String,
    pub url: String,
    pub title: String,
    pub platform: String,
    pub is_audio: bool,
    #[serde(default)]
    pub video_no_audio: bool,
    pub quality: String,
    pub format: String,
    pub audio_quality: String,
    pub output_dir: String,
    #[serde(default)]
    pub cookies_browser: String,
    #[serde(default)]
    pub cookies_file: String,
    #[serde(default)]
    pub allow_playlist: bool,
    #[serde(default)]
    pub embed_subs: bool,
    #[serde(default)]
    pub rate_limit: String,
    #[serde(default = "default_fragments")]
    pub concurrent_fragments: u8,
    #[serde(default = "default_retries")]
    pub retries: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default = "default_true")]
    pub embed_metadata: bool,
    pub status: JobStatus,
    pub progress: f32,
    pub speed: String,
    pub eta: String,
    pub size: String,
    pub file_path: String,
    pub error: String,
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

#[derive(Debug, Clone, Default)]
pub struct SetupState {
    pub running: bool,
    pub message: String,
    pub progress: f32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateInfo {
    pub checking: bool,
    pub checked: bool,
    pub update_available: bool,
    pub latest_version: String,
    pub release_notes: String,
    pub release_url: String,
    pub installer_url: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StopReason {
    Pause,
    Cancel,
}

pub struct SharedCore {
    pub exe_bin_dir: PathBuf,
    pub user_bin_dir: PathBuf,
    pub default_download_dir: PathBuf,
    pub history_path: PathBuf,
    /// Historial y cola activa de descargas compartida con la UI.
    pub jobs: Mutex<Vec<DownloadJob>>,
    /// Revisión monotónica para evitar clonar `jobs` en frames sin cambios.
    pub jobs_rev: AtomicU64,
    /// Cliente HTTP compartido para reutilizar conexiones TLS y reducir RAM.
    pub http: reqwest::Client,
    pub job_stops: Mutex<HashMap<String, Arc<Notify>>>,
    stop_reasons: Mutex<HashMap<String, StopReason>>,
    pub max_concurrent: AtomicUsize,
    active_slots: AtomicUsize,
    slot_notify: Notify,
    pub notify_on_complete: AtomicBool,
    pub setup: Mutex<SetupState>,
    pub update: Mutex<UpdateInfo>,
    pub inspecting: Mutex<bool>,
    pub inspect_result: Mutex<Option<Result<MediaInfo, String>>>,
}

impl SharedCore {
    /// Inicializa el núcleo compartido, restaura el historial previo y prepara rutas locales.
    pub fn new() -> Arc<Self> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        let exe_bin_dir = exe_dir.join("bin");
        let local_dir = dirs::data_local_dir()
            .unwrap_or_else(|| exe_dir.clone())
            .join("MonoDrop");
        let user_bin_dir = local_dir.join("bin");
        if let Err(err) = fs::create_dir_all(&user_bin_dir) {
            warn!(
                "failed creating user bin dir {}: {err}",
                user_bin_dir.display()
            );
        }

        let history_path = local_dir.join("history.json");
        let initial_jobs = load_history_from(&history_path);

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

        let http = reqwest::Client::builder()
            .user_agent(format!("MonoDrop/{APP_VERSION}"))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Arc::new(Self {
            exe_bin_dir,
            user_bin_dir,
            default_download_dir,
            history_path,
            jobs: Mutex::new(initial_jobs),
            jobs_rev: AtomicU64::new(1),
            http,
            job_stops: Mutex::new(HashMap::new()),
            stop_reasons: Mutex::new(HashMap::new()),
            max_concurrent: AtomicUsize::new(2),
            active_slots: AtomicUsize::new(0),
            slot_notify: Notify::new(),
            notify_on_complete: AtomicBool::new(true),
            setup: Mutex::new(SetupState::default()),
            update: Mutex::new(UpdateInfo::default()),
            inspecting: Mutex::new(false),
            inspect_result: Mutex::new(None),
        })
    }

    /// Incrementa la revisión de la cola para que la UI refresque su caché local.
    pub fn bump_jobs_rev(&self) {
        self.jobs_rev.fetch_add(1, Ordering::Release);
    }

    /// Devuelve la revisión actual de la cola de descargas.
    pub fn jobs_revision(&self) -> u64 {
        self.jobs_rev.load(Ordering::Acquire)
    }

    /// Actualiza el límite de descargas simultáneas (1..=3) y despierta trabajos en espera.
    pub fn set_max_concurrent(&self, n: u8) {
        self.max_concurrent
            .store((n as usize).clamp(1, 3), Ordering::Relaxed);
        self.slot_notify.notify_waiters();
    }

    /// Activa o desactiva la notificación nativa del sistema al finalizar una descarga.
    pub fn set_notify_on_complete(&self, enabled: bool) {
        self.notify_on_complete.store(enabled, Ordering::Relaxed);
    }

    /// Persiste el historial de descargas de forma atómica en disco.
    pub fn persist_history(&self) {
        let snapshot = lock_unpoisoned(&self.jobs).clone();
        save_history_to(&self.history_path, &snapshot);
    }

    pub fn resolve_binary(&self, name: &str) -> Option<PathBuf> {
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

    pub fn ytdlp_path(&self) -> Option<PathBuf> {
        self.resolve_binary("yt-dlp.exe")
    }

    pub fn ffmpeg_path(&self) -> Option<PathBuf> {
        self.resolve_binary("ffmpeg.exe")
    }

    pub fn engines_ready(&self) -> bool {
        self.ytdlp_path().is_some() && self.ffmpeg_path().is_some()
    }

    pub fn ffmpeg_dir(&self) -> PathBuf {
        self.ffmpeg_path()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| self.user_bin_dir.clone())
    }
}

fn load_history_from(path: &Path) -> Vec<DownloadJob> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut jobs: Vec<DownloadJob> = serde_json::from_str(&text).unwrap_or_default();
    // Si la app se cerró forzosamente durante una descarga, marcarla como Paused para poder reanudarla
    for j in &mut jobs {
        if matches!(
            j.status,
            JobStatus::Queued | JobStatus::Downloading | JobStatus::Processing
        ) {
            j.status = JobStatus::Paused;
            j.speed.clear();
            j.eta.clear();
        }
    }
    jobs
}

fn save_history_to(path: &Path, jobs: &[DownloadJob]) {
    // Limitar historial a los últimos 150 elementos para mantenerlo ágil
    let trimmed = if jobs.len() > 150 { &jobs[..150] } else { jobs };
    match serde_json::to_string_pretty(trimmed) {
        Ok(json) => {
            if let Err(err) = write_atomic(path, &json) {
                warn!("failed persisting history to {}: {err}", path.display());
            }
        }
        Err(err) => warn!("failed serializing history: {err}"),
    }
}

/// Descarga o actualiza `yt-dlp.exe` y `ffmpeg.exe` en la carpeta local del usuario.
pub async fn run_setup_tools(core: Arc<SharedCore>, force_update_ytdlp: bool) {
    {
        let mut s = lock_unpoisoned(&core.setup);
        if s.running {
            return;
        }
        s.running = true;
        s.progress = 0.08;
        s.error = None;
        s.message = "Preparando motores...".into();
    }

    let result: Result<(), String> = async {
        let client = &core.http;

        fs::create_dir_all(&core.user_bin_dir).map_err(|e| e.to_string())?;

        if core.ytdlp_path().is_none() || force_update_ytdlp {
            {
                let mut s = lock_unpoisoned(&core.setup);
                s.message = "Descargando yt-dlp...".into();
                s.progress = 0.25;
            }
            info!("downloading latest yt-dlp binary");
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

            let target = core.user_bin_dir.join("yt-dlp.exe");
            let tmp = core.user_bin_dir.join("yt-dlp.exe.tmp");
            fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        }

        if core.ffmpeg_path().is_none() {
            {
                let mut s = lock_unpoisoned(&core.setup);
                s.message = "Descargando FFmpeg...".into();
                s.progress = 0.55;
            }
            info!("downloading FFmpeg release essentials");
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
                let mut s = lock_unpoisoned(&core.setup);
                s.message = "Extrayendo FFmpeg y FFprobe...".into();
                s.progress = 0.85;
            }

            let out_dir = core.user_bin_dir.clone();
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let mut archive =
                    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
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

    let mut s = lock_unpoisoned(&core.setup);
    s.running = false;
    match result {
        Ok(()) => {
            s.progress = 1.0;
            s.message = "Motores listos.".into();
            s.error = None;
            info!("engine setup finished cleanly");
        }
        Err(e) => {
            error!("engine setup failed: {e}");
            s.error = Some(e);
        }
    }
}

/// Analiza metadatos y calidades disponibles de una URL sin descargar el archivo.
pub async fn inspect_url_task(
    core: Arc<SharedCore>,
    url: String,
    cookies_browser: String,
    cookies_file: String,
    allow_playlist: bool,
    proxy: String,
) {
    *lock_unpoisoned(&core.inspecting) = true;
    let res = inspect_url_inner(
        &core,
        &url,
        &cookies_browser,
        &cookies_file,
        allow_playlist,
        &proxy,
    )
    .await;
    *lock_unpoisoned(&core.inspect_result) = Some(res);
    *lock_unpoisoned(&core.inspecting) = false;
}

async fn inspect_url_inner(
    core: &SharedCore,
    url: &str,
    cookies_browser: &str,
    cookies_file: &str,
    allow_playlist: bool,
    proxy: &str,
) -> Result<MediaInfo, String> {
    if !is_valid_http_url(url) {
        return Err("Enlace invalido: debe comenzar con http:// o https://".to_string());
    }
    let ytdlp = core
        .ytdlp_path()
        .ok_or_else(|| "yt-dlp no esta instalado todavia.".to_string())?;

    let mut args = vec![
        "--dump-single-json".to_string(),
        "--no-warnings".to_string(),
        "--skip-download".to_string(),
        "--encoding".to_string(),
        "utf-8".to_string(),
    ];
    if allow_playlist {
        args.push("--flat-playlist".into());
    } else {
        args.push("--no-playlist".into());
    }
    if !cookies_file.trim().is_empty() && Path::new(cookies_file.trim()).is_file() {
        args.push("--cookies".into());
        args.push(cookies_file.trim().to_string());
    } else if !cookies_browser.is_empty() && cookies_browser != "none" {
        args.push("--cookies-from-browser".into());
        args.push(cookies_browser.to_string());
    }
    if !proxy.trim().is_empty() && is_valid_proxy_url(proxy) {
        args.push("--proxy".into());
        args.push(proxy.trim().to_string());
    }
    args.push("--".into());
    args.push(url.trim().to_string());

    let mut cmd = Command::new(&ytdlp);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(std::time::Duration::from_secs(45), cmd.output())
        .await
        .map_err(|_| "Tiempo de espera agotado al analizar la URL.".to_string())?
        .map_err(|e| format!("No se pudo ejecutar yt-dlp: {e}"))?;

    if !output.status.success() || output.stdout.is_empty() {
        // Fallback para tweets con GIF/video que yt-dlp no detecta sin cookies
        if let Some(tweet_id) = extract_twitter_status_id(url) {
            if let Some((media_url, title)) = resolve_twitter_media_url(&core.http, &tweet_id).await
            {
                return Ok(MediaInfo {
                    url: url.to_string(),
                    title: title.unwrap_or_else(|| format!("Twitter GIF ({tweet_id})")),
                    uploader: String::new(),
                    platform: "X / Twitter".into(),
                    duration_text: String::new(),
                    is_playlist: false,
                    playlist_count: 0,
                    qualities: vec![QualityOption {
                        value: "best".into(),
                        label: if media_url.contains("tweet_video") {
                            "GIF Original".into()
                        } else {
                            "Original".into()
                        },
                    }],
                    thumb_rgba: None,
                });
            }
        }
        if is_direct_gif_url(url) {
            return Ok(MediaInfo {
                url: url.to_string(),
                title: "GIF animado".into(),
                uploader: String::new(),
                platform: "GIF".into(),
                duration_text: String::new(),
                is_playlist: false,
                playlist_count: 0,
                qualities: vec![QualityOption {
                    value: "best".into(),
                    label: "GIF Original".into(),
                }],
                thumb_rgba: None,
            });
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = clean_error(&stderr);
        return Err(if msg.is_empty() {
            "No se pudo analizar el enlace.".to_string()
        } else {
            msg
        });
    }

    let data: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Metadatos invalidos: {e}"))?;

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
        .unwrap_or("Sin titulo")
        .to_string();
    let uploader = data
        .get("uploader")
        .or_else(|| data.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let platform = data
        .get("extractor_key")
        .or_else(|| data.get("extractor"))
        .and_then(|v| v.as_str())
        .unwrap_or("WEB")
        .to_string();
    let thumbnail_url = data
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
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

    let qualities: Vec<QualityOption> = quality_map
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
            let base = if fps >= 50.0 {
                format!("{h}p {tag} ({}fps)", fps as i64)
            } else {
                format!("{h}p {tag}")
            };
            let label = if sz > 0.0 {
                format!("{base} (~{})", format_bytes(sz))
            } else {
                base
            };
            QualityOption {
                value: h.to_string(),
                label,
            }
        })
        .collect();

    let thumb_rgba = if thumbnail_url.starts_with("http") {
        fetch_thumbnail(&thumbnail_url).await
    } else {
        None
    };

    Ok(MediaInfo {
        url: url.to_string(),
        title,
        uploader,
        platform,
        duration_text: format_duration(duration),
        is_playlist,
        playlist_count,
        qualities,
        thumb_rgba,
    })
}

async fn fetch_thumbnail(url: &str) -> Option<(usize, usize, Vec<u8>)> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .ok()?;
    let bytes = client.get(url).send().await.ok()?.bytes().await.ok()?;
    tokio::task::spawn_blocking(move || {
        let img = image::load_from_memory(&bytes).ok()?;
        let resized = img.thumbnail(220, 124).to_rgba8();
        let (w, h) = resized.dimensions();
        Some((w as usize, h as usize, resized.into_raw()))
    })
    .await
    .ok()
    .flatten()
}

pub struct DownloadParams {
    pub url: String,
    pub title: String,
    pub platform: String,
    pub is_audio: bool,
    pub video_no_audio: bool,
    pub quality: String,
    pub format: String,
    pub audio_quality: String,
    pub output_dir: String,
    pub cookies_browser: String,
    pub cookies_file: String,
    pub allow_playlist: bool,
    pub embed_subs: bool,
    pub rate_limit: String,
    pub concurrent_fragments: u8,
    pub retries: String,
    pub proxy: String,
    pub embed_metadata: bool,
}

pub fn enqueue_download(
    rt: &tokio::runtime::Handle,
    core: Arc<SharedCore>,
    params: DownloadParams,
) {
    let id = Uuid::new_v4().simple().to_string()[..10].to_string();
    let job = DownloadJob {
        id: id.clone(),
        url: params.url.clone(),
        title: if params.title.trim().is_empty() {
            params.url.clone()
        } else {
            params.title.clone()
        },
        platform: params.platform,
        is_audio: params.is_audio,
        video_no_audio: params.video_no_audio,
        quality: params.quality,
        format: params.format,
        audio_quality: params.audio_quality,
        output_dir: params.output_dir,
        cookies_browser: params.cookies_browser,
        cookies_file: params.cookies_file,
        allow_playlist: params.allow_playlist,
        embed_subs: params.embed_subs,
        rate_limit: params.rate_limit,
        concurrent_fragments: params.concurrent_fragments.max(1),
        retries: params.retries,
        proxy: params.proxy,
        embed_metadata: params.embed_metadata,
        status: JobStatus::Queued,
        progress: 0.0,
        speed: String::new(),
        eta: String::new(),
        size: String::new(),
        file_path: String::new(),
        error: String::new(),
    };

    lock_unpoisoned(&core.jobs).insert(0, job.clone());
    core.bump_jobs_rev();
    core.persist_history();

    rt.spawn(async move {
        execute_download(core, id, job).await;
    });
}

/// Reanuda un trabajo pausado o con error desde el punto guardado (`--continue`).
pub fn resume_job(rt: &tokio::runtime::Handle, core: Arc<SharedCore>, job_id: &str) {
    let job_opt = {
        let mut jobs = lock_unpoisoned(&core.jobs);
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            if matches!(j.status, JobStatus::Paused | JobStatus::Error) {
                j.status = JobStatus::Queued;
                j.error.clear();
                Some(j.clone())
            } else {
                None
            }
        } else {
            None
        }
    };

    if let Some(job) = job_opt {
        core.bump_jobs_rev();
        core.persist_history();
        let id = job.id.clone();
        rt.spawn(async move {
            execute_download(core, id, job).await;
        });
    }
}

/// Construye el arreglo de argumentos seguros para `yt-dlp` (sin concatenación de shell
/// y siempre con separador `--` antes de la URL para evitar inyección de flags).
pub fn build_ytdlp_args(job: &DownloadJob, ffmpeg_dir: &Path, clear_cache: bool) -> Vec<String> {
    let output_template = PathBuf::from(&job.output_dir)
        .join("%(title).180B [%(id)s].%(ext)s")
        .to_string_lossy()
        .to_string();

    let mut args = vec![
        "--continue".to_string(),
        "--newline".to_string(),
        "--progress".to_string(),
        "--no-colors".to_string(),
        "--encoding".to_string(),
        "utf-8".to_string(),
        "--ffmpeg-location".to_string(),
        ffmpeg_dir.to_string_lossy().to_string(),
        "--concurrent-fragments".to_string(),
        job.concurrent_fragments.max(1).to_string(),
        "--retries".to_string(),
        if job.retries.trim().is_empty() {
            "5".to_string()
        } else {
            job.retries.trim().to_string()
        },
        "--fragment-retries".to_string(),
        "5".to_string(),
        "--socket-timeout".to_string(),
        "20".to_string(),
        "-o".to_string(),
        output_template,
    ];

    if clear_cache {
        args.push("--rm-cache-dir".into());
        args.push("--no-cache-dir".into());
    }

    if !job.rate_limit.trim().is_empty() && job.rate_limit != "unlimited" {
        args.push("--limit-rate".into());
        args.push(job.rate_limit.trim().to_string());
    }

    if !job.proxy.trim().is_empty() && is_valid_proxy_url(&job.proxy) {
        args.push("--proxy".into());
        args.push(job.proxy.trim().to_string());
    }

    if job.allow_playlist {
        args.push("--yes-playlist".into());
    } else {
        args.push("--no-playlist".into());
    }

    if !job.cookies_file.trim().is_empty() {
        args.push("--cookies".into());
        args.push(job.cookies_file.trim().to_string());
    } else if !job.cookies_browser.is_empty() && job.cookies_browser != "none" {
        args.push("--cookies-from-browser".into());
        args.push(job.cookies_browser.clone());
    }

    if job.is_audio {
        let fmt = job.format.as_str();
        args.extend([
            "-x".into(),
            "--audio-format".into(),
            fmt.into(),
            "--audio-quality".into(),
            job.audio_quality.clone(),
        ]);
        if job.embed_metadata {
            args.push("--add-metadata".into());
            if matches!(fmt, "mp3" | "m4a" | "flac" | "opus") {
                args.push("--embed-thumbnail".into());
            }
        }
    } else {
        let container = job.format.as_str();
        let is_gif = container == "gif";
        let video_only = job.video_no_audio || is_gif;
        let format_expr = if video_only {
            if let Ok(max_h) = job.quality.parse::<u32>() {
                if container == "mp4" {
                    format!(
                        "bestvideo[height<={max_h}][ext=mp4]/bestvideo[height<={max_h}]/best[height<={max_h}]/best"
                    )
                } else {
                    format!("bestvideo[height<={max_h}]/best[height<={max_h}]/best")
                }
            } else if container == "mp4" {
                "bestvideo[ext=mp4]/bestvideo/best".into()
            } else {
                "bestvideo/best".into()
            }
        } else if let Ok(max_h) = job.quality.parse::<u32>() {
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

        args.extend(["-f".into(), format_expr]);
        if is_gif {
            args.extend([
                "--recode-video".into(),
                "gif".into(),
                "--postprocessor-args".into(),
                "VideoConvertor+ffmpeg_o:-vf fps=15,scale=min(720\\,iw):-1:flags=lanczos -an -loop 0"
                    .into(),
            ]);
        } else if job.video_no_audio {
            args.extend([
                "--remux-video".into(),
                container.into(),
                "--postprocessor-args".into(),
                "VideoRemuxer+ffmpeg_o:-an".into(),
            ]);
        } else {
            args.extend(["--merge-output-format".into(), container.into()]);
        }
        if job.embed_metadata && !is_gif {
            args.push("--add-metadata".into());
        }

        if job.embed_subs && !is_gif {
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
        "--".into(),
        job.url.trim().to_string(),
    ]);
    args
}

async fn execute_download(core: Arc<SharedCore>, job_id: String, job: DownloadJob) {
    if !is_valid_http_url(&job.url) {
        update_job(&core, &job_id, |j| {
            j.status = JobStatus::Error;
            j.error = "Enlace invalido: debe comenzar con http:// o https://".into();
        });
        core.persist_history();
        return;
    }

    // Esperar un cupo disponible según max_concurrent (1, 2 o 3)
    let stop_notify = Arc::new(Notify::new());
    lock_unpoisoned(&core.job_stops).insert(job_id.clone(), stop_notify.clone());

    loop {
        if lock_unpoisoned(&core.stop_reasons).contains_key(&job_id) {
            lock_unpoisoned(&core.job_stops).remove(&job_id);
            let reason = lock_unpoisoned(&core.stop_reasons).remove(&job_id);
            update_job(&core, &job_id, |j| {
                j.status = match reason {
                    Some(StopReason::Pause) => JobStatus::Paused,
                    _ => JobStatus::Cancelled,
                };
            });
            core.persist_history();
            return;
        }
        let max_c = core.max_concurrent.load(Ordering::Relaxed).max(1);
        let cur = core.active_slots.load(Ordering::Acquire);
        if cur < max_c
            && core
                .active_slots
                .compare_exchange(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            break;
        }
        tokio::select! {
            _ = core.slot_notify.notified() => {},
            _ = stop_notify.notified() => {},
        }
    }

    struct SlotGuard(Arc<SharedCore>);
    impl Drop for SlotGuard {
        fn drop(&mut self) {
            self.0.active_slots.fetch_sub(1, Ordering::AcqRel);
            self.0.slot_notify.notify_one();
        }
    }
    let _slot_guard = SlotGuard(core.clone());

    // Si los motores se están descargando/actualizando o aún faltan, esperar/preparar antes de fallar.
    if lock_unpoisoned(&core.setup).running || !core.engines_ready() {
        if !lock_unpoisoned(&core.setup).running && !core.engines_ready() {
            run_setup_tools(core.clone(), false).await;
        } else {
            for _ in 0..480 {
                if !lock_unpoisoned(&core.setup).running {
                    break;
                }
                if lock_unpoisoned(&core.stop_reasons).contains_key(&job_id) {
                    break;
                }
                tokio::select! {
                    _ = tokio::time::sleep(std::time::Duration::from_millis(250)) => {},
                    _ = stop_notify.notified() => break,
                }
            }
        }
        if lock_unpoisoned(&core.stop_reasons).contains_key(&job_id) {
            lock_unpoisoned(&core.job_stops).remove(&job_id);
            let reason = lock_unpoisoned(&core.stop_reasons).remove(&job_id);
            update_job(&core, &job_id, |j| {
                j.status = match reason {
                    Some(StopReason::Pause) => JobStatus::Paused,
                    _ => JobStatus::Cancelled,
                };
            });
            core.persist_history();
            return;
        }
    }

    let Some(ytdlp) = core.ytdlp_path() else {
        lock_unpoisoned(&core.job_stops).remove(&job_id);
        update_job(&core, &job_id, |j| {
            j.status = JobStatus::Error;
            j.error = "yt-dlp no esta instalado.".into();
        });
        core.persist_history();
        return;
    };

    if let Err(e) = fs::create_dir_all(&job.output_dir) {
        lock_unpoisoned(&core.job_stops).remove(&job_id);
        update_job(&core, &job_id, |j| {
            j.status = JobStatus::Error;
            j.error = format!("No se pudo crear carpeta: {e}");
        });
        core.persist_history();
        return;
    }

    update_job(&core, &job_id, |j| {
        j.status = JobStatus::Downloading;
        j.error.clear();
    });
    core.persist_history();

    // Intento normal + reintento automático con caché limpia y fallback de Twitter/X GIFs
    let mut active_job = job.clone();
    let mut final_ok = false;
    let mut final_stderr = String::new();
    for attempt in 0..2 {
        let clear_cache = attempt > 0;
        let args = build_ytdlp_args(&active_job, &core.ffmpeg_dir(), clear_cache);

        let mut cmd = Command::new(&ytdlp);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                error!("failed spawning yt-dlp for job {job_id}: {e}");
                final_stderr = format!("ERROR: Error iniciando yt-dlp: {e}");
                break;
            }
        };

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let core_out = core.clone();
        let jid_out = job_id.clone();
        let out_task = tokio::spawn(async move {
            if let Some(out) = stdout {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(raw)) = lines.next_line().await {
                    let line = raw.trim();
                    if let Some(path) = line.strip_prefix("FINAL_FILE:") {
                        update_job(&core_out, &jid_out, |j| {
                            j.file_path = path.trim().to_string()
                        });
                        continue;
                    }
                    if let Some(caps) = progress_regex().and_then(|re| re.captures(line)) {
                        update_job(&core_out, &jid_out, |j| {
                            if let Some(m) = caps.get(1) {
                                if let Ok(pct) = m.as_str().parse::<f32>() {
                                    j.progress = (pct / 100.0).clamp(0.0, 1.0);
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
                            j.status = JobStatus::Downloading;
                        });
                        continue;
                    }
                    if line.starts_with("[ExtractAudio]")
                        || line.starts_with("[Merger]")
                        || line.starts_with("[Metadata]")
                        || line.starts_with("[EmbedThumbnail]")
                        || line.starts_with("[VideoRemuxer]")
                        || line.starts_with("[VideoConvertor]")
                    {
                        update_job(&core_out, &jid_out, |j| {
                            j.status = JobStatus::Processing;
                            j.progress = 0.99;
                        });
                    }
                    if let Some(caps) = dest_regex().and_then(|re| re.captures(line)) {
                        if let Some(m) = caps.get(1) {
                            update_job(&core_out, &jid_out, |j| {
                                if j.file_path.is_empty() {
                                    j.file_path = m.as_str().trim().trim_matches('"').to_string();
                                }
                            });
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

        let status = tokio::select! {
            res = child.wait() => res,
            _ = stop_notify.notified() => {
                let _ = child.kill().await;
                child.wait().await
            }
        };
        let _ = out_task.await;
        final_stderr = err_task.await.unwrap_or_default();
        final_ok = status.map(|s| s.success()).unwrap_or(false);

        if final_ok || lock_unpoisoned(&core.stop_reasons).contains_key(&job_id) {
            break;
        }
        if attempt == 0 {
            // Fallback 1: tweet de Twitter/X con GIF o video que yt-dlp no detecta sin cookies
            if let Some(tweet_id) = extract_twitter_status_id(&active_job.url) {
                if let Some((media_url, resolved_title)) =
                    resolve_twitter_media_url(&core.http, &tweet_id).await
                {
                    info!("job {job_id} resolved Twitter/X GIF/media via fallback API");
                    active_job.url = media_url;
                    if let Some(t) = resolved_title {
                        update_job(&core, &job_id, |j| {
                            if j.title == j.url || j.title.is_empty() {
                                j.title = t.clone();
                            }
                        });
                    }
                    continue;
                }
            }
            // Fallback 2: enlace directo a archivo .gif (Tenor, Giphy, CDN)
            if is_direct_gif_url(&active_job.url) {
                match download_direct_gif(
                    &core.http,
                    &active_job.url,
                    &active_job.output_dir,
                    &job_id,
                )
                .await
                {
                    Ok(saved_path) => {
                        update_job(&core, &job_id, |j| {
                            j.file_path = saved_path;
                        });
                        final_ok = true;
                        break;
                    }
                    Err(e) => {
                        final_stderr = format!("ERROR: {e}");
                        break;
                    }
                }
            }
            // Fallback 3: reintento automático silencioso con caché limpia ante errores transitorios
            if is_retryable_error(&final_stderr) {
                warn!(
                    "job {job_id} failed on first attempt; retrying automatically with clean cache"
                );
                tokio::select! {
                    _ = tokio::time::sleep(std::time::Duration::from_millis(700)) => {},
                    _ = stop_notify.notified() => break,
                }
                continue;
            }
        }
        break;
    }

    lock_unpoisoned(&core.job_stops).remove(&job_id);
    let stop_reason = lock_unpoisoned(&core.stop_reasons).remove(&job_id);

    let mut completed_title: Option<String> = None;
    update_job(&core, &job_id, |j| match stop_reason {
        Some(StopReason::Pause) => {
            j.status = JobStatus::Paused;
            j.speed.clear();
            j.eta.clear();
        }
        Some(StopReason::Cancel) => {
            j.status = JobStatus::Cancelled;
            j.speed.clear();
            j.eta.clear();
        }
        None => {
            if final_ok {
                j.status = JobStatus::Completed;
                j.progress = 1.0;
                j.speed.clear();
                j.eta = "00:00".into();
                completed_title = Some(j.title.clone());
            } else {
                j.status = JobStatus::Error;
                let cleaned = clean_error(&final_stderr);
                j.error = if cleaned.is_empty() {
                    "La descarga fallo.".into()
                } else {
                    cleaned
                };
                error!("job {job_id} failed: {}", j.error);
            }
        }
    });
    core.persist_history();

    if let Some(title) = completed_title {
        info!("job {job_id} completed: {title}");
        if core.notify_on_complete.load(Ordering::Relaxed) {
            send_completion_notification(&title);
        }
    }
}

fn send_completion_notification(title: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let safe = title
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
            .chars()
            .take(120)
            .collect::<String>();
        let ps = "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
                  [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null; \
                  $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; \
                  $xml.LoadXml('<toast><visual><binding template=\"ToastText02\"><text id=\"1\">MonoDrop</text><text id=\"2\">' + $env:MONODROP_TITLE + '</text></binding></visual></toast>'); \
                  $toast = New-Object Windows.UI.Notifications.ToastNotification $xml; \
                  [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show($toast)";
        if let Err(err) = std::process::Command::new("powershell.exe")
            .env("MONODROP_TITLE", safe)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                ps,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            warn!("failed spawning Windows toast notification: {err}");
        }
    }
    #[cfg(not(windows))]
    {
        let _ = title;
    }
}

fn update_job<F: FnOnce(&mut DownloadJob)>(core: &SharedCore, id: &str, f: F) {
    let mut jobs = lock_unpoisoned(&core.jobs);
    if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
        f(j);
        core.bump_jobs_rev();
    }
}

/// Pausa una descarga activa conservando el archivo parcial para reanudarla luego.
pub fn pause_job(core: &SharedCore, id: &str) {
    lock_unpoisoned(&core.stop_reasons).insert(id.to_string(), StopReason::Pause);
    update_job(core, id, |j| {
        j.status = JobStatus::Paused;
        j.speed.clear();
        j.eta.clear();
    });
    if let Some(notify) = lock_unpoisoned(&core.job_stops).get(id).cloned() {
        notify.notify_one();
    }
    core.persist_history();
}

/// Pausa todas las descargas activas (usado al confirmar el cierre de la aplicación).
pub fn pause_all_active_jobs(core: &SharedCore) {
    let active_ids: Vec<String> = {
        let jobs = lock_unpoisoned(&core.jobs);
        jobs.iter()
            .filter(|j| {
                matches!(
                    j.status,
                    JobStatus::Queued | JobStatus::Downloading | JobStatus::Processing
                )
            })
            .map(|j| j.id.clone())
            .collect()
    };
    for id in active_ids {
        pause_job(core, &id);
    }
}

/// Cancela definitivamente una descarga activa o pausada.
pub fn cancel_job(core: &SharedCore, id: &str) {
    lock_unpoisoned(&core.stop_reasons).insert(id.to_string(), StopReason::Cancel);
    update_job(core, id, |j| {
        j.status = JobStatus::Cancelled;
        j.speed.clear();
        j.eta.clear();
    });
    if let Some(notify) = lock_unpoisoned(&core.job_stops).get(id).cloned() {
        notify.notify_one();
    }
    core.persist_history();
}

/// Elimina un ítem puntual del historial de descargas.
pub fn remove_job(core: &SharedCore, id: &str) {
    {
        let mut jobs = lock_unpoisoned(&core.jobs);
        jobs.retain(|j| j.id != id);
    }
    core.bump_jobs_rev();
    core.persist_history();
}

/// Elimina todas las descargas finalizadas/canceladas/con error, conservando activas y pausadas.
pub fn clear_finished_jobs(core: &SharedCore) -> usize {
    let removed = {
        let mut jobs = lock_unpoisoned(&core.jobs);
        let before = jobs.len();
        jobs.retain(|j| {
            matches!(
                j.status,
                JobStatus::Queued
                    | JobStatus::Downloading
                    | JobStatus::Processing
                    | JobStatus::Paused
            )
        });
        before.saturating_sub(jobs.len())
    };
    if removed > 0 {
        core.bump_jobs_rev();
        core.persist_history();
    }
    removed
}

/// Consulta GitHub Releases para verificar si existe una versión más reciente.
pub async fn check_github_update(core: Arc<SharedCore>) {
    {
        let mut u = lock_unpoisoned(&core.update);
        if u.checking {
            return;
        }
        u.checking = true;
        u.error = None;
    }

    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let res: Result<UpdateInfo, String> = async {
        let resp = core
            .http
            .get(&api_url)
            .timeout(std::time::Duration::from_secs(12))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("GitHub HTTP {}", resp.status()));
        }
        let text = resp.text().await.map_err(|e| e.to_string())?;
        let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;

        let tag = data
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or(APP_VERSION);
        let latest = tag.trim_start_matches(['v', 'V']).to_string();
        let notes = data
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

        Ok(UpdateInfo {
            checking: false,
            checked: true,
            update_available: is_newer_version(&latest, APP_VERSION),
            latest_version: latest,
            release_notes: notes,
            release_url,
            installer_url,
            error: None,
        })
    }
    .await;

    let mut u = lock_unpoisoned(&core.update);
    match res {
        Ok(info) => *u = info,
        Err(e) => {
            warn!("github update check failed: {e}");
            u.checking = false;
            u.checked = true;
            u.error = Some(e);
        }
    }
}

/// Abre la carpeta contenedora en el explorador del sistema (seleccionando el archivo si existe).
pub fn open_in_explorer(path: &str, fallback_dir: &Path) {
    let target = if path.trim().is_empty() {
        fallback_dir.to_path_buf()
    } else {
        PathBuf::from(path.trim())
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if target.is_file() {
            let clean = target.to_string_lossy().replace('/', "\\").replace('"', "");
            if let Err(err) = std::process::Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{clean}\""))
                .spawn()
            {
                warn!("failed opening explorer for file {clean}: {err}");
            }
        } else {
            let dir = if target.is_dir() {
                target
            } else {
                let _ = fs::create_dir_all(fallback_dir);
                fallback_dir.to_path_buf()
            };
            let clean = dir.to_string_lossy().replace('/', "\\").replace('"', "");
            if let Err(err) = std::process::Command::new("explorer.exe")
                .raw_arg(format!("\"{clean}\""))
                .spawn()
            {
                warn!("failed opening explorer for dir {clean}: {err}");
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let dir = if target.exists() {
            target
        } else {
            let _ = fs::create_dir_all(fallback_dir);
            fallback_dir.to_path_buf()
        };
        let _ = std::process::Command::new("open").arg(dir).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let dir = if target.is_file() {
            target.parent().unwrap_or(fallback_dir).to_path_buf()
        } else if target.is_dir() {
            target
        } else {
            let _ = fs::create_dir_all(fallback_dir);
            fallback_dir.to_path_buf()
        };
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

/// Abre un archivo multimedia directamente con la aplicación predeterminada del sistema.
pub fn open_file(path: &str) {
    let target = PathBuf::from(path.trim());
    if !target.is_file() {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let clean = target.to_string_lossy().replace('/', "\\").replace('"', "");
        if let Err(err) = std::process::Command::new("explorer.exe")
            .raw_arg(format!("\"{clean}\""))
            .spawn()
        {
            warn!("failed opening file {clean}: {err}");
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(target).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

pub fn extract_urls_from_text(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        let line = line.strip_prefix("URL=").map(str::trim).unwrap_or(line);
        for token in line.split_whitespace() {
            let candidate =
                token.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | ',' | ';'));
            if (candidate.starts_with("http://") || candidate.starts_with("https://"))
                && !out.iter().any(|u| u == candidate)
            {
                out.push(candidate.to_string());
            }
        }
    }
    out
}

pub fn extract_urls_from_dropped_file(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|content| extract_urls_from_text(&content))
        .unwrap_or_default()
}

pub fn open_url(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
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
    for i in 0..l.len().max(c.len()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("2.1.0", "2.0.0"));
        assert!(is_newer_version("2.0.1", "2.0.0"));
        assert!(is_newer_version("10.0.0", "2.9.9"));
        assert!(!is_newer_version("2.0.0", "2.0.0"));
        assert!(!is_newer_version("1.9.9", "2.0.0"));
    }

    #[test]
    fn test_clean_error_extracts_error_line() {
        let raw = "WARNING: something\nERROR: Video unavailable\n";
        assert_eq!(clean_error(raw), "Video unavailable");
        assert_eq!(clean_error("WARNING: only warning"), "");
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(0.0), "");
        assert_eq!(format_duration(65.0), "1:05");
        assert_eq!(format_duration(3661.0), "1:01:01");
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512.0), "512.0 B");
        assert_eq!(format_bytes(1024.0), "1.0 KB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 2.5), "2.5 MB");
    }

    #[test]
    fn test_history_crash_recovery_marks_active_as_paused() {
        let tmp = std::env::temp_dir().join(format!("monodrop_hist_{}.json", Uuid::new_v4()));
        let sample = vec![DownloadJob {
            id: "abc123".into(),
            url: "https://example.com/video".into(),
            title: "Test".into(),
            platform: "Web".into(),
            is_audio: false,
            video_no_audio: false,
            quality: "1080".into(),
            format: "mp4".into(),
            audio_quality: "0".into(),
            output_dir: ".".into(),
            cookies_browser: "none".into(),
            cookies_file: String::new(),
            allow_playlist: false,
            embed_subs: false,
            rate_limit: "unlimited".into(),
            concurrent_fragments: 4,
            retries: "5".into(),
            proxy: String::new(),
            embed_metadata: true,
            status: JobStatus::Downloading,
            progress: 0.42,
            speed: "2.1MiB/s".into(),
            eta: "00:10".into(),
            size: "10MiB".into(),
            file_path: String::new(),
            error: String::new(),
        }];
        save_history_to(&tmp, &sample);
        let reloaded = load_history_from(&tmp);
        let _ = fs::remove_file(&tmp);
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].status, JobStatus::Paused);
        assert_eq!(reloaded[0].progress, 0.42);
    }

    #[test]
    fn test_extract_urls_from_text_and_shortcut() {
        let txt = "  https://youtu.be/abc  \nnot a url\nURL=https://www.tiktok.com/@a/video/1\nhttps://youtu.be/abc\n";
        let urls = extract_urls_from_text(txt);
        assert_eq!(
            urls,
            vec![
                "https://youtu.be/abc".to_string(),
                "https://www.tiktok.com/@a/video/1".to_string()
            ]
        );
    }

    #[test]
    fn test_twitter_status_id_and_direct_gif_detection() {
        assert_eq!(
            extract_twitter_status_id("https://x.com/user/status/1890123456789012345?s=20"),
            Some("1890123456789012345".to_string())
        );
        assert_eq!(
            extract_twitter_status_id("https://twitter.com/i/status/1234567890123"),
            Some("1234567890123".to_string())
        );
        assert_eq!(extract_twitter_status_id("https://youtu.be/abc123"), None);
        assert!(is_direct_gif_url(
            "https://media.tenor.com/abc/demo.gif?itemid=1"
        ));
        assert!(!is_direct_gif_url("https://example.com/video.mp4"));
    }

    #[test]
    fn test_is_retryable_error() {
        assert!(is_retryable_error(
            "ERROR: unable to download video data: HTTP Error 403: Forbidden"
        ));
        assert!(is_retryable_error("ERROR: Unable to extract nsig function"));
        assert!(is_retryable_error("ERROR: Read timed out"));
        assert!(!is_retryable_error(
            "ERROR: Private video. Sign in if you've been granted access"
        ));
        assert!(!is_retryable_error("ERROR: Video unavailable"));
        assert!(!is_retryable_error(
            "ERROR: Unsupported URL: https://example.com"
        ));
        assert!(!is_retryable_error(
            "ERROR: Could not copy Chrome cookie database"
        ));
    }

    #[test]
    fn test_url_and_proxy_validation() {
        assert!(is_valid_http_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(!is_valid_http_url("--exec calc.exe"));
        assert!(!is_valid_http_url("ftp://example.com/file"));
        assert!(is_valid_proxy_url(""));
        assert!(is_valid_proxy_url("socks5://127.0.0.1:1080"));
        assert!(!is_valid_proxy_url("--malicious-flag"));
    }

    #[test]
    fn test_build_ytdlp_args_security_and_modes() {
        let job = DownloadJob {
            id: "j1".into(),
            url: "https://example.com/v".into(),
            title: "T".into(),
            platform: "Web".into(),
            is_audio: false,
            video_no_audio: true,
            quality: "1080".into(),
            format: "mp4".into(),
            audio_quality: "0".into(),
            output_dir: "out".into(),
            cookies_browser: "chrome".into(),
            cookies_file: "C:\\cookies.txt".into(),
            allow_playlist: false,
            embed_subs: false,
            rate_limit: "2M".into(),
            concurrent_fragments: 4,
            retries: "5".into(),
            proxy: "http://127.0.0.1:8080".into(),
            embed_metadata: true,
            status: JobStatus::Queued,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            size: String::new(),
            file_path: String::new(),
            error: String::new(),
        };
        let args = build_ytdlp_args(&job, Path::new("bin"), true);
        // cookies.txt tiene prioridad sobre cookies_browser
        assert!(args.contains(&"--cookies".to_string()));
        assert!(!args.contains(&"--cookies-from-browser".to_string()));
        // modo mute usa remux sin audio
        assert!(args.contains(&"VideoRemuxer+ffmpeg_o:-an".to_string()));
        // reintento 403 incluye --rm-cache-dir
        assert!(args.contains(&"--rm-cache-dir".to_string()));
        // siempre incluye separador -- justo antes de la URL
        let len = args.len();
        assert_eq!(args[len - 2], "--");
        assert_eq!(args[len - 1], "https://example.com/v");

        // modo GIF usa recode-video gif sin metadata ni subtítulos
        let mut gif_job = job.clone();
        gif_job.format = "gif".into();
        gif_job.video_no_audio = false;
        gif_job.embed_subs = true;
        let gif_args = build_ytdlp_args(&gif_job, Path::new("bin"), false);
        assert!(gif_args.contains(&"--recode-video".to_string()));
        assert!(gif_args.contains(&"gif".to_string()));
        assert!(!gif_args.contains(&"--embed-subs".to_string()));
    }
}

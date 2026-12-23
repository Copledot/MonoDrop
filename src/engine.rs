use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::Notify,
};
use uuid::Uuid;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "Copledot/MonoDrop";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Downloading,
    Processing,
    Completed,
    Cancelled,
    Error,
}

#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub id: String,
    pub title: String,
    pub platform: String,
    pub is_audio: bool,
    pub quality: String,
    pub format: String,
    pub output_dir: String,
    pub status: JobStatus,
    pub progress: f32,
    pub speed: String,
    pub eta: String,
    pub size: String,
    pub file_path: String,
    pub error: String,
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

pub struct SharedCore {
    pub exe_bin_dir: PathBuf,
    pub user_bin_dir: PathBuf,
    pub default_download_dir: PathBuf,
    pub jobs: Mutex<Vec<DownloadJob>>,
    pub job_cancels: Mutex<HashMap<String, Arc<Notify>>>,
    pub cancelled_ids: Mutex<HashMap<String, bool>>,
    pub setup: Mutex<SetupState>,
    pub update: Mutex<UpdateInfo>,
    pub inspecting: Mutex<bool>,
    pub inspect_result: Mutex<Option<Result<MediaInfo, String>>>,
}

impl SharedCore {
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

        Arc::new(Self {
            exe_bin_dir,
            user_bin_dir,
            default_download_dir,
            jobs: Mutex::new(Vec::new()),
            job_cancels: Mutex::new(HashMap::new()),
            cancelled_ids: Mutex::new(HashMap::new()),
            setup: Mutex::new(SetupState::default()),
            update: Mutex::new(UpdateInfo::default()),
            inspecting: Mutex::new(false),
            inspect_result: Mutex::new(None),
        })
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

pub async fn run_setup_tools(core: Arc<SharedCore>, force_update_ytdlp: bool) {
    {
        let mut s = core.setup.lock().unwrap();
        if s.running {
            return;
        }
        s.running = true;
        s.progress = 0.08;
        s.error = None;
        s.message = "Preparando motores...".into();
    }

    let result: Result<(), String> = async {
        let client = reqwest::Client::builder()
            .user_agent(format!("MonoDrop/{APP_VERSION}"))
            .build()
            .map_err(|e| e.to_string())?;

        fs::create_dir_all(&core.user_bin_dir).map_err(|e| e.to_string())?;

        if core.ytdlp_path().is_none() || force_update_ytdlp {
            {
                let mut s = core.setup.lock().unwrap();
                s.message = "Descargando yt-dlp...".into();
                s.progress = 0.25;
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

            let target = core.user_bin_dir.join("yt-dlp.exe");
            let tmp = core.user_bin_dir.join("yt-dlp.exe.tmp");
            fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        }

        if core.ffmpeg_path().is_none() {
            {
                let mut s = core.setup.lock().unwrap();
                s.message = "Descargando FFmpeg...".into();
                s.progress = 0.55;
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
                let mut s = core.setup.lock().unwrap();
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

    let mut s = core.setup.lock().unwrap();
    s.running = false;
    match result {
        Ok(()) => {
            s.progress = 1.0;
            s.message = "Motores listos.".into();
            s.error = None;
        }
        Err(e) => {
            s.error = Some(e);
        }
    }
}

pub async fn inspect_url_task(
    core: Arc<SharedCore>,
    url: String,
    cookies_browser: String,
    allow_playlist: bool,
) {
    *core.inspecting.lock().unwrap() = true;
    let res = inspect_url_inner(&core, &url, &cookies_browser, allow_playlist).await;
    *core.inspect_result.lock().unwrap() = Some(res);
    *core.inspecting.lock().unwrap() = false;
}

async fn inspect_url_inner(
    core: &SharedCore,
    url: &str,
    cookies_browser: &str,
    allow_playlist: bool,
) -> Result<MediaInfo, String> {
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
    if !cookies_browser.is_empty() && cookies_browser != "none" {
        args.push("--cookies-from-browser".into());
        args.push(cookies_browser.to_string());
    }
    args.push(url.to_string());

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

    // Descargar y decodificar miniatura (opcional, no bloquea si falla)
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
    pub quality: String,
    pub format: String,
    pub audio_quality: String,
    pub output_dir: String,
    pub cookies_browser: String,
    pub allow_playlist: bool,
    pub embed_subs: bool,
}

pub fn enqueue_download(
    rt: &tokio::runtime::Handle,
    core: Arc<SharedCore>,
    params: DownloadParams,
) {
    let id = Uuid::new_v4().simple().to_string()[..10].to_string();
    let job = DownloadJob {
        id: id.clone(),
        title: if params.title.trim().is_empty() {
            params.url.clone()
        } else {
            params.title.clone()
        },
        platform: params.platform.clone(),
        is_audio: params.is_audio,
        quality: params.quality.clone(),
        format: params.format.clone(),
        output_dir: params.output_dir.clone(),
        status: JobStatus::Queued,
        progress: 0.0,
        speed: String::new(),
        eta: String::new(),
        size: String::new(),
        file_path: String::new(),
        error: String::new(),
    };

    core.jobs.lock().unwrap().insert(0, job);

    rt.spawn(async move {
        execute_download(core, id, params).await;
    });
}

async fn execute_download(core: Arc<SharedCore>, job_id: String, params: DownloadParams) {
    let Some(ytdlp) = core.ytdlp_path() else {
        update_job(&core, &job_id, |j| {
            j.status = JobStatus::Error;
            j.error = "yt-dlp no esta instalado.".into();
        });
        return;
    };

    let _ = fs::create_dir_all(&params.output_dir);
    update_job(&core, &job_id, |j| j.status = JobStatus::Downloading);

    let output_template = PathBuf::from(&params.output_dir)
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
        core.ffmpeg_dir().to_string_lossy().to_string(),
        "-o".to_string(),
        output_template,
    ];

    if params.allow_playlist {
        args.push("--yes-playlist".into());
    } else {
        args.push("--no-playlist".into());
    }

    if !params.cookies_browser.is_empty() && params.cookies_browser != "none" {
        args.push("--cookies-from-browser".into());
        args.push(params.cookies_browser.clone());
    }

    if params.is_audio {
        let fmt = params.format.as_str();
        args.extend([
            "-x".into(),
            "--audio-format".into(),
            fmt.into(),
            "--audio-quality".into(),
            params.audio_quality.clone(),
            "--add-metadata".into(),
        ]);
        if matches!(fmt, "mp3" | "m4a" | "flac" | "opus") {
            args.push("--embed-thumbnail".into());
        }
    } else {
        let container = params.format.as_str();
        let format_expr = if let Ok(max_h) = params.quality.parse::<u32>() {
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

        if params.embed_subs {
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
        params.url.clone(),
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
            update_job(&core, &job_id, |j| {
                j.status = JobStatus::Error;
                j.error = format!("Error iniciando yt-dlp: {e}");
            });
            return;
        }
    };

    let cancel_notify = Arc::new(Notify::new());
    core.job_cancels
        .lock()
        .unwrap()
        .insert(job_id.clone(), cancel_notify.clone());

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

    let core_out = core.clone();
    let jid_out = job_id.clone();
    let out_task = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(raw)) = lines.next_line().await {
                let line = raw.trim();
                if let Some(path) = line.strip_prefix("FINAL_FILE:") {
                    update_job(&core_out, &jid_out, |j| j.file_path = path.trim().to_string());
                    continue;
                }
                if let Some(caps) = progress_re.captures(line) {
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
                {
                    update_job(&core_out, &jid_out, |j| {
                        j.status = JobStatus::Processing;
                        j.progress = 0.99;
                    });
                }
                if let Some(caps) = dest_re.captures(line) {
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
        _ = cancel_notify.notified() => {
            let _ = child.kill().await;
            child.wait().await
        }
    };
    let _ = out_task.await;
    let stderr_text = err_task.await.unwrap_or_default();

    core.job_cancels.lock().unwrap().remove(&job_id);
    let was_cancelled = core
        .cancelled_ids
        .lock()
        .unwrap()
        .remove(&job_id)
        .unwrap_or(false);

    update_job(&core, &job_id, |j| {
        if was_cancelled {
            j.status = JobStatus::Cancelled;
        } else if status.map(|s| s.success()).unwrap_or(false) {
            j.status = JobStatus::Completed;
            j.progress = 1.0;
            j.speed.clear();
            j.eta = "00:00".into();
        } else {
            j.status = JobStatus::Error;
            let cleaned = clean_error(&stderr_text);
            j.error = if cleaned.is_empty() {
                "La descarga fallo.".into()
            } else {
                cleaned
            };
        }
    });
}

fn update_job<F: FnOnce(&mut DownloadJob)>(core: &SharedCore, id: &str, f: F) {
    let mut jobs = core.jobs.lock().unwrap();
    if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
        f(j);
    }
}

pub fn cancel_job(core: &SharedCore, id: &str) {
    core.cancelled_ids
        .lock()
        .unwrap()
        .insert(id.to_string(), true);
    update_job(core, id, |j| j.status = JobStatus::Cancelled);
    if let Some(notify) = core.job_cancels.lock().unwrap().get(id).cloned() {
        notify.notify_one();
    }
}

pub fn clear_finished_jobs(core: &SharedCore) {
    let mut jobs = core.jobs.lock().unwrap();
    jobs.retain(|j| {
        matches!(
            j.status,
            JobStatus::Queued | JobStatus::Downloading | JobStatus::Processing
        )
    });
}

pub async fn check_github_update(core: Arc<SharedCore>) {
    {
        let mut u = core.update.lock().unwrap();
        if u.checking {
            return;
        }
        u.checking = true;
        u.error = None;
    }

    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let res: Result<UpdateInfo, String> = async {
        let client = reqwest::Client::builder()
            .user_agent(format!("MonoDrop/{APP_VERSION}"))
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .map_err(|e| e.to_string())?;

        let resp = client.get(&api_url).send().await.map_err(|e| e.to_string())?;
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

    let mut u = core.update.lock().unwrap();
    match res {
        Ok(info) => *u = info,
        Err(e) => {
            u.checking = false;
            u.checked = true;
            u.error = Some(e);
        }
    }
}

pub fn open_in_explorer(path: &str, fallback_dir: &Path) {
    let target = if path.trim().is_empty() {
        fallback_dir.to_path_buf()
    } else {
        PathBuf::from(path.trim())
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
                let _ = fs::create_dir_all(fallback_dir);
                fallback_dir.to_path_buf()
            };
            let _ = std::process::Command::new("explorer.exe")
                .arg(dir)
                .spawn();
        }
    }
}

pub fn open_url(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(url)
            .spawn();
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

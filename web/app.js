const state = {
  mode: "video",
  ready: false,
  inspected: null,
  lastInspectedUrl: "",
  defaultDir: "",
  lastJobCount: 0,
  lastJobsJson: ""
};

const els = {
  engineBadge: document.getElementById("engineBadge"),
  engineBadgeText: document.getElementById("engineBadgeText"),
  setupBanner: document.getElementById("setupBanner"),
  setupMessage: document.getElementById("setupMessage"),
  setupProgressWrap: document.getElementById("setupProgressWrap"),
  setupProgressBar: document.getElementById("setupProgressBar"),
  btnInstallEngines: document.getElementById("btnInstallEngines"),
  btnUpdateEngines: document.getElementById("btnUpdateEngines"),
  btnOpenDownloads: document.getElementById("btnOpenDownloads"),
  btnUpdateBadge: document.getElementById("btnUpdateBadge"),
  btnAbout: document.getElementById("btnAbout"),
  aboutModal: document.getElementById("aboutModal"),
  btnCloseAbout: document.getElementById("btnCloseAbout"),
  aboutVersion: document.getElementById("aboutVersion"),
  aboutDesc: document.getElementById("aboutDesc"),
  aboutStack: document.getElementById("aboutStack"),
  aboutRepo: document.getElementById("aboutRepo"),
  btnCheckUpdate: document.getElementById("btnCheckUpdate"),
  updateStatusText: document.getElementById("updateStatusText"),
  updateNotes: document.getElementById("updateNotes"),
  btnInstallUpdate: document.getElementById("btnInstallUpdate"),
  btnOpenReleases: document.getElementById("btnOpenReleases"),
  btnTheme: document.getElementById("btnTheme"),
  themeIconSun: document.getElementById("themeIconSun"),
  themeIconMoon: document.getElementById("themeIconMoon"),
  btnShutdown: document.getElementById("btnShutdown"),

  urlInput: document.getElementById("urlInput"),
  btnPaste: document.getElementById("btnPaste"),
  btnInspect: document.getElementById("btnInspect"),
  inspectSpinner: document.getElementById("inspectSpinner"),
  inspectBtnText: document.getElementById("inspectBtnText"),
  inspectError: document.getElementById("inspectError"),

  previewCard: document.getElementById("previewCard"),
  previewThumb: document.getElementById("previewThumb"),
  previewDuration: document.getElementById("previewDuration"),
  previewPlatform: document.getElementById("previewPlatform"),
  previewPlaylistBadge: document.getElementById("previewPlaylistBadge"),
  previewTitle: document.getElementById("previewTitle"),
  previewUploader: document.getElementById("previewUploader"),

  segmented: document.querySelector(".ed-segmented"),
  modeVideo: document.getElementById("modeVideo"),
  modeAudio: document.getElementById("modeAudio"),
  videoOptions: document.getElementById("videoOptions"),
  audioOptions: document.getElementById("audioOptions"),
  videoQuality: document.getElementById("videoQuality"),
  videoFormat: document.getElementById("videoFormat"),
  audioFormat: document.getElementById("audioFormat"),
  audioQuality: document.getElementById("audioQuality"),
  subsCheckWrap: document.getElementById("subsCheckWrap"),

  outputDir: document.getElementById("outputDir"),
  btnPickFolder: document.getElementById("btnPickFolder"),
  cookiesBrowser: document.getElementById("cookiesBrowser"),
  chkPlaylist: document.getElementById("chkPlaylist"),
  chkSubs: document.getElementById("chkSubs"),
  btnDownload: document.getElementById("btnDownload"),
  btnDownloadText: document.getElementById("btnDownloadText"),

  queueCount: document.getElementById("queueCount"),
  jobsList: document.getElementById("jobsList"),
  btnClearHistory: document.getElementById("btnClearHistory"),
  toast: document.getElementById("toast"),
  toastText: document.getElementById("toastText")
};

// Modo Oscuro / Claro Editorial
function applyTheme(theme) {
  document.documentElement.setAttribute("data-theme", theme);
  localStorage.setItem("omnidl_theme", theme);
  els.themeIconSun.classList.toggle("hidden", theme === "light");
  els.themeIconMoon.classList.toggle("hidden", theme === "dark");
}

applyTheme(localStorage.getItem("omnidl_theme") || "dark");
els.btnTheme.addEventListener("click", () => {
  const next = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
  applyTheme(next);
});

function showToast(msg) {
  els.toastText.textContent = msg;
  els.toast.classList.remove("hidden");
  els.toast.style.animation = "none";
  void els.toast.offsetWidth;
  els.toast.style.animation = "";
  clearTimeout(showToast._timer);
  showToast._timer = setTimeout(() => els.toast.classList.add("hidden"), 2600);
}

async function api(path, method = "GET", body = null) {
  const opts = { method, headers: {} };
  if (body !== null) {
    opts.headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(body);
  }
  const res = await fetch(path, opts);
  return await res.json();
}

function setMode(mode) {
  state.mode = mode;
  els.segmented.setAttribute("data-active", mode);
  els.modeVideo.classList.toggle("active", mode === "video");
  els.modeAudio.classList.toggle("active", mode === "audio");
  els.videoOptions.classList.toggle("hidden", mode !== "video");
  els.audioOptions.classList.toggle("hidden", mode !== "audio");
  els.subsCheckWrap.classList.toggle("hidden", mode !== "video");
}

els.modeVideo.addEventListener("click", () => setMode("video"));
els.modeAudio.addEventListener("click", () => setMode("audio"));

els.btnPaste.addEventListener("click", async () => {
  try {
    const text = await navigator.clipboard.readText();
    if (text) {
      els.urlInput.value = text.trim();
      inspectCurrentUrl();
    }
  } catch {
    showToast("Usa Ctrl+V para pegar");
  }
});

els.urlInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    inspectCurrentUrl();
  }
});

els.urlInput.addEventListener("paste", () => {
  setTimeout(() => {
    const val = els.urlInput.value.trim();
    if (val.startsWith("http://") || val.startsWith("https://")) {
      inspectCurrentUrl();
    }
  }, 80);
});

els.btnInspect.addEventListener("click", inspectCurrentUrl);

async function inspectCurrentUrl() {
  const url = els.urlInput.value.trim();
  if (!url) {
    showInspectError("Pega primero un enlace valido.");
    return;
  }

  hideInspectError();
  els.btnInspect.disabled = true;
  els.inspectSpinner.classList.remove("hidden");
  els.inspectBtnText.textContent = "Analizando";

  try {
    const res = await api("/api/inspect", "POST", {
      url,
      cookiesBrowser: els.cookiesBrowser.value,
      allowPlaylist: els.chkPlaylist.checked
    });

    if (!res.ok) {
      showInspectError(res.error || "No se pudo analizar la URL.");
      els.previewCard.classList.add("hidden");
      state.inspected = null;
      return;
    }

    const info = res.info;
    state.inspected = info;
    state.lastInspectedUrl = url;

    els.previewTitle.textContent = info.title || url;
    els.previewUploader.textContent = info.uploader || "";
    els.previewPlatform.textContent = info.platform || "WEB";

    if (info.thumbnail) {
      els.previewThumb.src = info.thumbnail;
    } else {
      els.previewThumb.removeAttribute("src");
    }

    if (info.durationText) {
      els.previewDuration.textContent = info.durationText;
      els.previewDuration.classList.remove("hidden");
    } else {
      els.previewDuration.classList.add("hidden");
    }

    if (info.isPlaylist) {
      els.previewPlaylistBadge.textContent = `PLAYLIST (${info.playlistCount || "?"})`;
      els.previewPlaylistBadge.classList.remove("hidden");
    } else {
      els.previewPlaylistBadge.classList.add("hidden");
    }

    populateQualities(info.qualities || []);
    els.previewCard.classList.remove("hidden");
  } catch {
    showInspectError("Error de conexion con el servidor local.");
  } finally {
    els.btnInspect.disabled = false;
    els.inspectSpinner.classList.add("hidden");
    els.inspectBtnText.textContent = "Analizar";
  }
}

function populateQualities(qualities) {
  els.videoQuality.innerHTML = "";
  const bestOpt = document.createElement("option");
  bestOpt.value = "best";
  bestOpt.textContent = "Mejor disponible";
  els.videoQuality.appendChild(bestOpt);

  if (qualities.length > 0) {
    for (const q of qualities) {
      const opt = document.createElement("option");
      opt.value = q.value;
      opt.textContent = q.sizeText ? `${q.label} (~${q.sizeText})` : q.label;
      els.videoQuality.appendChild(opt);
    }
  } else {
    const defaults = [
      ["2160", "2160p (4K UHD)"],
      ["1440", "1440p (2K QHD)"],
      ["1080", "1080p (Full HD)"],
      ["720", "720p (HD)"],
      ["480", "480p (SD)"],
      ["360", "360p (Baja)"]
    ];
    for (const [val, label] of defaults) {
      const opt = document.createElement("option");
      opt.value = val;
      opt.textContent = label;
      els.videoQuality.appendChild(opt);
    }
  }
}

function showInspectError(msg) {
  els.inspectError.textContent = msg;
  els.inspectError.classList.remove("hidden");
}

function hideInspectError() {
  els.inspectError.classList.add("hidden");
}

els.btnPickFolder.addEventListener("click", async () => {
  const res = await api("/api/pick-folder", "POST", { current: els.outputDir.value });
  if (res.ok && res.path) {
    els.outputDir.value = res.path;
    localStorage.setItem("omnidl_output_dir", res.path);
    showToast("Carpeta actualizada");
  }
});

els.btnOpenDownloads.addEventListener("click", async () => {
  await api("/api/open-folder", "POST", { path: els.outputDir.value || state.defaultDir });
});

els.btnShutdown.addEventListener("click", async () => {
  try { await api("/api/shutdown", "POST"); } catch { }
});

els.btnInstallEngines.addEventListener("click", async () => {
  els.btnInstallEngines.disabled = true;
  await api("/api/setup", "POST");
  showToast("Instalando motores");
  pollStatus();
});

els.btnUpdateEngines.addEventListener("click", async () => {
  els.btnUpdateEngines.disabled = true;
  await api("/api/update-ytdlp", "POST");
  showToast("Actualizando yt-dlp");
  pollStatus();
});

els.btnDownload.addEventListener("click", async () => {
  const url = els.urlInput.value.trim();
  if (!url) {
    showInspectError("Ingresa un enlace antes de descargar.");
    return;
  }
  hideInspectError();

  const useInspected = state.inspected && state.lastInspectedUrl === url;
  const payload = {
    url,
    mode: state.mode,
    quality: state.mode === "video" ? els.videoQuality.value : "best",
    format: state.mode === "video" ? els.videoFormat.value : els.audioFormat.value,
    audioQuality: els.audioQuality.value,
    outputDir: els.outputDir.value,
    cookiesBrowser: els.cookiesBrowser.value,
    allowPlaylist: els.chkPlaylist.checked,
    embedSubs: els.chkSubs.checked,
    title: useInspected ? state.inspected.title : url,
    thumbnail: useInspected ? state.inspected.thumbnail : "",
    platform: useInspected ? state.inspected.platform : ""
  };

  els.btnDownload.disabled = true;
  try {
    const res = await api("/api/download", "POST", payload);
    if (!res.ok) {
      showInspectError(res.error || "No se pudo iniciar la descarga.");
    } else {
      els.btnDownload.classList.add("confirmed");
      els.btnDownloadText.textContent = "AGREGADO A LA COLA";
      setTimeout(() => {
        els.btnDownload.classList.remove("confirmed");
        els.btnDownloadText.textContent = "DESCARGAR AHORA";
      }, 1100);
      showToast("Descarga iniciada");
      pollJobs();
    }
  } catch {
    showInspectError("Error de comunicacion con el servidor local.");
  } finally {
    els.btnDownload.disabled = false;
  }
});

els.btnClearHistory.addEventListener("click", async () => {
  await api("/api/jobs/clear", "POST");
  state.lastJobsJson = "";
  pollJobs();
});

function escapeHtml(str) {
  return String(str || "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function renderJobs(jobs) {
  const snapshot = JSON.stringify(jobs);
  if (snapshot === state.lastJobsJson) return;
  state.lastJobsJson = snapshot;

  const count = jobs ? jobs.length : 0;
  els.queueCount.textContent = String(count).padStart(2, "0");
  if (count !== state.lastJobCount) {
    state.lastJobCount = count;
    els.queueCount.classList.add("pop");
    setTimeout(() => els.queueCount.classList.remove("pop"), 260);
  }

  if (!jobs || jobs.length === 0) {
    els.jobsList.innerHTML = `
      <div class="ed-empty">
        <div class="ed-empty-icon" aria-hidden="true">↓</div>
        <p>SIN DESCARGAS ACTIVAS</p>
        <span>Pega un enlace a la izquierda y pulsa Descargar.</span>
      </div>`;
    return;
  }

  els.jobsList.innerHTML = jobs.map((job) => {
    const pct = Math.max(0, Math.min(100, Number(job.Progress || 0)));
    const isAudio = job.Mode === "audio";
    const modeLabel = isAudio
      ? `AUDIO · ${(job.Format || "mp3").toUpperCase()}`
      : `${job.Quality === "best" ? "MEJOR" : job.Quality + "P"} · ${(job.Format || "mp4").toUpperCase()}`;

    let statusText = "EN COLA";
    let barClass = "active";
    if (job.Status === "downloading") statusText = `${pct.toFixed(1)}%`;
    else if (job.Status === "processing") statusText = "FFMPEG...";
    else if (job.Status === "completed") { statusText = "COMPLETADO"; barClass = "done"; }
    else if (job.Status === "cancelled") { statusText = "CANCELADO"; barClass = "error"; }
    else if (job.Status === "error") { statusText = "ERROR"; barClass = "error"; }

    const stats = [job.Size, job.Speed, job.Eta ? `ETA ${job.Eta}` : ""].filter(Boolean).join(" · ");
    const active = job.Status === "downloading" || job.Status === "processing" || job.Status === "queued";

    return `
      <div class="ed-job">
        <div class="ed-job-title" title="${escapeHtml(job.Title)}">${escapeHtml(job.Title)}</div>
        <div class="ed-job-tags">
          <span class="ed-tag ed-tag-solid">${escapeHtml(modeLabel)}</span>
          ${job.Platform ? `<span class="ed-tag">${escapeHtml(job.Platform)}</span>` : ""}
        </div>
        <div class="ed-track">
          <div class="ed-fill ${barClass}" style="width: ${job.Status === "completed" ? 100 : pct}%"></div>
        </div>
        <div class="ed-job-meta">
          <span>${escapeHtml(statusText)}</span>
          <span>${escapeHtml(stats)}</span>
        </div>
        ${job.Error ? `<div class="ed-job-error">${escapeHtml(job.Error)}</div>` : ""}
        <div class="ed-job-actions">
          ${active ? `<button class="ed-btn ed-btn-secondary ed-btn-sm" onclick="cancelJob('${job.Id}')">Cancelar</button>` : ""}
          ${job.Status === "completed" ? `<button class="ed-btn ed-btn-primary ed-btn-sm" onclick="openJobFile('${encodeURIComponent(job.FilePath || job.OutputDir)}')">Ver archivo</button>` : ""}
        </div>
      </div>
    `;
  }).join("");
}

window.cancelJob = async (id) => {
  await api("/api/jobs/cancel", "POST", { id });
  pollJobs();
};

window.openJobFile = async (encodedPath) => {
  const path = decodeURIComponent(encodedPath);
  await api("/api/open-folder", "POST", { path });
};

async function pollStatus() {
  try {
    const res = await api("/api/status");
    if (!res.ok) return;

    state.ready = res.ready;
    state.defaultDir = res.defaultDownloadDir;
    if (!els.outputDir.value) {
      els.outputDir.value = localStorage.getItem("omnidl_output_dir") || res.defaultDownloadDir;
    }

    if (res.ready && !res.setup.running) {
      els.engineBadge.className = "ed-status ready";
      els.engineBadgeText.textContent = "MOTORES LISTOS";
      els.setupBanner.classList.add("hidden");
      els.btnUpdateEngines.disabled = false;
    } else if (res.setup.running) {
      els.engineBadge.className = "ed-status checking";
      els.engineBadgeText.textContent = "INSTALANDO...";
      els.setupBanner.classList.remove("hidden");
      els.setupMessage.textContent = res.setup.message || "Descargando componentes...";
      els.setupProgressWrap.classList.remove("hidden");
      els.setupProgressBar.style.width = `${res.setup.progress || 10}%`;
      els.btnInstallEngines.disabled = true;
      setTimeout(pollStatus, 900);
    } else {
      els.engineBadge.className = "ed-status missing";
      els.engineBadgeText.textContent = "FALTAN MOTORES";
      els.setupBanner.classList.remove("hidden");
      els.btnInstallEngines.disabled = false;
      els.btnUpdateEngines.disabled = false;
      if (res.setup.status === "error") {
        els.setupMessage.textContent = res.setup.message;
      }
    }
  } catch {
    els.engineBadge.className = "ed-status missing";
    els.engineBadgeText.textContent = "SIN CONEXION";
  }
}

async function pollJobs() {
  try {
    const res = await api("/api/jobs");
    if (res.ok) renderJobs(res.jobs);
  } catch { }
}

pollStatus();
pollJobs();
setInterval(pollJobs, 900);

// Acerca de y sistema de actualizaciones
let latestUpdateInfo = null;

async function loadAbout() {
  try {
    const res = await api("/api/about");
    if (!res.ok) return;
    els.aboutVersion.textContent = `VERSION ${res.version}`;
    els.aboutDesc.textContent = res.description;
    els.aboutStack.textContent = res.stack;
    els.aboutRepo.textContent = res.repoConfigured ? res.repo : "Pendiente de configurar";
    if (res.releasesUrl) {
      els.btnOpenReleases.dataset.url = res.releasesUrl;
      els.btnOpenReleases.classList.remove("hidden");
    }
  } catch { }
}

async function checkForUpdates(silent = false) {
  if (!silent) {
    els.btnCheckUpdate.disabled = true;
    els.btnCheckUpdate.textContent = "Buscando...";
    els.updateStatusText.textContent = "Consultando GitHub Releases...";
  }
  try {
    const res = await api("/api/check-update", "POST");
    if (!res.ok) {
      if (!silent) els.updateStatusText.textContent = res.error || "No se pudo comprobar actualizaciones.";
      return;
    }

    if (!res.configured) {
      if (!silent) els.updateStatusText.textContent = res.message;
      return;
    }

    latestUpdateInfo = res;
    if (res.updateAvailable) {
      els.btnUpdateBadge.classList.remove("hidden");
      els.btnUpdateBadge.textContent = `ACTUALIZAR v${res.latestVersion}`;
      els.updateStatusText.textContent = `Nueva version disponible: v${res.latestVersion} (actual: v${res.currentVersion}).`;
      if (res.releaseNotes) {
        els.updateNotes.textContent = res.releaseNotes;
        els.updateNotes.classList.remove("hidden");
      }
      if (res.installerUrl) {
        els.btnInstallUpdate.classList.remove("hidden");
      }
      if (res.releaseUrl) {
        els.btnOpenReleases.dataset.url = res.releaseUrl;
        els.btnOpenReleases.classList.remove("hidden");
      }
    } else {
      els.btnUpdateBadge.classList.add("hidden");
      els.btnInstallUpdate.classList.add("hidden");
      els.updateNotes.classList.add("hidden");
      if (!silent) {
        els.updateStatusText.textContent = `Ya tienes la ultima version instalada (v${res.currentVersion}).`;
      }
    }
  } catch {
    if (!silent) els.updateStatusText.textContent = "Error de red al comprobar actualizaciones.";
  } finally {
    if (!silent) {
      els.btnCheckUpdate.disabled = false;
      els.btnCheckUpdate.textContent = "Buscar ahora";
    }
  }
}

function openAboutModal() {
  loadAbout();
  els.aboutModal.classList.remove("hidden");
}

function closeAboutModal() {
  els.aboutModal.classList.add("hidden");
}

els.btnAbout.addEventListener("click", openAboutModal);
els.btnUpdateBadge.addEventListener("click", openAboutModal);
els.btnCloseAbout.addEventListener("click", closeAboutModal);
els.aboutModal.addEventListener("click", (e) => {
  if (e.target === els.aboutModal) closeAboutModal();
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !els.aboutModal.classList.contains("hidden")) closeAboutModal();
});

els.btnCheckUpdate.addEventListener("click", () => checkForUpdates(false));

els.btnOpenReleases.addEventListener("click", async () => {
  const url = els.btnOpenReleases.dataset.url;
  if (url) await api("/api/open-url", "POST", { url });
});

els.btnInstallUpdate.addEventListener("click", async () => {
  if (!latestUpdateInfo || !latestUpdateInfo.installerUrl) return;
  els.btnInstallUpdate.disabled = true;
  els.btnInstallUpdate.textContent = "Descargando instalador...";
  try {
    const res = await api("/api/install-update", "POST", {
      installerUrl: latestUpdateInfo.installerUrl
    });
    if (!res.ok) {
      els.updateStatusText.textContent = res.error || "No se pudo instalar la actualizacion.";
      els.btnInstallUpdate.disabled = false;
      els.btnInstallUpdate.textContent = "Descargar e instalar actualizacion";
    } else {
      els.updateStatusText.textContent = "Ejecutando el instalador de la nueva version...";
    }
  } catch {
    els.updateStatusText.textContent = "Error al descargar la actualizacion.";
    els.btnInstallUpdate.disabled = false;
    els.btnInstallUpdate.textContent = "Descargar e instalar actualizacion";
  }
});

loadAbout();
setTimeout(() => checkForUpdates(true), 2500);

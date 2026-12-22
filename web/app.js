const state = {
  mode: "video",
  lang: "es",
  ready: false,
  inspected: null,
  lastInspectedUrl: "",
  defaultDir: "",
  lastJobCount: 0,
  lastJobsJson: "",
  aboutData: null,
  lastStatusData: null
};

const els = {
  subTitle: document.querySelector(".ed-sub"),
  engineBadge: document.getElementById("engineBadge"),
  engineBadgeText: document.getElementById("engineBadgeText"),
  setupBanner: document.getElementById("setupBanner"),
  setupTitle: document.querySelector("#setupBanner strong"),
  setupMessage: document.getElementById("setupMessage"),
  setupProgressWrap: document.getElementById("setupProgressWrap"),
  setupProgressBar: document.getElementById("setupProgressBar"),
  btnInstallEngines: document.getElementById("btnInstallEngines"),
  btnUpdateEngines: document.getElementById("btnUpdateEngines"),
  btnOpenDownloads: document.getElementById("btnOpenDownloads"),
  btnUpdateBadge: document.getElementById("btnUpdateBadge"),
  langSelect: document.getElementById("langSelect"),
  btnAbout: document.getElementById("btnAbout"),
  aboutModal: document.getElementById("aboutModal"),
  btnCloseAbout: document.getElementById("btnCloseAbout"),
  aboutVersion: document.getElementById("aboutVersion"),
  aboutDesc: document.getElementById("aboutDesc"),
  aboutLangLabel: document.getElementById("aboutLangLabel"),
  updatesTitle: document.querySelector(".ed-update-head span"),
  btnCheckUpdate: document.getElementById("btnCheckUpdate"),
  updateStatusText: document.getElementById("updateStatusText"),
  updateNotes: document.getElementById("updateNotes"),
  btnInstallUpdate: document.getElementById("btnInstallUpdate"),
  btnOpenReleases: document.getElementById("btnOpenReleases"),
  btnTheme: document.getElementById("btnTheme"),
  themeIconSun: document.getElementById("themeIconSun"),
  themeIconMoon: document.getElementById("themeIconMoon"),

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
  lblVideoQuality: document.querySelector('label[for="videoQuality"]'),
  lblVideoFormat: document.querySelector('label[for="videoFormat"]'),
  lblAudioFormat: document.querySelector('label[for="audioFormat"]'),
  lblAudioQuality: document.querySelector('label[for="audioQuality"]'),
  videoQuality: document.getElementById("videoQuality"),
  videoFormat: document.getElementById("videoFormat"),
  audioFormat: document.getElementById("audioFormat"),
  audioQuality: document.getElementById("audioQuality"),
  subsCheckWrap: document.getElementById("subsCheckWrap"),

  folderLabel: document.querySelector(".ed-folder-label"),
  outputDir: document.getElementById("outputDir"),
  btnPickFolder: document.getElementById("btnPickFolder"),
  advancedSummary: document.querySelector(".ed-advanced summary span"),
  lblCookies: document.querySelector('label[for="cookiesBrowser"]'),
  cookiesBrowser: document.getElementById("cookiesBrowser"),
  chkPlaylist: document.getElementById("chkPlaylist"),
  chkPlaylistText: document.querySelector("#chkPlaylist ~ span:last-child"),
  chkSubs: document.getElementById("chkSubs"),
  chkSubsText: document.querySelector("#chkSubs ~ span:last-child"),
  btnDownload: document.getElementById("btnDownload"),
  btnDownloadText: document.getElementById("btnDownloadText"),

  queueTitle: document.querySelector(".ed-queue-title h2"),
  queueCount: document.getElementById("queueCount"),
  jobsList: document.getElementById("jobsList"),
  btnClearHistory: document.getElementById("btnClearHistory"),
  toast: document.getElementById("toast"),
  toastText: document.getElementById("toastText")
};

function t(key, vars = {}) {
  const dict = (window.MONODROP_I18N && window.MONODROP_I18N[state.lang]) || window.MONODROP_I18N.es;
  let str = dict[key] || window.MONODROP_I18N.es[key] || key;
  for (const [k, v] of Object.entries(vars)) {
    str = str.replace(`{${k}}`, String(v));
  }
  return str;
}

function setOptionText(selectEl, value, text) {
  const opt = selectEl && selectEl.querySelector(`option[value="${value}"]`);
  if (opt) opt.textContent = text;
}

function applyLanguage(lang) {
  const valid = window.MONODROP_I18N && window.MONODROP_I18N[lang] ? lang : "es";
  state.lang = valid;
  localStorage.setItem("monodrop_lang", valid);
  document.documentElement.lang = valid;
  if (els.langSelect) els.langSelect.value = valid;

  els.subTitle.textContent = t("sub");
  els.btnUpdateEngines.title = t("tipUpdateEngine");
  els.btnOpenDownloads.title = t("tipOpenFolder");
  els.btnAbout.title = t("tipAbout");
  els.btnTheme.title = t("tipTheme");
  els.langSelect.title = t("tipLang");

  els.setupTitle.textContent = t("setupTitle");
  if (!state.lastStatusData || !state.lastStatusData.setup.running) {
    els.setupMessage.textContent = t("setupMsg");
  }
  els.btnInstallEngines.textContent = t("installBtn");

  els.urlInput.placeholder = t("urlPlaceholder");
  els.btnPaste.textContent = t("paste");
  if (!els.btnInspect.disabled) els.inspectBtnText.textContent = t("analyze");

  els.modeVideo.textContent = t("modeVideo");
  els.modeAudio.textContent = t("modeAudio");

  els.lblVideoQuality.textContent = t("quality");
  els.lblVideoFormat.textContent = t("format");
  els.lblAudioFormat.textContent = t("audioFormat");
  els.lblAudioQuality.textContent = t("audioBitrate");

  setOptionText(els.videoQuality, "best", t("bestAvailable"));
  setOptionText(els.videoFormat, "mp4", t("optMp4"));
  setOptionText(els.videoFormat, "mkv", t("optMkv"));
  setOptionText(els.videoFormat, "webm", t("optWebm"));

  setOptionText(els.audioFormat, "mp3", t("optMp3"));
  setOptionText(els.audioFormat, "flac", t("optFlac"));
  setOptionText(els.audioFormat, "wav", t("optWav"));
  setOptionText(els.audioFormat, "opus", t("optOpus"));

  setOptionText(els.audioQuality, "0", t("bestOriginal"));
  setOptionText(els.audioQuality, "320K", t("opt320"));
  setOptionText(els.audioQuality, "192K", t("opt192"));
  setOptionText(els.audioQuality, "128K", t("opt128"));

  els.folderLabel.textContent = t("dest");
  els.btnPickFolder.textContent = t("change");
  els.advancedSummary.textContent = t("advanced");
  els.lblCookies.textContent = t("cookiesLabel");
  setOptionText(els.cookiesBrowser, "none", t("noCookies"));
  els.chkPlaylistText.textContent = t("playlistFull");
  els.chkSubsText.textContent = t("subtitles");

  if (!els.btnDownload.classList.contains("confirmed")) {
    els.btnDownloadText.textContent = t("downloadNow");
  }

  els.queueTitle.textContent = t("downloads");
  els.btnClearHistory.textContent = t("clear");

  els.aboutDesc.textContent = t("aboutDesc");
  els.aboutLangLabel.textContent = t("langLabel");
  els.updatesTitle.textContent = t("updatesTitle");
  if (!els.btnCheckUpdate.disabled) els.btnCheckUpdate.textContent = t("checkNow");
  els.btnInstallUpdate.textContent = t("installUpdate");
  els.btnOpenReleases.textContent = t("viewGithub");

  if (state.aboutData) {
    els.aboutVersion.textContent = `${t("versionPrefix")} ${state.aboutData.version}`;
  }

  if (latestUpdateInfo && latestUpdateInfo.updateAvailable) {
    els.btnUpdateBadge.textContent = `${t("updatePill")} v${latestUpdateInfo.latestVersion}`;
    els.updateStatusText.textContent = t("updateAvail", {
      latest: latestUpdateInfo.latestVersion,
      current: latestUpdateInfo.currentVersion
    });
  } else if (latestUpdateInfo && latestUpdateInfo.configured) {
    els.updateStatusText.textContent = t("upToDate", { current: latestUpdateInfo.currentVersion });
  } else {
    els.updateStatusText.textContent = t("updateHint");
  }

  if (state.lastStatusData) renderStatusBadge(state.lastStatusData);

  // Fuerza re-render de la cola para traducir estados y botones
  state.lastJobsJson = "";
  pollJobs();
}

els.langSelect.addEventListener("change", () => {
  applyLanguage(els.langSelect.value);
});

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
    showToast(t("toastPasteHint"));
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
    showInspectError(t("errEmptyUrl"));
    return;
  }

  hideInspectError();
  els.btnInspect.disabled = true;
  els.inspectSpinner.classList.remove("hidden");
  els.inspectBtnText.textContent = t("analyzing");

  try {
    const res = await api("/api/inspect", "POST", {
      url,
      cookiesBrowser: els.cookiesBrowser.value,
      allowPlaylist: els.chkPlaylist.checked
    });

    if (!res.ok) {
      showInspectError(res.error || t("errInspect"));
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
    showInspectError(t("errServer"));
  } finally {
    els.btnInspect.disabled = false;
    els.inspectSpinner.classList.add("hidden");
    els.inspectBtnText.textContent = t("analyze");
  }
}

function populateQualities(qualities) {
  els.videoQuality.innerHTML = "";
  const bestOpt = document.createElement("option");
  bestOpt.value = "best";
  bestOpt.textContent = t("bestAvailable");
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
      ["360", "360p"]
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
    showToast(t("toastFolderUpdated"));
  }
});

els.btnOpenDownloads.addEventListener("click", async () => {
  await api("/api/open-folder", "POST", { path: els.outputDir.value || state.defaultDir });
});

els.btnInstallEngines.addEventListener("click", async () => {
  els.btnInstallEngines.disabled = true;
  await api("/api/setup", "POST");
  showToast(t("toastInstalling"));
  pollStatus();
});

els.btnUpdateEngines.addEventListener("click", async () => {
  els.btnUpdateEngines.disabled = true;
  await api("/api/update-ytdlp", "POST");
  showToast(t("toastUpdatingEngine"));
  pollStatus();
});

els.btnDownload.addEventListener("click", async () => {
  const url = els.urlInput.value.trim();
  if (!url) {
    showInspectError(t("errEmptyDownloadUrl"));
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
      showInspectError(res.error || t("errDownloadStart"));
    } else {
      els.btnDownload.classList.add("confirmed");
      els.btnDownloadText.textContent = t("addedToQueue");
      setTimeout(() => {
        els.btnDownload.classList.remove("confirmed");
        els.btnDownloadText.textContent = t("downloadNow");
      }, 1100);
      showToast(t("toastDownloadStarted"));
      pollJobs();
    }
  } catch {
    showInspectError(t("errServer"));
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
  const snapshot = state.lang + "::" + JSON.stringify(jobs);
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
        <p>${escapeHtml(t("emptyTitle"))}</p>
        <span>${escapeHtml(t("emptySub"))}</span>
      </div>`;
    return;
  }

  els.jobsList.innerHTML = jobs.map((job) => {
    const pct = Math.max(0, Math.min(100, Number(job.Progress || 0)));
    const isAudio = job.Mode === "audio";
    const modeLabel = isAudio
      ? `${t("audioTag")} · ${(job.Format || "mp3").toUpperCase()}`
      : `${job.Quality === "best" ? t("bestTag") : job.Quality + "P"} · ${(job.Format || "mp4").toUpperCase()}`;

    let statusText = t("statusQueued");
    let barClass = "active";
    if (job.Status === "downloading") statusText = `${pct.toFixed(1)}%`;
    else if (job.Status === "processing") statusText = "FFMPEG...";
    else if (job.Status === "completed") { statusText = t("statusDone"); barClass = "done"; }
    else if (job.Status === "cancelled") { statusText = t("statusCancelled"); barClass = "error"; }
    else if (job.Status === "error") { statusText = t("statusError"); barClass = "error"; }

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
          ${active ? `<button class="ed-btn ed-btn-secondary ed-btn-sm" onclick="cancelJob('${job.Id}')">${escapeHtml(t("cancel"))}</button>` : ""}
          ${job.Status === "completed" ? `<button class="ed-btn ed-btn-primary ed-btn-sm" onclick="openJobFile('${encodeURIComponent(job.FilePath || job.OutputDir)}')">${escapeHtml(t("showFile"))}</button>` : ""}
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

function renderStatusBadge(res) {
  if (res.ready && !res.setup.running) {
    els.engineBadge.className = "ed-status ready";
    els.engineBadgeText.textContent = t("enginesReady");
    els.setupBanner.classList.add("hidden");
    els.btnUpdateEngines.disabled = false;
  } else if (res.setup.running) {
    els.engineBadge.className = "ed-status checking";
    els.engineBadgeText.textContent = t("installing");
    els.setupBanner.classList.remove("hidden");
    els.setupMessage.textContent = res.setup.message || t("setupMsg");
    els.setupProgressWrap.classList.remove("hidden");
    els.setupProgressBar.style.width = `${res.setup.progress || 10}%`;
    els.btnInstallEngines.disabled = true;
  } else {
    els.engineBadge.className = "ed-status missing";
    els.engineBadgeText.textContent = t("enginesMissing");
    els.setupBanner.classList.remove("hidden");
    els.btnInstallEngines.disabled = false;
    els.btnUpdateEngines.disabled = false;
    if (res.setup.status === "error") {
      els.setupMessage.textContent = res.setup.message;
    }
  }
}

async function pollStatus() {
  try {
    const res = await api("/api/status");
    if (!res.ok) return;

    state.lastStatusData = res;
    state.ready = res.ready;
    state.defaultDir = res.defaultDownloadDir;
    if (!els.outputDir.value) {
      els.outputDir.value = localStorage.getItem("omnidl_output_dir") || res.defaultDownloadDir;
    }

    renderStatusBadge(res);
    if (res.setup.running) {
      setTimeout(pollStatus, 900);
    }
  } catch {
    els.engineBadge.className = "ed-status missing";
    els.engineBadgeText.textContent = t("offline");
  }
}

async function pollJobs() {
  try {
    const res = await api("/api/jobs");
    if (res.ok) renderJobs(res.jobs);
  } catch { }
}

// Acerca de y sistema de actualizaciones
let latestUpdateInfo = null;

async function loadAbout() {
  try {
    const res = await api("/api/about");
    if (!res.ok) return;
    state.aboutData = res;
    els.aboutVersion.textContent = `${t("versionPrefix")} ${res.version}`;
    els.aboutDesc.textContent = t("aboutDesc");
    if (res.releasesUrl) {
      els.btnOpenReleases.dataset.url = res.releasesUrl;
      els.btnOpenReleases.classList.remove("hidden");
    }
  } catch { }
}

async function checkForUpdates(silent = false) {
  if (!silent) {
    els.btnCheckUpdate.disabled = true;
    els.btnCheckUpdate.textContent = t("checkingUpdates");
    els.updateStatusText.textContent = t("checkingGithub");
  }
  try {
    const res = await api("/api/check-update", "POST");
    if (!res.ok) {
      if (!silent) els.updateStatusText.textContent = res.error || t("updateNetErr");
      return;
    }

    if (!res.configured) {
      if (!silent) els.updateStatusText.textContent = res.message;
      return;
    }

    latestUpdateInfo = res;
    if (res.updateAvailable) {
      els.btnUpdateBadge.classList.remove("hidden");
      els.btnUpdateBadge.textContent = `${t("updatePill")} v${res.latestVersion}`;
      els.updateStatusText.textContent = t("updateAvail", {
        latest: res.latestVersion,
        current: res.currentVersion
      });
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
        els.updateStatusText.textContent = t("upToDate", { current: res.currentVersion });
      }
    }
  } catch {
    if (!silent) els.updateStatusText.textContent = t("updateNetErr");
  } finally {
    if (!silent) {
      els.btnCheckUpdate.disabled = false;
      els.btnCheckUpdate.textContent = t("checkNow");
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
  els.btnInstallUpdate.textContent = t("downloadingUpdate");
  try {
    const res = await api("/api/install-update", "POST", {
      installerUrl: latestUpdateInfo.installerUrl
    });
    if (!res.ok) {
      els.updateStatusText.textContent = res.error || t("updateNetErr");
      els.btnInstallUpdate.disabled = false;
      els.btnInstallUpdate.textContent = t("installUpdate");
    } else {
      els.updateStatusText.textContent = t("runningUpdate");
    }
  } catch {
    els.updateStatusText.textContent = t("updateNetErr");
    els.btnInstallUpdate.disabled = false;
    els.btnInstallUpdate.textContent = t("installUpdate");
  }
});

// Inicializar idioma guardado (por defecto Español)
applyLanguage(localStorage.getItem("monodrop_lang") || "es");
pollStatus();
pollJobs();
setInterval(pollJobs, 900);
loadAbout();
setTimeout(() => checkForUpdates(true), 2500);

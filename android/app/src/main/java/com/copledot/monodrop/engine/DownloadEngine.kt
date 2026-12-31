package com.copledot.monodrop.engine

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import androidx.documentfile.provider.DocumentFile
import com.copledot.monodrop.BuildConfig
import com.copledot.monodrop.model.AppSettings
import com.copledot.monodrop.model.DownloadJob
import com.copledot.monodrop.model.JobStatus
import com.copledot.monodrop.model.UpdateState
import com.copledot.monodrop.model.UrlUtils
import com.copledot.monodrop.service.DownloadService
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID

/**
 * Núcleo asíncrono de descargas de MonoDrop Android.
 * Encapsula `youtubedl-android` (`yt-dlp` + `FFmpeg`), control de concurrencia,
 * persistencia atómica y exportación a `Downloads/MonoDrop` mediante MediaStore.
 */
class DownloadEngine(private val context: Context) {
    private val tag = "MonoDropEngine"
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val json = Json {
        ignoreUnknownKeys = true
        prettyPrint = true
        encodeDefaults = true
    }

    private val settingsFile = File(context.filesDir, "settings.json")
    private val historyFile = File(context.filesDir, "history.json")
    private val stagingRoot = File(context.cacheDir, "staging")

    private val _engineReady = MutableStateFlow(false)
    val engineReady: StateFlow<Boolean> = _engineReady.asStateFlow()

    private val _engineError = MutableStateFlow<String?>(null)
    val engineError: StateFlow<String?> = _engineError.asStateFlow()

    private val _updatingEngine = MutableStateFlow(false)
    val updatingEngine: StateFlow<Boolean> = _updatingEngine.asStateFlow()

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    private val _jobs = MutableStateFlow(loadHistory())
    val jobs: StateFlow<List<DownloadJob>> = _jobs.asStateFlow()

    private val _updateState = MutableStateFlow(UpdateState())
    val updateState: StateFlow<UpdateState> = _updateState.asStateFlow()

    private val initMutex = Mutex()

    @Volatile
    private var semaphore = Semaphore(_settings.value.maxConcurrent.coerceIn(1, 3))

    init {
        stagingRoot.mkdirs()
        scope.launch { ensureEngineReady() }
        scope.launch {
            delay(2000L)
            checkAppUpdates()
        }
    }

    /**
     * Garantiza que `yt-dlp` y `FFmpeg` estén inicializados antes de cualquier descarga.
     * Si la inicialización sigue en curso, la llamada espera de forma segura sin fallar;
     * si falló por un bloqueo transitorio al arrancar, reintenta automáticamente.
     */
    private suspend fun ensureEngineReady(): Boolean = initMutex.withLock {
        if (_engineReady.value) return true
        var lastErr: Throwable? = null
        for (attempt in 0..1) {
            try {
                YoutubeDL.getInstance().init(context)
                FFmpeg.getInstance().init(context)
                _engineReady.value = true
                _engineError.value = null
                return true
            } catch (t: Throwable) {
                lastErr = t
                Log.w(tag, "Engine init attempt ${attempt + 1} failed", t)
                if (attempt == 0) delay(500L)
            }
        }
        Log.e(tag, "Failed initializing yt-dlp/FFmpeg", lastErr)
        _engineError.value = lastErr?.message ?: "Error inicializando motor"
        false
    }

    /**
     * Consulta GitHub Releases (`Copledot/MonoDrop-Android`) para comprobar si existe
     * una versión más reciente y extraer un resumen limpio de cambios.
     */
    fun checkAppUpdates() {
        if (_updateState.value.checking) return
        scope.launch {
            _updateState.update { it.copy(checking = true, error = null) }
            try {
                val url = URL("https://api.github.com/repos/$GITHUB_REPO/releases/latest")
                val conn = (url.openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 10_000
                    readTimeout = 10_000
                    setRequestProperty("User-Agent", "MonoDrop-Android/${BuildConfig.VERSION_NAME}")
                    setRequestProperty("Accept", "application/vnd.github+json")
                }
                val code = conn.responseCode
                if (code == 404) {
                    _updateState.value = UpdateState(
                        checking = false,
                        checked = true,
                        updateAvailable = false,
                        latestVersion = BuildConfig.VERSION_NAME,
                        releaseUrl = "https://github.com/$GITHUB_REPO/releases"
                    )
                    return@launch
                }
                if (code !in 200..299) {
                    throw IllegalStateException("GitHub HTTP $code")
                }
                val body = conn.inputStream.bufferedReader().use { it.readText() }
                val root = JSONObject(body)
                val latest = root.optString("tag_name", BuildConfig.VERSION_NAME).trimStart('v', 'V')
                val releaseUrl = root.optString("html_url", "https://github.com/$GITHUB_REPO/releases")
                val notes = root.optString("body", "")

                var apkUrl = ""
                val assets = root.optJSONArray("assets")
                if (assets != null) {
                    for (i in 0 until assets.length()) {
                        val a = assets.getJSONObject(i)
                        val name = a.optString("name", "").lowercase()
                        val dl = a.optString("browser_download_url", "")
                        if (name.endsWith(".apk") && dl.isNotBlank()) {
                            apkUrl = dl
                            if (name.contains("arm64") || name.contains("universal")) break
                        }
                    }
                }

                val current = BuildConfig.VERSION_NAME.substringBefore('-')
                _updateState.value = UpdateState(
                    checking = false,
                    checked = true,
                    updateAvailable = UrlUtils.isNewerVersion(latest, current),
                    latestVersion = latest,
                    summary = UrlUtils.summarizeReleaseNotes(notes),
                    apkUrl = apkUrl,
                    releaseUrl = releaseUrl,
                    error = null
                )
            } catch (e: Exception) {
                Log.w(tag, "Update check failed", e)
                _updateState.update {
                    it.copy(
                        checking = false,
                        checked = true,
                        error = e.message ?: "No se pudo comprobar actualizaciones"
                    )
                }
            }
        }
    }

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        _settings.update { prev ->
            val next = transform(prev)
            if (next.maxConcurrent != prev.maxConcurrent) {
                semaphore = Semaphore(next.maxConcurrent.coerceIn(1, 3))
            }
            saveJsonAtomic(settingsFile, json.encodeToString(next))
            next
        }
    }

    fun updateYtDlp(onResult: (String) -> Unit) {
        if (_updatingEngine.value) return
        scope.launch {
            _updatingEngine.value = true
            try {
                val status = YoutubeDL.getInstance().updateYoutubeDL(
                    context,
                    YoutubeDL.UpdateChannel._STABLE
                )
                onResult(
                    when (status) {
                        YoutubeDL.UpdateStatus.DONE -> "yt-dlp actualizado"
                        YoutubeDL.UpdateStatus.ALREADY_UP_TO_DATE -> "yt-dlp ya está al día"
                        else -> "No se pudo actualizar yt-dlp"
                    }
                )
            } catch (e: Exception) {
                Log.w(tag, "yt-dlp update failed", e)
                onResult(e.message ?: "Error al actualizar yt-dlp")
            } finally {
                _updatingEngine.value = false
            }
        }
    }

    fun enqueue(
        urls: List<String>,
        isAudio: Boolean,
        videoNoAudio: Boolean,
        quality: String,
        format: String,
        audioQuality: String,
        allowPlaylist: Boolean,
        embedSubs: Boolean
    ): Int {
        val currentSettings = _settings.value
        val valid = urls.filter { UrlUtils.isValidHttpUrl(it) }
        if (valid.isEmpty()) return 0

        val newJobs = valid.map { url ->
            DownloadJob(
                id = UUID.randomUUID().toString().replace("-", "").take(10),
                url = url.trim(),
                title = url.trim(),
                isAudio = isAudio,
                videoNoAudio = !isAudio && videoNoAudio,
                quality = if (isAudio) "best" else quality,
                format = format,
                audioQuality = audioQuality,
                allowPlaylist = allowPlaylist,
                embedSubs = !isAudio && embedSubs,
                cookiesFilePath = currentSettings.cookiesFilePath,
                rateLimit = currentSettings.rateLimit,
                embedMetadata = currentSettings.embedMetadata,
                status = JobStatus.QUEUED
            )
        }

        _jobs.update { existing ->
            val merged = newJobs + existing
            saveHistory(merged)
            merged
        }

        DownloadService.start(context)
        for (job in newJobs) {
            scope.launch { runJob(job) }
        }
        return newJobs.size
    }

    fun retryJob(jobId: String) {
        val target = _jobs.value.firstOrNull { it.id == jobId } ?: return
        if (target.status != JobStatus.ERROR && target.status != JobStatus.CANCELLED) return
        val reset = target.copy(status = JobStatus.QUEUED, progress = 0f, error = "")
        updateJob(jobId) { reset }
        DownloadService.start(context)
        scope.launch { runJob(reset) }
    }

    fun cancelJob(jobId: String) {
        YoutubeDL.getInstance().destroyProcessById(jobId)
        updateJob(jobId) {
            it.copy(status = JobStatus.CANCELLED, etaSeconds = 0L)
        }
    }

    fun removeJob(jobId: String) {
        _jobs.update { list ->
            val next = list.filterNot { it.id == jobId }
            saveHistory(next)
            next
        }
    }

    fun clearFinished(): Int {
        var removed = 0
        _jobs.update { list ->
            val kept = list.filter {
                it.status == JobStatus.QUEUED ||
                    it.status == JobStatus.DOWNLOADING ||
                    it.status == JobStatus.PROCESSING
            }
            removed = list.size - kept.size
            if (removed > 0) saveHistory(kept)
            kept
        }
        return removed
    }

    private suspend fun runJob(job: DownloadJob) {
        if (!ensureEngineReady()) {
            updateJob(job.id) {
                it.copy(
                    status = JobStatus.ERROR,
                    error = _engineError.value ?: "Motor yt-dlp aún no está listo."
                )
            }
            return
        }

        semaphore.withPermit {
            val current = _jobs.value.firstOrNull { it.id == job.id } ?: return
            if (current.status == JobStatus.CANCELLED) return

            updateJob(job.id) { it.copy(status = JobStatus.DOWNLOADING, error = "") }

            val workDir = File(stagingRoot, job.id)

            var activeJob = job
            var lastError: String? = null
            var succeeded = false

            // Intento normal + fallback automático para GIFs de Twitter/X, .gif directo y reintento con caché limpia
            for (attempt in 0..1) {
                workDir.deleteRecursively()
                workDir.mkdirs()
                val request = buildRequest(activeJob, workDir, clearCache = attempt > 0)
                try {
                    YoutubeDL.getInstance().execute(request, job.id) { progress, etaInSeconds, line ->
                        val p = (progress / 100f).coerceIn(0f, 1f)
                        val isProc = line.startsWith("[ExtractAudio]") ||
                            line.startsWith("[Merger]") ||
                            line.startsWith("[VideoRemuxer]") ||
                            line.startsWith("[VideoConvertor]")
                        updateJob(job.id, persist = false) { prev ->
                            prev.copy(
                                status = if (isProc) JobStatus.PROCESSING else JobStatus.DOWNLOADING,
                                progress = if (isProc) 0.99f else p,
                                etaSeconds = etaInSeconds.coerceAtLeast(0L)
                            )
                        }
                    }
                    succeeded = true
                    break
                } catch (e: Exception) {
                    val msg = e.message.orEmpty()
                    lastError = msg
                    val cancelled = _jobs.value.firstOrNull { it.id == job.id }?.status == JobStatus.CANCELLED
                    if (!cancelled && attempt == 0) {
                        // Fallback 1: tweet de Twitter/X con GIF o video que yt-dlp no detecta sin cookies
                        val tweetId = UrlUtils.extractTwitterStatusId(activeJob.url)
                        if (tweetId != null) {
                            val resolved = resolveTwitterMediaUrl(tweetId)
                            if (resolved != null) {
                                Log.i(tag, "Job ${job.id} resolved Twitter/X GIF/media via fallback API")
                                activeJob = activeJob.copy(url = resolved.first)
                                if (resolved.second != null) {
                                    updateJob(job.id, persist = false) { prev ->
                                        if (prev.title == prev.url || prev.title.isBlank()) {
                                            prev.copy(title = resolved.second!!)
                                        } else {
                                            prev
                                        }
                                    }
                                }
                                continue
                            }
                        }
                        // Fallback 2: enlace directo a un archivo .gif (Tenor, Giphy, CDN)
                        if (UrlUtils.isDirectGifUrl(activeJob.url)) {
                            val saved = downloadDirectGif(activeJob.url, workDir, job.id)
                            if (saved != null) {
                                succeeded = true
                                break
                            }
                        }
                        // Fallback 3: reintento automático silencioso con caché limpia ante fallos transitorios
                        if (UrlUtils.isRetryableError(msg)) {
                            Log.w(tag, "Job ${job.id} failed on first attempt; retrying automatically with clean cache")
                            delay(700L)
                            continue
                        }
                    }
                    break
                }
            }

            val latestStatus = _jobs.value.firstOrNull { it.id == job.id }?.status
            if (latestStatus == JobStatus.CANCELLED) {
                workDir.deleteRecursively()
                return
            }

            if (succeeded) {
                val downloaded = workDir.listFiles()
                    ?.filter { it.isFile && !it.name.endsWith(".part") }
                    ?.maxByOrNull { it.lastModified() }

                if (downloaded != null) {
                    val exportedUri = exportToDownloads(downloaded)
                    val displayTitle = downloaded.nameWithoutExtension
                    updateJob(job.id) {
                        it.copy(
                            title = displayTitle,
                            status = JobStatus.COMPLETED,
                            progress = 1f,
                            etaSeconds = 0L,
                            outputUri = exportedUri.orEmpty(),
                            fileName = downloaded.name
                        )
                    }
                    if (_settings.value.notifyOnComplete) {
                        DownloadService.notifyCompleted(context, displayTitle)
                    }
                } else {
                    updateJob(job.id) {
                        it.copy(status = JobStatus.ERROR, error = "No se encontró el archivo descargado.")
                    }
                }
            } else {
                val cleaned = lastError
                    ?.lines()
                    ?.lastOrNull { it.contains("ERROR:", ignoreCase = true) }
                    ?.substringAfter("ERROR:")
                    ?.trim()
                    ?.ifEmpty { lastError }
                    ?: "La descarga falló."
                updateJob(job.id) {
                    it.copy(status = JobStatus.ERROR, error = cleaned)
                }
            }

            workDir.deleteRecursively()
        }
    }

    /**
     * Resuelve la URL directa de video/GIF de un tweet vía FxTwitter (con respaldo VxTwitter)
     * cuando `yt-dlp` reporta que no encuentra video en un tweet con `animated_gif`.
     */
    private fun resolveTwitterMediaUrl(tweetId: String): Pair<String, String?>? {
        fun fetchJson(endpoint: String): JSONObject? = runCatching {
            val conn = (URL(endpoint).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 10_000
                readTimeout = 10_000
                setRequestProperty("User-Agent", "MonoDrop-Android/${BuildConfig.VERSION_NAME}")
                setRequestProperty("Accept", "application/json")
            }
            if (conn.responseCode !in 200..299) return@runCatching null
            JSONObject(conn.inputStream.bufferedReader().use { it.readText() })
        }.getOrNull()

        // 1) FxTwitter
        fetchJson("https://api.fxtwitter.com/status/$tweetId")?.optJSONObject("tweet")?.let { tweet ->
            val author = tweet.optJSONObject("author")?.optString("screen_name").orEmpty().ifBlank { "x" }
            val text = tweet.optString("text", "").trim()
            val title = if (text.isBlank()) "@$author ($tweetId)" else "@$author - ${text.take(60)}"

            val directSources = listOfNotNull(
                tweet.optJSONObject("media")?.optJSONArray("videos")?.optJSONObject(0)?.optString("url"),
                tweet.optJSONObject("quote")?.optJSONObject("media")?.optJSONArray("videos")?.optJSONObject(0)?.optString("url")
            )
            directSources.firstOrNull { UrlUtils.isValidHttpUrl(it) }?.let { return it to title }

            val allMedia = tweet.optJSONObject("media")?.optJSONArray("all")
            if (allMedia != null) {
                for (i in 0 until allMedia.length()) {
                    val item = allMedia.optJSONObject(i) ?: continue
                    val kind = item.optString("type", "")
                    val url = item.optString("url", "")
                    if ((kind == "gif" || kind == "video") && UrlUtils.isValidHttpUrl(url)) {
                        return url to title
                    }
                }
            }
        }

        // 2) Respaldo VxTwitter
        fetchJson("https://api.vxtwitter.com/Twitter/status/$tweetId")?.let { data ->
            val author = data.optString("user_screen_name", "").ifBlank { "x" }
            val title = "@$author ($tweetId)"
            val arrays = listOfNotNull(
                data.optJSONArray("media_extended"),
                data.optJSONObject("qrt")?.optJSONArray("media_extended")
            )
            for (arr in arrays) {
                for (i in 0 until arr.length()) {
                    val item = arr.optJSONObject(i) ?: continue
                    val kind = item.optString("type", "")
                    val url = item.optString("url", "")
                    if ((kind == "gif" || kind == "video") && UrlUtils.isValidHttpUrl(url)) {
                        return url to title
                    }
                }
            }
        }

        return null
    }

    private fun downloadDirectGif(url: String, workDir: File, jobId: String): File? = runCatching {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 15_000
            readTimeout = 30_000
            setRequestProperty("User-Agent", "MonoDrop-Android/${BuildConfig.VERSION_NAME}")
        }
        if (conn.responseCode !in 200..299) return@runCatching null
        val cleanPath = url.trim().substringBefore('?').substringBefore('#')
        val rawName = cleanPath.substringAfterLast('/').ifBlank { "monodrop_$jobId.gif" }
        val safeName = rawName.map { if (it.isLetterOrDigit() || it in "._-") it else '_' }.joinToString("")
        val fileName = if (safeName.lowercase().endsWith(".gif") && safeName.length > 4) safeName else "monodrop_$jobId.gif"
        val outFile = File(workDir, fileName)
        conn.inputStream.use { input ->
            outFile.outputStream().use { output -> input.copyTo(output) }
        }
        outFile
    }.getOrNull()

    private fun buildRequest(job: DownloadJob, workDir: File, clearCache: Boolean): YoutubeDLRequest {
        val req = YoutubeDLRequest(job.url)
        req.addOption("--continue")
        req.addOption("--no-warnings")
        req.addOption("--retries", "5")
        req.addOption("--fragment-retries", "5")
        req.addOption("--socket-timeout", "20")
        req.addOption("-o", File(workDir, "%(title).120B.%(ext)s").absolutePath)

        if (clearCache) {
            req.addOption("--rm-cache-dir")
            req.addOption("--no-cache-dir")
        }
        if (job.rateLimit.isNotBlank() && job.rateLimit != "unlimited") {
            req.addOption("--limit-rate", job.rateLimit)
        }
        if (job.allowPlaylist) {
            req.addOption("--yes-playlist")
        } else {
            req.addOption("--no-playlist")
        }
        if (job.cookiesFilePath.isNotBlank() && File(job.cookiesFilePath).isFile) {
            req.addOption("--cookies", job.cookiesFilePath)
        }

        if (job.isAudio) {
            req.addOption("-x")
            req.addOption("--audio-format", job.format)
            req.addOption("--audio-quality", job.audioQuality)
            if (job.embedMetadata) {
                req.addOption("--add-metadata")
                if (job.format in setOf("mp3", "m4a", "flac", "opus")) {
                    req.addOption("--embed-thumbnail")
                }
            }
        } else {
            val container = job.format
            val isGif = container == "gif"
            val videoOnly = job.videoNoAudio || isGif
            val maxH = job.quality.toIntOrNull()
            val formatExpr = when {
                videoOnly && maxH != null && container == "mp4" ->
                    "bestvideo[height<=$maxH][ext=mp4]/bestvideo[height<=$maxH]/best[height<=$maxH]/best"
                videoOnly && maxH != null ->
                    "bestvideo[height<=$maxH]/best[height<=$maxH]/best"
                videoOnly && container == "mp4" ->
                    "bestvideo[ext=mp4]/bestvideo/best"
                videoOnly ->
                    "bestvideo/best"
                maxH != null && container == "mp4" ->
                    "bestvideo[height<=$maxH][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=$maxH]+bestaudio/best[height<=$maxH]/best"
                maxH != null ->
                    "bestvideo[height<=$maxH]+bestaudio/best[height<=$maxH]/best"
                container == "mp4" ->
                    "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best"
                else ->
                    "bestvideo+bestaudio/best"
            }
            req.addOption("-f", formatExpr)
            if (isGif) {
                req.addOption("--recode-video", "gif")
                req.addOption(
                    "--postprocessor-args",
                    "VideoConvertor+ffmpeg_o:-vf fps=15,scale=min(720\\,iw):-1:flags=lanczos -an -loop 0"
                )
            } else if (job.videoNoAudio) {
                req.addOption("--remux-video", container)
                req.addOption("--postprocessor-args", "VideoRemuxer+ffmpeg_o:-an")
            } else {
                req.addOption("--merge-output-format", container)
            }
            if (job.embedMetadata && !isGif) {
                req.addOption("--add-metadata")
            }
            if (job.embedSubs && !isGif) {
                req.addOption("--write-subs")
                req.addOption("--write-auto-subs")
                req.addOption("--sub-langs", "es.*,en.*")
                req.addOption("--embed-subs")
            }
        }
        return req
    }

    /**
     * Publica el archivo en la carpeta personalizada (SAF) si el usuario eligió una,
     * o directamente en `Downloads/` por defecto usando MediaStore (Android 10+).
     */
    private fun exportToDownloads(source: File): String? {
        val mime = guessMimeType(source.extension)
        val customTree = _settings.value.customOutputTreeUri
        if (customTree.isNotBlank()) {
            runCatching {
                val treeDir = DocumentFile.fromTreeUri(context, Uri.parse(customTree))
                val created = treeDir?.createFile(mime, source.name)
                if (created != null) {
                    context.contentResolver.openOutputStream(created.uri)?.use { out ->
                        source.inputStream().use { input -> input.copyTo(out) }
                    }
                    return created.uri.toString()
                }
            }.onFailure { Log.w(tag, "SAF export failed, falling back to Downloads/", it) }
        }

        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, source.name)
                put(MediaStore.Downloads.MIME_TYPE, mime)
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: return null
            resolver.openOutputStream(uri)?.use { out ->
                source.inputStream().use { input -> input.copyTo(out) }
            }
            values.clear()
            values.put(MediaStore.Downloads.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
            uri.toString()
        } else {
            @Suppress("DEPRECATION")
            val dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
                .apply { mkdirs() }
            val dest = File(dir, source.name)
            source.copyTo(dest, overwrite = true)
            MediaScannerConnection.scanFile(context, arrayOf(dest.absolutePath), arrayOf(mime), null)
            dest.absolutePath
        }
    }

    private fun guessMimeType(ext: String): String = when (ext.lowercase()) {
        "mp4" -> "video/mp4"
        "mkv" -> "video/x-matroska"
        "webm" -> "video/webm"
        "gif" -> "image/gif"
        "mp3" -> "audio/mpeg"
        "m4a", "aac" -> "audio/mp4"
        "flac" -> "audio/flac"
        "wav" -> "audio/wav"
        "opus", "ogg" -> "audio/ogg"
        else -> "*/*"
    }

    private fun updateJob(
        id: String,
        persist: Boolean = true,
        transform: (DownloadJob) -> DownloadJob
    ) {
        _jobs.update { list ->
            val next = list.map { if (it.id == id) transform(it) else it }
            if (persist) saveHistory(next)
            next
        }
    }

    private fun loadSettings(): AppSettings = runCatching {
        if (settingsFile.isFile) json.decodeFromString<AppSettings>(settingsFile.readText())
        else AppSettings()
    }.getOrDefault(AppSettings())

    private fun loadHistory(): List<DownloadJob> = runCatching {
        if (!historyFile.isFile) return emptyList()
        json.decodeFromString<List<DownloadJob>>(historyFile.readText()).map { job ->
            if (job.status == JobStatus.QUEUED ||
                job.status == JobStatus.DOWNLOADING ||
                job.status == JobStatus.PROCESSING
            ) {
                job.copy(status = JobStatus.ERROR, error = "Interrumpido al cerrar la app")
            } else {
                job
            }
        }
    }.getOrDefault(emptyList())

    private fun saveHistory(list: List<DownloadJob>) {
        val trimmed = if (list.size > 150) list.take(150) else list
        saveJsonAtomic(historyFile, json.encodeToString(trimmed))
    }

    private fun saveJsonAtomic(target: File, content: String) {
        runCatching {
            val tmp = File(target.parentFile, "${target.name}.tmp")
            tmp.writeText(content)
            if (!tmp.renameTo(target)) {
                target.writeText(content)
                tmp.delete()
            }
        }.onFailure { Log.w(tag, "Failed writing ${target.name}", it) }
    }

    companion object {
        const val GITHUB_REPO = "Copledot/MonoDrop"
    }
}

package com.copledot.monodrop.model

import kotlinx.serialization.Serializable

@Serializable
enum class JobStatus {
    QUEUED,
    DOWNLOADING,
    PROCESSING,
    COMPLETED,
    CANCELLED,
    ERROR
}

enum class JobFilter {
    ALL,
    ACTIVE,
    DONE
}

@Serializable
data class Preset(
    val name: String,
    val isAudio: Boolean,
    val quality: String,
    val format: String,
    val audioQuality: String = "0"
)

fun defaultPresets(): List<Preset> = listOf(
    Preset(name = "1080p MP4", isAudio = false, quality = "1080", format = "mp4"),
    Preset(name = "MP3 320k", isAudio = true, quality = "best", format = "mp3", audioQuality = "320K"),
    Preset(name = "Audio FLAC", isAudio = true, quality = "best", format = "flac", audioQuality = "0")
)

@Serializable
data class AppSettings(
    val darkMode: Boolean = true,
    val langCode: String = "es",
    val rateLimit: String = "unlimited",
    val maxConcurrent: Int = 2,
    val embedMetadata: Boolean = true,
    val notifyOnComplete: Boolean = true,
    val showPresets: Boolean = true,
    val cookiesFilePath: String = "",
    val customOutputTreeUri: String = "",
    val customOutputLabel: String = "",
    val presets: List<Preset> = defaultPresets()
)

data class UpdateState(
    val checking: Boolean = false,
    val checked: Boolean = false,
    val updateAvailable: Boolean = false,
    val latestVersion: String = "",
    val summary: List<String> = emptyList(),
    val apkUrl: String = "",
    val releaseUrl: String = "",
    val error: String? = null
)

@Serializable
data class DownloadJob(
    val id: String,
    val url: String,
    val title: String,
    val isAudio: Boolean,
    val videoNoAudio: Boolean = false,
    val quality: String,
    val format: String,
    val audioQuality: String = "0",
    val allowPlaylist: Boolean = false,
    val embedSubs: Boolean = false,
    val cookiesFilePath: String = "",
    val rateLimit: String = "unlimited",
    val embedMetadata: Boolean = true,
    val status: JobStatus = JobStatus.QUEUED,
    val progress: Float = 0f,
    val etaSeconds: Long = 0L,
    val outputUri: String = "",
    val fileName: String = "",
    val error: String = ""
)

/**
 * Utilidades puras de validación y extracción de enlaces (sin dependencias de Android
 * para pruebas unitarias rápidas en JVM).
 */
object UrlUtils {
    private val twitterStatusRegex = Regex("/status(?:es)?/(\\d{5,})", RegexOption.IGNORE_CASE)

    fun extractTwitterStatusId(url: String): String? {
        val lower = url.trim().lowercase()
        if ("twitter.com/" !in lower &&
            "x.com/" !in lower &&
            "fxtwitter.com/" !in lower &&
            "vxtwitter.com/" !in lower &&
            "fixupx.com/" !in lower
        ) {
            return null
        }
        return twitterStatusRegex.find(url.trim())?.groupValues?.getOrNull(1)
    }

    fun isDirectGifUrl(url: String): Boolean {
        val clean = url.trim().substringBefore('?').substringBefore('#')
        return clean.lowercase().endsWith(".gif")
    }

    fun isRetryableError(message: String): Boolean {
        val lower = message.lowercase()
        val permanent = listOf(
            "private video",
            "video unavailable",
            "this video has been removed",
            "has been removed by the uploader",
            "sign in to confirm your age",
            "sign in to confirm you",
            "unsupported url",
            "cookie",
            "http error 404",
            "http error 410",
            "members-only",
            "join this channel",
            "drm protected"
        )
        return permanent.none { it in lower }
    }

    fun isValidHttpUrl(url: String): Boolean {
        val u = url.trim()
        return (u.startsWith("http://") || u.startsWith("https://")) &&
            !u.contains('\n') &&
            !u.contains('\r') &&
            u.length > 10
    }

    fun extractUrls(text: String): List<String> {
        val out = mutableListOf<String>()
        val trimChars = charArrayOf('<', '>', '"', '\'', ',', ';')
        for (rawLine in text.lines()) {
            val line = rawLine.trim().removePrefix("URL=").trim()
            for (token in line.split(Regex("\\s+"))) {
                val candidate = token.trim(*trimChars)
                if (isValidHttpUrl(candidate) && candidate !in out) {
                    out.add(candidate)
                }
            }
        }
        return out
    }

    fun isNewerVersion(latest: String, current: String): Boolean {
        fun parse(v: String): List<Int> = v
            .trimStart('v', 'V')
            .split('.')
            .map { part -> part.takeWhile { it.isDigit() }.toIntOrNull() ?: 0 }
        val l = parse(latest)
        val c = parse(current)
        val maxLen = maxOf(l.size, c.size)
        for (i in 0 until maxLen) {
            val lv = l.getOrElse(i) { 0 }
            val cv = c.getOrElse(i) { 0 }
            if (lv != cv) return lv > cv
        }
        return false
    }

    fun summarizeReleaseNotes(raw: String): List<String> {
        val out = mutableListOf<String>()
        var skip = false
        for (rawLine in raw.lines()) {
            val line = rawLine.trim()
            if (line.isEmpty()) continue
            if (line.startsWith("#")) {
                val h = line.trimStart('#').trim().lowercase()
                skip = h.contains("descarga") || h.contains("download")
                continue
            }
            if (skip) continue
            val bullet = when {
                line.startsWith("- ") -> line.removePrefix("- ")
                line.startsWith("* ") -> line.removePrefix("* ")
                line.startsWith("• ") -> line.removePrefix("• ")
                else -> null
            } ?: continue
            val cleaned = bullet
                .replace(Regex("\\[([^\\]]+)]\\([^)]+\\)"), "$1")
                .replace("`", "")
                .replace("*", "")
                .replace("_", "")
                .replace(Regex("\\s+"), " ")
                .trim()
            if (cleaned.isEmpty()) continue
            val head = cleaned.substringBefore(':').trim()
            val item = if (':' in cleaned && head.length in 8..72) {
                head
            } else if (cleaned.length > 76) {
                cleaned.take(76).trimEnd() + "..."
            } else {
                cleaned
            }
            out.add(item)
            if (out.size >= 5) break
        }
        return out
    }
}

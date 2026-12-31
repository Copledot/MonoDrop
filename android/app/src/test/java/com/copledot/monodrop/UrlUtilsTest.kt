package com.copledot.monodrop

import com.copledot.monodrop.i18n.SUPPORTED_LANGS
import com.copledot.monodrop.i18n.stringsFor
import com.copledot.monodrop.model.UrlUtils
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class UrlUtilsTest {
    @Test
    fun extractsUrlsFromSharedTextAndDeduplicates() {
        val shared = "Mira esto https://youtu.be/dQw4w9WgXcQ\nURL=https://www.tiktok.com/@a/video/1\nhttps://youtu.be/dQw4w9WgXcQ"
        val urls = UrlUtils.extractUrls(shared)
        assertEquals(
            listOf("https://youtu.be/dQw4w9WgXcQ", "https://www.tiktok.com/@a/video/1"),
            urls
        )
    }

    @Test
    fun rejectsFlagsAndNonHttpUrls() {
        assertFalse(UrlUtils.isValidHttpUrl("--exec rm"))
        assertFalse(UrlUtils.isValidHttpUrl("ftp://example.com/file"))
        assertTrue(UrlUtils.isValidHttpUrl("https://instagram.com/reel/abc123"))
    }

    @Test
    fun allNineLanguagesProvideNonEmptyStrings() {
        assertEquals(9, SUPPORTED_LANGS.size)
        for (lang in SUPPORTED_LANGS) {
            val s = stringsFor(lang.code)
            assertTrue(lang.nativeName.isNotBlank())
            assertTrue(s.downloadNow.isNotBlank())
            assertTrue(s.muteVideo.isNotBlank())
            assertTrue(s.outputFolder.isNotBlank())
            assertTrue(s.updatesTitle.isNotBlank())
        }
    }

    @Test
    fun comparesSemanticVersionsCorrectly() {
        assertTrue(UrlUtils.isNewerVersion("1.1.0", "1.0.0"))
        assertTrue(UrlUtils.isNewerVersion("v2.0.0", "1.9.9"))
        assertFalse(UrlUtils.isNewerVersion("1.0.0", "1.0.0"))
        assertFalse(UrlUtils.isNewerVersion("0.9.5", "1.0.0"))
    }

    @Test
    fun detectsTwitterStatusIdAndDirectGifUrls() {
        assertEquals(
            "1890123456789012345",
            UrlUtils.extractTwitterStatusId("https://x.com/user/status/1890123456789012345?s=20")
        )
        assertEquals(
            "1234567890123",
            UrlUtils.extractTwitterStatusId("https://twitter.com/i/status/1234567890123")
        )
        assertEquals(null, UrlUtils.extractTwitterStatusId("https://youtu.be/abc123"))
        assertTrue(UrlUtils.isDirectGifUrl("https://media.tenor.com/abc/demo.gif?itemid=1"))
        assertFalse(UrlUtils.isDirectGifUrl("https://example.com/video.mp4"))
    }

    @Test
    fun classifiesRetryableVsPermanentErrors() {
        assertTrue(UrlUtils.isRetryableError("ERROR: HTTP Error 403: Forbidden"))
        assertTrue(UrlUtils.isRetryableError("ERROR: Read timed out"))
        assertTrue(UrlUtils.isRetryableError("ERROR: Unable to extract nsig"))
        assertFalse(UrlUtils.isRetryableError("ERROR: Private video"))
        assertFalse(UrlUtils.isRetryableError("ERROR: Video unavailable"))
        assertFalse(UrlUtils.isRetryableError("ERROR: Unsupported URL"))
    }

    @Test
    fun summarizesGithubReleaseMarkdownCleanly() {
        val md = "## Novedades v1.1.0\n" +
            "- **Animaciones Material Expressive**: transiciones elásticas.\n" +
            "- **Carpeta personalizada (`Downloads/`)**: elige destino.\n" +
            "### Descarga\n" +
            "- `app-arm64-v8a-release.apk`: APK Android.\n"
        assertEquals(
            listOf("Animaciones Material Expressive", "Carpeta personalizada (Downloads/)"),
            UrlUtils.summarizeReleaseNotes(md)
        )
    }
}

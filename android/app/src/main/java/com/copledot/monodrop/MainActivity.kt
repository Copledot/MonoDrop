package com.copledot.monodrop

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.mutableStateOf
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.documentfile.provider.DocumentFile
import com.copledot.monodrop.ui.MonoDropScreen
import java.io.File

class MainActivity : ComponentActivity() {
    private val pendingSharedUrl = mutableStateOf<String?>(null)

    private val notifPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { /* permiso opcional de notificaciones */ }

    private val cookiesPickerLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) {
            runCatching {
                val dest = File(filesDir, "cookies.txt")
                contentResolver.openInputStream(uri)?.use { input ->
                    dest.outputStream().use { out -> input.copyTo(out) }
                }
                (application as MonoDropApp).engine.updateSettings {
                    it.copy(cookiesFilePath = dest.absolutePath)
                }
            }
        }
    }

    private val folderPickerLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree()
    ) { uri: Uri? ->
        if (uri != null) {
            runCatching {
                val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                contentResolver.takePersistableUriPermission(uri, flags)
                val label = DocumentFile.fromTreeUri(this, uri)?.name?.takeIf { it.isNotBlank() }
                    ?: uri.lastPathSegment?.substringAfterLast(':')
                    ?: "Carpeta personalizada"
                (application as MonoDropApp).engine.updateSettings {
                    it.copy(
                        customOutputTreeUri = uri.toString(),
                        customOutputLabel = label
                    )
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestNotificationPermissionIfNeeded()
        handleIncomingIntent(intent)

        val engine = (application as MonoDropApp).engine
        setContent {
            MonoDropScreen(
                engine = engine,
                sharedUrl = pendingSharedUrl.value,
                onConsumedSharedUrl = { pendingSharedUrl.value = null },
                onPickCookiesFile = { cookiesPickerLauncher.launch(arrayOf("text/plain", "*/*")) },
                onPickOutputFolder = { folderPickerLauncher.launch(null) },
                onOpenMediaUri = { openMedia(it) },
                onOpenUrl = { openBrowserUrl(it) }
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncomingIntent(intent)
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
            val shared = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!shared.isNullOrBlank()) {
                pendingSharedUrl.value = shared
            }
        }
    }

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
    }

    private fun openMedia(uriOrPath: String) {
        runCatching {
            val uri = if (uriOrPath.startsWith("content://")) {
                Uri.parse(uriOrPath)
            } else {
                val file = File(uriOrPath)
                FileProvider.getUriForFile(this, "$packageName.fileprovider", file)
            }
            val viewIntent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, contentResolver.getType(uri) ?: "*/*")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            startActivity(Intent.createChooser(viewIntent, "MonoDrop"))
        }
    }

    private fun openBrowserUrl(url: String) {
        if (!url.startsWith("https://") && !url.startsWith("http://")) return
        runCatching {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        }
    }
}

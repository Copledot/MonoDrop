package com.copledot.monodrop.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.copledot.monodrop.MainActivity
import com.copledot.monodrop.MonoDropApp
import com.copledot.monodrop.model.JobStatus
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/**
 * Foreground Service que mantiene las descargas activas cuando la app está en segundo plano
 * y muestra el progreso en tiempo real en la barra de notificaciones.
 */
class DownloadService : Service() {
    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var observerJob: Job? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notification = buildProgressNotification("MonoDrop", "Preparando descarga...", 0, true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                PROGRESS_NOTIF_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
            )
        } else {
            startForeground(PROGRESS_NOTIF_ID, notification)
        }

        if (observerJob == null) {
            val engine = (application as MonoDropApp).engine
            val nm = getSystemService(NotificationManager::class.java)
            observerJob = serviceScope.launch {
                engine.jobs.collectLatest { jobs ->
                    val active = jobs.filter {
                        it.status == JobStatus.QUEUED ||
                            it.status == JobStatus.DOWNLOADING ||
                            it.status == JobStatus.PROCESSING
                    }
                    if (active.isEmpty()) {
                        stopForeground(STOP_FOREGROUND_REMOVE)
                        stopSelf()
                    } else {
                        val first = active.first()
                        val pct = (first.progress * 100).toInt().coerceIn(0, 100)
                        val title = if (active.size == 1) {
                            first.title.take(48)
                        } else {
                            "Descargando ${active.size} elementos..."
                        }
                        val sub = when (first.status) {
                            JobStatus.PROCESSING -> "Procesando con FFmpeg..."
                            JobStatus.QUEUED -> "En cola..."
                            else -> "$pct%"
                        }
                        nm.notify(
                            PROGRESS_NOTIF_ID,
                            buildProgressNotification(title, sub, pct, first.status != JobStatus.DOWNLOADING)
                        )
                    }
                }
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        observerJob?.cancel()
        serviceScope.cancel()
        super.onDestroy()
    }

    private fun buildProgressNotification(
        title: String,
        subtitle: String,
        progress: Int,
        indeterminate: Boolean
    ): Notification {
        val openIntent = Intent(this, MainActivity::class.java)
        val pending = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        return NotificationCompat.Builder(this, CHANNEL_PROGRESS)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(subtitle)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(pending)
            .setProgress(100, progress, indeterminate)
            .build()
    }

    companion object {
        const val CHANNEL_PROGRESS = "monodrop_progress"
        const val CHANNEL_DONE = "monodrop_done"
        private const val PROGRESS_NOTIF_ID = 1001

        fun createChannels(context: Context) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val nm = context.getSystemService(NotificationManager::class.java)
                val progress = NotificationChannel(
                    CHANNEL_PROGRESS,
                    "Descargas activas",
                    NotificationManager.IMPORTANCE_LOW
                )
                val done = NotificationChannel(
                    CHANNEL_DONE,
                    "Descargas completadas",
                    NotificationManager.IMPORTANCE_DEFAULT
                )
                nm.createNotificationChannel(progress)
                nm.createNotificationChannel(done)
            }
        }

        fun start(context: Context) {
            val intent = Intent(context, DownloadService::class.java)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun notifyCompleted(context: Context, title: String) {
            val nm = context.getSystemService(NotificationManager::class.java)
            val openIntent = Intent(context, MainActivity::class.java)
            val pending = PendingIntent.getActivity(
                context,
                1,
                openIntent,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            )
            val notif = NotificationCompat.Builder(context, CHANNEL_DONE)
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setContentTitle("MonoDrop")
                .setContentText(title)
                .setAutoCancel(true)
                .setContentIntent(pending)
                .build()
            nm.notify((System.currentTimeMillis() % 100000).toInt(), notif)
        }
    }
}

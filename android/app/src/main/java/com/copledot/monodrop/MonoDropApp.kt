package com.copledot.monodrop

import android.app.Application
import com.copledot.monodrop.engine.DownloadEngine
import com.copledot.monodrop.service.DownloadService

class MonoDropApp : Application() {
    lateinit var engine: DownloadEngine
        private set

    override fun onCreate() {
        super.onCreate()
        DownloadService.createChannels(this)
        engine = DownloadEngine(this)
    }
}

package com.backupdevice.android

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.os.Build
import android.util.Log
import androidx.work.Configuration
import com.backupdevice.android.data.BackupSettingsStore
import com.backupdevice.android.scheduler.BackupScheduler

class BackupDeviceApplication : Application(), Configuration.Provider {
    val settingsStore: BackupSettingsStore by lazy { BackupSettingsStore(this) }
    val backupScheduler: BackupScheduler by lazy { BackupScheduler(this, settingsStore) }

    override val workManagerConfiguration: Configuration
        get() = Configuration.Builder()
            .setMinimumLoggingLevel(if (BuildConfig.DEBUG) Log.DEBUG else Log.INFO)
            .build()

    override fun onCreate() {
        super.onCreate()
        createNotificationChannel()
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }

        val manager = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            BackupScheduler.NOTIFICATION_CHANNEL_ID,
            "Backup activity",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Background data-sync notifications for backup and restore work."
        }

        manager?.createNotificationChannel(channel)
    }
}

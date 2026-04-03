package com.backupdevice.android.scheduler

import android.content.Context
import androidx.work.ExistingWorkPolicy
import androidx.work.WorkManager
import com.backupdevice.android.data.BackupSettingsStore
import com.backupdevice.android.worker.ScheduledBackupWorker

class BackupScheduler(
    context: Context,
    private val settingsStore: BackupSettingsStore,
) {
    private val workManager = WorkManager.getInstance(context)

    suspend fun scheduleImmediateBackup() {
        val settings = settingsStore.snapshot()
        val request = ScheduledBackupWorker.buildRequest(
            scopes = settings.selectedScopes,
            idlePolicy = settings.idlePolicy,
        )

        workManager.enqueueUniqueWork(
            UNIQUE_WORK_NAME,
            ExistingWorkPolicy.REPLACE,
            request,
        )
    }

    suspend fun rescheduleAfterBoot() {
        scheduleImmediateBackup()
    }

    companion object {
        const val NOTIFICATION_CHANNEL_ID = "backup-activity"
        const val NOTIFICATION_ID = 7010
        const val UNIQUE_WORK_NAME = "scheduled-backup"
    }
}


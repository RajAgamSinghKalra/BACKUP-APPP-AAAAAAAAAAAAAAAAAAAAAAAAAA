package com.backupdevice.android.worker

import android.content.Context
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ForegroundInfo
import androidx.work.OneTimeWorkRequest
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkerParameters
import com.backupdevice.android.R
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.scheduler.BackupScheduler
import com.backupdevice.contract.v1.BackupScopeKind
import com.backupdevice.contract.v1.IdlePolicy

class ScheduledBackupWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {
    override suspend fun getForegroundInfo(): ForegroundInfo {
        val notification = NotificationCompat.Builder(applicationContext, BackupScheduler.NOTIFICATION_CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_notify_sync)
            .setContentTitle(applicationContext.getString(R.string.background_backup_title))
            .setContentText(applicationContext.getString(R.string.background_backup_message))
            .setOngoing(true)
            .build()

        return ForegroundInfo(BackupScheduler.NOTIFICATION_ID, notification)
    }

    override suspend fun doWork(): Result {
        val payload = BackupWorkerInputCodec.fromData(inputData)
        val scopes = payload.scopes
        val idlePolicy = payload.idlePolicy

        Log.i(
            TAG,
            "Backup worker skeleton invoked for scopes=${scopes.joinToString { it.name }} idlePolicyPreset=${ContractAdapters.idlePolicyPreset(idlePolicy).name}",
        )

        setForeground(getForegroundInfo())

        // TODO: Replace this with content discovery, chunking, encryption, and transport work.
        return Result.success()
    }

    companion object {
        private const val TAG = "ScheduledBackupWorker"

        fun buildRequest(
            scopes: Set<BackupScopeKind>,
            idlePolicy: IdlePolicy,
        ): OneTimeWorkRequest {
            val constraints = Constraints.Builder()
                .setRequiresBatteryNotLow(true)
                .setRequiresStorageNotLow(true)
                .apply {
                    if (idlePolicy.requiresCharging) {
                        setRequiresCharging(true)
                    }
                    if (idlePolicy.requiresDeviceIdle) {
                        setRequiresDeviceIdle(true)
                    }
                }
                .build()

            return OneTimeWorkRequestBuilder<ScheduledBackupWorker>()
                .setConstraints(constraints)
                .setInputData(BackupWorkerInputCodec.toData(scopes, idlePolicy))
                .build()
        }
    }
}

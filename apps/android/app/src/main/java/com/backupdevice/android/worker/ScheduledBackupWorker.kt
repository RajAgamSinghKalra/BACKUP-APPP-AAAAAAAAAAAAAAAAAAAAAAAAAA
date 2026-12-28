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
import androidx.work.workDataOf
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
            "Backup worker cannot run a transfer yet; scopes=${scopes.joinToString { it.name }} idlePolicyPreset=${ContractAdapters.idlePolicyPreset(idlePolicy).name}",
        )

        setForeground(getForegroundInfo())

        // A successful WorkManager result would falsely tell callers that data
        // was backed up. Until discovery and transport are wired, fail with a
        // readable reason so the UI and diagnostics cannot report a false success.
        return Result.failure(
            workDataOf("error" to "Backup is not available yet: file discovery and transfer are not connected."),
        )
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

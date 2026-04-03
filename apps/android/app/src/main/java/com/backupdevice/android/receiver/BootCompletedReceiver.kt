package com.backupdevice.android.receiver

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.backupdevice.android.BackupDeviceApplication
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

class BootCompletedReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) {
            return
        }

        val pendingResult = goAsync()
        val application = context.applicationContext as? BackupDeviceApplication
        CoroutineScope(Dispatchers.Default).launch {
            application?.backupScheduler?.rescheduleAfterBoot()
            pendingResult.finish()
        }
    }
}


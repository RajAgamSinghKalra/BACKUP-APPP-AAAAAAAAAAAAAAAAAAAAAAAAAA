package com.backupdevice.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.backupdevice.android.ui.BackupDeviceApp
import com.backupdevice.android.ui.theme.BackupDeviceTheme

class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            BackupDeviceTheme {
                BackupDeviceApp()
            }
        }
    }
}


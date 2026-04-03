package com.backupdevice.android.permissions

import android.Manifest
import android.app.AppOpsManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.contract.v1.BackupScopeKind

data class PermissionPlan(
    val runtimePermissions: Set<String>,
    val requiresDocumentPicker: Boolean,
    val requiresNotificationPermission: Boolean,
    val requiresAllFilesAccess: Boolean,
    val requiresUsageAccess: Boolean,
)

object PermissionHelper {

    fun buildPermissionPlan(
        scopes: Set<BackupScopeKind>,
        enhancedIdleDetection: Boolean = false,
    ): PermissionPlan {
        val permissions = linkedSetOf<String>()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS in scopes) {
                permissions += Manifest.permission.READ_MEDIA_IMAGES
            }
            if (BackupScopeKind.BACKUP_SCOPE_KIND_VIDEOS in scopes) {
                permissions += Manifest.permission.READ_MEDIA_VIDEO
            }
            if (BackupScopeKind.BACKUP_SCOPE_KIND_AUDIO in scopes) {
                permissions += Manifest.permission.READ_MEDIA_AUDIO
            }
        } else if (ContractAdapters.requiresMediaPermission(scopes)) {
            permissions += Manifest.permission.READ_EXTERNAL_STORAGE
        }

        return PermissionPlan(
            runtimePermissions = permissions,
            requiresDocumentPicker = ContractAdapters.requiresDocumentPicker(scopes),
            requiresNotificationPermission = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU,
            requiresAllFilesAccess = ContractAdapters.requiresAllFilesAccess(scopes),
            requiresUsageAccess = enhancedIdleDetection,
        )
    }

    fun missingPermissions(context: Context, permissions: Collection<String>): List<String> {
        return permissions.filterNot { permission ->
            ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
        }
    }

    fun hasRequiredPermissions(context: Context, scopes: Set<BackupScopeKind>): Boolean {
        val plan = buildPermissionPlan(scopes)
        return missingPermissions(context, plan.runtimePermissions).isEmpty()
    }

    fun hasAllFilesAccess(): Boolean {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager()
    }

    fun hasUsageAccess(context: Context): Boolean {
        val appOpsManager = context.getSystemService(Context.APP_OPS_SERVICE) as? AppOpsManager ?: return false
        val mode = appOpsManager.checkOpNoThrow(
            AppOpsManager.OPSTR_GET_USAGE_STATS,
            android.os.Process.myUid(),
            context.packageName,
        )
        return mode == AppOpsManager.MODE_ALLOWED
    }

    fun shouldAskForNotifications(context: Context): Boolean {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            !NotificationManagerCompat.from(context).areNotificationsEnabled()
    }
}

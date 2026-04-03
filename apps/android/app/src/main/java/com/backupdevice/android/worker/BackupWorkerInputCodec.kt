package com.backupdevice.android.worker

import androidx.work.Data
import androidx.work.workDataOf
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.contract.v1.BackupScopeKind
import com.backupdevice.contract.v1.IdlePolicy

internal data class BackupWorkerPayload(
    val scopes: Set<BackupScopeKind>,
    val idlePolicy: IdlePolicy,
)

internal object BackupWorkerInputCodec {
    private const val keyScopeIds = "key_scope_ids"
    private const val keyIdleEnabled = "key_idle_enabled"
    private const val keyCpuThreshold = "key_cpu_threshold"
    private const val keyGpuThreshold = "key_gpu_threshold"
    private const val keyMemoryThreshold = "key_memory_threshold"
    private const val keyDriveThreshold = "key_drive_threshold"
    private const val keyStartAfterIdleSeconds = "key_start_after_idle_seconds"
    private const val keyStopAfterBusySeconds = "key_stop_after_busy_seconds"
    private const val keyRequireUnmetered = "key_require_unmetered"
    private const val keyEnhancedUsageAccess = "key_enhanced_usage_access"
    private const val keyRequiresCharging = "key_requires_charging"
    private const val keyRequiresDeviceIdle = "key_requires_device_idle"
    private const val keyMinBatteryPercent = "key_min_battery_percent"

    fun toData(
        scopes: Set<BackupScopeKind>,
        idlePolicy: IdlePolicy,
    ): Data {
        return workDataOf(
            keyScopeIds to scopes.map(BackupScopeKind::getNumber).toIntArray(),
            keyIdleEnabled to idlePolicy.enabled,
            keyCpuThreshold to idlePolicy.cpuPercentThreshold,
            keyGpuThreshold to idlePolicy.gpuPercentThreshold,
            keyMemoryThreshold to idlePolicy.memoryPercentThreshold,
            keyDriveThreshold to idlePolicy.drivePercentThreshold,
            keyStartAfterIdleSeconds to idlePolicy.startAfterIdleSeconds,
            keyStopAfterBusySeconds to idlePolicy.stopAfterBusySeconds,
            keyRequireUnmetered to idlePolicy.requireUnmeteredNetwork,
            keyEnhancedUsageAccess to idlePolicy.enhancedUsageAccess,
            keyRequiresCharging to idlePolicy.requiresCharging,
            keyRequiresDeviceIdle to idlePolicy.requiresDeviceIdle,
            keyMinBatteryPercent to idlePolicy.minBatteryPercent,
        )
    }

    fun fromData(data: Data): BackupWorkerPayload {
        val defaults = ContractAdapters.defaultIdlePolicy()
        val scopes = data.getIntArray(keyScopeIds)
            ?: IntArray(0)
        val parsedScopes = scopes
            .toList()
            .mapNotNull { scopeId -> ContractAdapters.scopeKindFromId(scopeId) }
            .toSet()

        val idlePolicy = IdlePolicy.newBuilder()
            .setEnabled(data.getBoolean(keyIdleEnabled, defaults.enabled))
            .setCpuPercentThreshold(data.getInt(keyCpuThreshold, defaults.cpuPercentThreshold))
            .setGpuPercentThreshold(data.getInt(keyGpuThreshold, defaults.gpuPercentThreshold))
            .setMemoryPercentThreshold(data.getInt(keyMemoryThreshold, defaults.memoryPercentThreshold))
            .setDrivePercentThreshold(data.getInt(keyDriveThreshold, defaults.drivePercentThreshold))
            .setStartAfterIdleSeconds(data.getInt(keyStartAfterIdleSeconds, defaults.startAfterIdleSeconds))
            .setStopAfterBusySeconds(data.getInt(keyStopAfterBusySeconds, defaults.stopAfterBusySeconds))
            .setRequireUnmeteredNetwork(data.getBoolean(keyRequireUnmetered, defaults.requireUnmeteredNetwork))
            .setEnhancedUsageAccess(data.getBoolean(keyEnhancedUsageAccess, defaults.enhancedUsageAccess))
            .setRequiresCharging(data.getBoolean(keyRequiresCharging, defaults.requiresCharging))
            .setRequiresDeviceIdle(data.getBoolean(keyRequiresDeviceIdle, defaults.requiresDeviceIdle))
            .setMinBatteryPercent(data.getInt(keyMinBatteryPercent, defaults.minBatteryPercent))
            .build()

        return BackupWorkerPayload(
            scopes = parsedScopes,
            idlePolicy = idlePolicy,
        )
    }
}

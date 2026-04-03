package com.backupdevice.android.data

import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.MutablePreferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.contract.v1.BackupScopeKind
import com.backupdevice.contract.v1.IdlePolicy

internal object BackupSettingsPreferencesCodec {
    val selectedScopeIds = stringSetPreferencesKey("selected_scope_ids")
    val legacySelectedScopeKinds = stringSetPreferencesKey("selected_scope_kinds")
    private val idleEnabled = booleanPreferencesKey("idle_enabled")
    private val cpuPercentThreshold = intPreferencesKey("cpu_percent_threshold")
    private val gpuPercentThreshold = intPreferencesKey("gpu_percent_threshold")
    private val memoryPercentThreshold = intPreferencesKey("memory_percent_threshold")
    private val drivePercentThreshold = intPreferencesKey("drive_percent_threshold")
    private val startAfterIdleSeconds = intPreferencesKey("start_after_idle_seconds")
    private val stopAfterBusySeconds = intPreferencesKey("stop_after_busy_seconds")
    private val requireUnmeteredNetwork = booleanPreferencesKey("require_unmetered_network")
    private val enhancedUsageAccess = booleanPreferencesKey("enhanced_usage_access")
    private val requiresCharging = booleanPreferencesKey("requires_charging")
    private val requiresDeviceIdle = booleanPreferencesKey("requires_device_idle")
    private val minBatteryPercent = intPreferencesKey("min_battery_percent")

    fun fromPreferences(preferences: Preferences): BackupSettings {
        return BackupSettings(
            selectedScopes = readScopes(preferences).ifEmpty { ContractAdapters.defaultScopeSelection() },
            idlePolicy = readIdlePolicy(preferences),
        )
    }

    fun writeScopes(preferences: MutablePreferences, scopes: Set<BackupScopeKind>) {
        preferences[selectedScopeIds] = scopes
            .mapTo(linkedSetOf()) { scope -> ContractAdapters.scopeStorageId(scope) }
        preferences.remove(legacySelectedScopeKinds)
    }

    fun readIdlePolicy(preferences: Preferences): IdlePolicy {
        val defaults = ContractAdapters.defaultIdlePolicy()
        return IdlePolicy.newBuilder()
            .setEnabled(preferences[idleEnabled] ?: defaults.enabled)
            .setCpuPercentThreshold(preferences[cpuPercentThreshold] ?: defaults.cpuPercentThreshold)
            .setGpuPercentThreshold(preferences[gpuPercentThreshold] ?: defaults.gpuPercentThreshold)
            .setMemoryPercentThreshold(preferences[memoryPercentThreshold] ?: defaults.memoryPercentThreshold)
            .setDrivePercentThreshold(preferences[drivePercentThreshold] ?: defaults.drivePercentThreshold)
            .setStartAfterIdleSeconds(preferences[startAfterIdleSeconds] ?: defaults.startAfterIdleSeconds)
            .setStopAfterBusySeconds(preferences[stopAfterBusySeconds] ?: defaults.stopAfterBusySeconds)
            .setRequireUnmeteredNetwork(
                preferences[requireUnmeteredNetwork] ?: defaults.requireUnmeteredNetwork,
            )
            .setEnhancedUsageAccess(preferences[enhancedUsageAccess] ?: defaults.enhancedUsageAccess)
            .setRequiresCharging(preferences[requiresCharging] ?: defaults.requiresCharging)
            .setRequiresDeviceIdle(preferences[requiresDeviceIdle] ?: defaults.requiresDeviceIdle)
            .setMinBatteryPercent(preferences[minBatteryPercent] ?: defaults.minBatteryPercent)
            .build()
    }

    fun writeIdlePolicy(preferences: MutablePreferences, policy: IdlePolicy) {
        preferences[idleEnabled] = policy.enabled
        preferences[cpuPercentThreshold] = policy.cpuPercentThreshold
        preferences[gpuPercentThreshold] = policy.gpuPercentThreshold
        preferences[memoryPercentThreshold] = policy.memoryPercentThreshold
        preferences[drivePercentThreshold] = policy.drivePercentThreshold
        preferences[startAfterIdleSeconds] = policy.startAfterIdleSeconds
        preferences[stopAfterBusySeconds] = policy.stopAfterBusySeconds
        preferences[requireUnmeteredNetwork] = policy.requireUnmeteredNetwork
        preferences[enhancedUsageAccess] = policy.enhancedUsageAccess
        preferences[requiresCharging] = policy.requiresCharging
        preferences[requiresDeviceIdle] = policy.requiresDeviceIdle
        preferences[minBatteryPercent] = policy.minBatteryPercent
    }

    private fun readScopes(preferences: Preferences): Set<BackupScopeKind> {
        val rawScopes = when {
            preferences.asMap().containsKey(selectedScopeIds) -> preferences[selectedScopeIds].orEmpty()
            else -> preferences[legacySelectedScopeKinds].orEmpty()
        }

        return rawScopes
            .mapNotNull { rawScope -> ContractAdapters.scopeKindFromStoredValue(rawScope) }
            .toSet()
    }
}

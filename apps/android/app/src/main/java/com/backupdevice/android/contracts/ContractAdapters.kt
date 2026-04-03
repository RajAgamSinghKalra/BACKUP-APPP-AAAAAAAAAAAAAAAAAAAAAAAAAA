package com.backupdevice.android.contracts

import com.backupdevice.contract.v1.BackupScopeKind
import com.backupdevice.contract.v1.IdlePolicy

data class ScopeOption(
    val kind: BackupScopeKind,
    val title: String,
    val description: String,
    val usesMediaPermission: Boolean = false,
    val usesStorageAccessFramework: Boolean = false,
)

enum class IdlePolicyPreset(
    val title: String,
    val description: String,
    val requiresCharging: Boolean,
    val requiresDeviceIdle: Boolean,
) {
    FLEXIBLE(
        title = "Flexible",
        description = "Run as soon as battery and storage conditions look healthy.",
        requiresCharging = false,
        requiresDeviceIdle = false,
    ),
    WHEN_CHARGING(
        title = "While charging",
        description = "Trade speed for stability and defer work until external power is connected.",
        requiresCharging = true,
        requiresDeviceIdle = false,
    ),
    CHARGING_AND_IDLE(
        title = "Charging + idle",
        description = "Reserve large backup windows for times when the device is both charging and inactive.",
        requiresCharging = true,
        requiresDeviceIdle = true,
    ),
}

object ContractAdapters {
    private const val defaultThresholdPercent = 50
    private const val defaultStartAfterIdleSeconds = 300
    private const val defaultStopAfterBusySeconds = 120
    private const val defaultMinBatteryPercent = 30

    val scopeOptions: List<ScopeOption> = listOf(
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
            title = "Photos",
            description = "Camera roll images, screenshots, and edited stills.",
            usesMediaPermission = true,
        ),
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_VIDEOS,
            title = "Videos",
            description = "Recorded clips, screen captures, and exported movies.",
            usesMediaPermission = true,
        ),
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_AUDIO,
            title = "Audio",
            description = "Voice notes, music, and other app-visible audio files.",
            usesMediaPermission = true,
        ),
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS,
            title = "Documents",
            description = "Files selected through the system document picker.",
            usesStorageAccessFramework = true,
        ),
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_DOWNLOADS,
            title = "Downloads",
            description = "User-managed files surfaced from the Downloads collection.",
            usesStorageAccessFramework = true,
        ),
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_CUSTOM_FOLDERS,
            title = "Custom folders",
            description = "User-picked folders surfaced through the Storage Access Framework.",
            usesStorageAccessFramework = true,
        ),
        ScopeOption(
            kind = BackupScopeKind.BACKUP_SCOPE_KIND_ALL_SHARED_STORAGE,
            title = "All shared storage",
            description = "Full shared storage coverage, including folders outside the default media collections.",
        ),
    )

    fun defaultScopeSelection(): Set<BackupScopeKind> = setOf(
        BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
        BackupScopeKind.BACKUP_SCOPE_KIND_VIDEOS,
        BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS,
    )

    fun defaultIdlePolicy(): IdlePolicy = buildIdlePolicy(
        preset = IdlePolicyPreset.CHARGING_AND_IDLE,
        requireUnmeteredNetwork = true,
        enhancedUsageAccess = false,
    )

    fun scopeOption(kind: BackupScopeKind): ScopeOption {
        return scopeOptions.firstOrNull { option -> option.kind == kind }
            ?: ScopeOption(
                kind = kind,
                title = kind.name,
                description = "Unrecognized scope from the shared contract.",
            )
    }

    fun scopeKindFromName(name: String?): BackupScopeKind? {
        if (name.isNullOrBlank()) {
            return null
        }

        return BackupScopeKind.values().firstOrNull { candidate -> candidate.name == name }
            ?.takeIf(::isSelectableScope)
    }

    fun scopeKindFromStoredValue(value: String?): BackupScopeKind? {
        if (value.isNullOrBlank()) {
            return null
        }

        return value.toIntOrNull()
            ?.let(::scopeKindFromId)
            ?: scopeKindFromName(value)
    }

    fun scopeKindFromId(id: Int): BackupScopeKind? {
        return BackupScopeKind.forNumber(id)?.takeIf(::isSelectableScope)
    }

    fun scopeStorageId(kind: BackupScopeKind): String = kind.getNumber().toString()

    fun orderedSelectedScopes(scopes: Set<BackupScopeKind>): List<BackupScopeKind> {
        return scopeOptions
            .map(ScopeOption::kind)
            .filter { kind -> kind in scopes }
    }

    fun selectedScopeTitles(scopes: Set<BackupScopeKind>): List<String> {
        return orderedSelectedScopes(scopes)
            .map { kind -> scopeOption(kind).title }
    }

    fun requiresMediaPermission(scopes: Set<BackupScopeKind>): Boolean {
        return scopes.any { scope -> scopeOption(scope).usesMediaPermission }
    }

    fun requiresDocumentPicker(scopes: Set<BackupScopeKind>): Boolean {
        return scopes.any { scope -> scopeOption(scope).usesStorageAccessFramework }
    }

    fun requiresAllFilesAccess(scopes: Set<BackupScopeKind>): Boolean {
        return BackupScopeKind.BACKUP_SCOPE_KIND_ALL_SHARED_STORAGE in scopes
    }

    fun buildIdlePolicy(
        preset: IdlePolicyPreset,
        requireUnmeteredNetwork: Boolean,
        enhancedUsageAccess: Boolean,
    ): IdlePolicy {
        return IdlePolicy.newBuilder()
            .setEnabled(true)
            .setCpuPercentThreshold(defaultThresholdPercent)
            .setGpuPercentThreshold(defaultThresholdPercent)
            .setMemoryPercentThreshold(defaultThresholdPercent)
            .setDrivePercentThreshold(defaultThresholdPercent)
            .setStartAfterIdleSeconds(defaultStartAfterIdleSeconds)
            .setStopAfterBusySeconds(defaultStopAfterBusySeconds)
            .setRequireUnmeteredNetwork(requireUnmeteredNetwork)
            .setEnhancedUsageAccess(enhancedUsageAccess)
            .setRequiresCharging(preset.requiresCharging)
            .setRequiresDeviceIdle(preset.requiresDeviceIdle)
            .setMinBatteryPercent(defaultMinBatteryPercent)
            .build()
    }

    fun idlePolicyPreset(policy: IdlePolicy): IdlePolicyPreset {
        return when {
            policy.requiresCharging && policy.requiresDeviceIdle -> IdlePolicyPreset.CHARGING_AND_IDLE
            policy.requiresCharging -> IdlePolicyPreset.WHEN_CHARGING
            else -> IdlePolicyPreset.FLEXIBLE
        }
    }

    fun withRequireUnmeteredNetwork(policy: IdlePolicy, enabled: Boolean): IdlePolicy {
        return policy.toBuilder()
            .setRequireUnmeteredNetwork(enabled)
            .build()
    }

    fun withEnhancedUsageAccess(policy: IdlePolicy, enabled: Boolean): IdlePolicy {
        return policy.toBuilder()
            .setEnhancedUsageAccess(enabled)
            .build()
    }

    private fun isSelectableScope(kind: BackupScopeKind): Boolean {
        return kind != BackupScopeKind.BACKUP_SCOPE_KIND_UNSPECIFIED &&
            kind != BackupScopeKind.UNRECOGNIZED
    }
}

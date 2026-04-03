package com.backupdevice.android.data

import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.contract.v1.BackupScopeKind
import com.backupdevice.contract.v1.IdlePolicy

data class BackupSettings(
    val selectedScopes: Set<BackupScopeKind> = ContractAdapters.defaultScopeSelection(),
    val idlePolicy: IdlePolicy = ContractAdapters.defaultIdlePolicy(),
) {
    val wifiOnly: Boolean
        get() = idlePolicy.requireUnmeteredNetwork

    val enhancedIdleDetection: Boolean
        get() = idlePolicy.enhancedUsageAccess

    val idlePolicyPreset: IdlePolicyPreset
        get() = ContractAdapters.idlePolicyPreset(idlePolicy)
}

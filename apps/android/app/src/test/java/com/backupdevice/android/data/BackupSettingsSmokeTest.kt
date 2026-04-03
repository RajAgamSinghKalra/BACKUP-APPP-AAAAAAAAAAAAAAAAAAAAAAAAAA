package com.backupdevice.android.data

import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.contract.v1.BackupScopeKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BackupSettingsSmokeTest {

    @Test
    fun defaultsStayConservativeAndUserSafe() {
        val settings = BackupSettings()

        assertEquals(ContractAdapters.defaultScopeSelection(), settings.selectedScopes)
        assertEquals(IdlePolicyPreset.CHARGING_AND_IDLE, settings.idlePolicyPreset)
        assertTrue(settings.wifiOnly)
        assertFalse(settings.enhancedIdleDetection)
    }

    @Test
    fun idlePolicyPresetMappingFollowsCanonicalFields() {
        assertEquals(
            IdlePolicyPreset.FLEXIBLE,
            ContractAdapters.idlePolicyPreset(
                ContractAdapters.buildIdlePolicy(
                    preset = IdlePolicyPreset.FLEXIBLE,
                    requireUnmeteredNetwork = true,
                    enhancedUsageAccess = false,
                ),
            ),
        )
        assertEquals(
            BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
            ContractAdapters.scopeKindFromStoredValue(BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS.name),
        )
        assertEquals(
            BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
            ContractAdapters.scopeKindFromStoredValue(
                ContractAdapters.scopeStorageId(BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS),
            ),
        )
        assertEquals(null, ContractAdapters.scopeKindFromStoredValue("not-a-scope"))
    }
}

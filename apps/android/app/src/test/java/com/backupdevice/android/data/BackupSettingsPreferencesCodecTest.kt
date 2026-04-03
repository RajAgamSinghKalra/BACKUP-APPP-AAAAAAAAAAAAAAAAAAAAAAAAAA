package com.backupdevice.android.data

import androidx.datastore.preferences.core.mutablePreferencesOf
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.contract.v1.BackupScopeKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BackupSettingsPreferencesCodecTest {

    @Test
    fun defaultsApplyWhenPreferencesAreEmpty() {
        val settings = BackupSettingsPreferencesCodec.fromPreferences(mutablePreferencesOf())

        assertEquals(ContractAdapters.defaultScopeSelection(), settings.selectedScopes)
        assertEquals(ContractAdapters.defaultIdlePolicy(), settings.idlePolicy)
    }

    @Test
    fun codecWritesCanonicalScopeIds() {
        val preferences = mutablePreferencesOf()
        val selectedScopes = setOf(
            BackupScopeKind.BACKUP_SCOPE_KIND_PHOTOS,
            BackupScopeKind.BACKUP_SCOPE_KIND_DOWNLOADS,
        )

        BackupSettingsPreferencesCodec.writeScopes(preferences, selectedScopes)

        assertEquals(
            selectedScopes.mapTo(linkedSetOf(), ContractAdapters::scopeStorageId),
            preferences[BackupSettingsPreferencesCodec.selectedScopeIds],
        )
        assertFalse(preferences.asMap().containsKey(BackupSettingsPreferencesCodec.legacySelectedScopeKinds))
    }

    @Test
    fun codecReadsLegacyScopeNamesForBackwardCompatibility() {
        val preferences = mutablePreferencesOf(
            BackupSettingsPreferencesCodec.legacySelectedScopeKinds to setOf(
                BackupScopeKind.BACKUP_SCOPE_KIND_AUDIO.name,
                BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS.name,
            ),
        )

        val settings = BackupSettingsPreferencesCodec.fromPreferences(preferences)

        assertEquals(
            setOf(
                BackupScopeKind.BACKUP_SCOPE_KIND_AUDIO,
                BackupScopeKind.BACKUP_SCOPE_KIND_DOCUMENTS,
            ),
            settings.selectedScopes,
        )
    }

    @Test
    fun idlePolicyFieldsRoundTripThroughPreferences() {
        val preferences = mutablePreferencesOf()
        val policy = ContractAdapters.buildIdlePolicy(
            preset = IdlePolicyPreset.FLEXIBLE,
            requireUnmeteredNetwork = false,
            enhancedUsageAccess = true,
        )

        BackupSettingsPreferencesCodec.writeIdlePolicy(preferences, policy)
        val restored = BackupSettingsPreferencesCodec.readIdlePolicy(preferences)

        assertEquals(policy, restored)
        assertTrue(restored.enhancedUsageAccess)
        assertFalse(restored.requireUnmeteredNetwork)
    }
}

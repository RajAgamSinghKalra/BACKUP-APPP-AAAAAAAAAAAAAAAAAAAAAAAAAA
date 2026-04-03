package com.backupdevice.android.data

import android.content.Context
import androidx.datastore.preferences.core.PreferenceDataStoreFactory
import androidx.datastore.preferences.core.edit
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.contract.v1.BackupScopeKind
import com.backupdevice.contract.v1.IdlePolicy
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import java.io.File

class BackupSettingsStore(
    private val context: Context,
) {
    private val dataStore = PreferenceDataStoreFactory.create(
        produceFile = {
            File(context.filesDir, SETTINGS_FILE)
        },
    )

    val settings: Flow<BackupSettings> = dataStore.data.map(BackupSettingsPreferencesCodec::fromPreferences)

    suspend fun toggleScope(scope: BackupScopeKind) {
        dataStore.edit { preferences ->
            val current = BackupSettingsPreferencesCodec.fromPreferences(preferences).selectedScopes.toMutableSet()
            if (!current.add(scope)) {
                current.remove(scope)
            }

            BackupSettingsPreferencesCodec.writeScopes(preferences, current)
        }
    }

    suspend fun setIdlePolicyPreset(preset: IdlePolicyPreset) {
        updateIdlePolicy { current ->
            ContractAdapters.buildIdlePolicy(
                preset = preset,
                requireUnmeteredNetwork = current.requireUnmeteredNetwork,
                enhancedUsageAccess = current.enhancedUsageAccess,
            )
        }
    }

    suspend fun setWifiOnly(enabled: Boolean) {
        updateIdlePolicy { current ->
            ContractAdapters.withRequireUnmeteredNetwork(current, enabled)
        }
    }

    suspend fun setEnhancedIdleDetection(enabled: Boolean) {
        updateIdlePolicy { current ->
            ContractAdapters.withEnhancedUsageAccess(current, enabled)
        }
    }

    suspend fun snapshot(): BackupSettings = settings.first()

    private suspend fun updateIdlePolicy(transform: (IdlePolicy) -> IdlePolicy) {
        dataStore.edit { preferences ->
            BackupSettingsPreferencesCodec.writeIdlePolicy(
                preferences,
                transform(BackupSettingsPreferencesCodec.readIdlePolicy(preferences)),
            )
        }
    }

    private companion object {
        const val SETTINGS_FILE = "backup_device.preferences_pb"
    }
}

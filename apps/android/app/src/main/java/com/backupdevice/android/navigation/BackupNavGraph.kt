package com.backupdevice.android.navigation

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.android.ui.screens.BackupScopeSelectionScreen
import com.backupdevice.android.ui.screens.SettingsScreen
import com.backupdevice.contract.v1.BackupScopeKind

@Composable
fun BackupNavGraph(
    navController: NavHostController,
    selectedScopes: Set<BackupScopeKind>,
    onScopeToggle: (BackupScopeKind) -> Unit,
    idlePolicyPreset: IdlePolicyPreset,
    onIdlePolicySelected: (IdlePolicyPreset) -> Unit,
    wifiOnly: Boolean,
    onWifiOnlyChanged: (Boolean) -> Unit,
    enhancedIdleDetection: Boolean,
    onEnhancedIdleDetectionChanged: (Boolean) -> Unit,
    onRunBackupNow: () -> Unit,
    modifier: Modifier = Modifier,
) {
    NavHost(
        navController = navController,
        startDestination = AppDestination.ScopeSelection.route,
        modifier = modifier.fillMaxSize(),
    ) {
        composable(AppDestination.ScopeSelection.route) {
            BackupScopeSelectionScreen(
                selectedScopes = selectedScopes,
                onScopeToggle = onScopeToggle,
            )
        }

        composable(AppDestination.Settings.route) {
            SettingsScreen(
                selectedScopes = selectedScopes,
                idlePolicyPreset = idlePolicyPreset,
                onIdlePolicySelected = onIdlePolicySelected,
                wifiOnly = wifiOnly,
                onWifiOnlyChanged = onWifiOnlyChanged,
                enhancedIdleDetection = enhancedIdleDetection,
                onEnhancedIdleDetectionChanged = onEnhancedIdleDetectionChanged,
                onRunBackupNow = onRunBackupNow,
            )
        }
    }
}

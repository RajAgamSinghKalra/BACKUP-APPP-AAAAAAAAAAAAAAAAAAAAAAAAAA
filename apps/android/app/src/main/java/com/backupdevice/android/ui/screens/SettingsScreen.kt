package com.backupdevice.android.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.IdlePolicyPreset
import com.backupdevice.android.permissions.PermissionHelper
import com.backupdevice.android.ui.theme.BackupDeviceTheme
import com.backupdevice.contract.v1.BackupScopeKind

@Composable
fun SettingsScreen(
    selectedScopes: Set<BackupScopeKind>,
    idlePolicyPreset: IdlePolicyPreset,
    onIdlePolicySelected: (IdlePolicyPreset) -> Unit,
    wifiOnly: Boolean,
    onWifiOnlyChanged: (Boolean) -> Unit,
    enhancedIdleDetection: Boolean,
    onEnhancedIdleDetectionChanged: (Boolean) -> Unit,
    onRunBackupNow: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val permissionPlan = remember(selectedScopes, enhancedIdleDetection) {
        PermissionHelper.buildPermissionPlan(selectedScopes, enhancedIdleDetection)
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            text = "Tune how background backups should behave now that Android settings persist the canonical shared idle-policy contract.",
            style = MaterialTheme.typography.bodyLarge,
        )

        Card(
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Idle policy",
                    style = MaterialTheme.typography.titleLarge,
                )

                IdlePolicyPreset.entries.forEach { option ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .selectable(
                                selected = idlePolicyPreset == option,
                                onClick = { onIdlePolicySelected(option) },
                                role = Role.RadioButton,
                            )
                            .padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        RadioButton(
                            selected = idlePolicyPreset == option,
                            onClick = null,
                        )
                        Column(
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(
                                text = option.title,
                                style = MaterialTheme.typography.titleMedium,
                            )
                            Text(
                                text = option.description,
                                style = MaterialTheme.typography.bodyMedium,
                            )
                        }
                    }
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Unmetered network only",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = "This toggle updates the canonical idle policy instead of a separate Android-only preference.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Switch(
                        checked = wifiOnly,
                        onCheckedChange = onWifiOnlyChanged,
                    )
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Enhanced idle detection",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = "Usage Access now toggles the canonical shared idle-policy field used by later scheduling and transport work.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Switch(
                        checked = enhancedIdleDetection,
                        onCheckedChange = onEnhancedIdleDetectionChanged,
                    )
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Access plan",
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    text = "Selected scopes: ${ContractAdapters.selectedScopeTitles(selectedScopes).joinToString()}",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    text = if (permissionPlan.runtimePermissions.isEmpty()) {
                        "Runtime permissions: no direct media permission required yet."
                    } else {
                        "Runtime permissions: ${permissionPlan.runtimePermissions.joinToString()}"
                    },
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    text = if (permissionPlan.requiresDocumentPicker) {
                        "Document picker: required for document-style scopes."
                    } else {
                        "Document picker: not required by the current selection."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                )
                if (permissionPlan.requiresAllFilesAccess) {
                    Text(
                        text = "All files access: required for the full shared-storage scope and must be justified during Play review.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                if (permissionPlan.requiresUsageAccess) {
                    Text(
                        text = "Usage access: required for enhanced idle detection and requested through system special access settings.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                if (permissionPlan.requiresNotificationPermission) {
                    Text(
                        text = "Notifications: request POST_NOTIFICATIONS if you surface background progress.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Worker handoff",
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    text = "The WorkManager worker now receives canonical scope ids and structured idle-policy fields, so the next transport phase can consume the same contract shape as the desktop and Rust core.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Button(
                    onClick = onRunBackupNow,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(text = "Schedule backup now")
                }
            }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun SettingsScreenPreview() {
    BackupDeviceTheme {
        SettingsScreen(
            selectedScopes = ContractAdapters.defaultScopeSelection(),
            idlePolicyPreset = IdlePolicyPreset.CHARGING_AND_IDLE,
            onIdlePolicySelected = {},
            wifiOnly = true,
            onWifiOnlyChanged = {},
            enhancedIdleDetection = false,
            onEnhancedIdleDetectionChanged = {},
            onRunBackupNow = {},
        )
    }
}

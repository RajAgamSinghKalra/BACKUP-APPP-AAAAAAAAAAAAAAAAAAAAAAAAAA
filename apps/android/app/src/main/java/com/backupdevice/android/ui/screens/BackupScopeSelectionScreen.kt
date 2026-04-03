package com.backupdevice.android.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.backupdevice.android.contracts.ContractAdapters
import com.backupdevice.android.contracts.ScopeOption
import com.backupdevice.android.ui.theme.BackupDeviceTheme
import com.backupdevice.contract.v1.BackupScopeKind

@Composable
fun BackupScopeSelectionScreen(
    selectedScopes: Set<BackupScopeKind>,
    onScopeToggle: (BackupScopeKind) -> Unit,
    modifier: Modifier = Modifier,
) {
    val orderedSelection = ContractAdapters.orderedSelectedScopes(selectedScopes)

    LazyColumn(
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item {
            Column(
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Choose what this device should protect",
                    style = MaterialTheme.typography.headlineSmall,
                )
                Text(
                    text = "Selections now map directly to the shared backup contract so Android, desktop, and the Rust core can agree on backup scope semantics.",
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
        }

        items(
            items = ContractAdapters.scopeOptions,
            key = { option -> option.kind.name },
        ) { option ->
            ScopeCard(
                option = option,
                selected = option.kind in selectedScopes,
                onClick = { onScopeToggle(option.kind) },
            )
        }

        item {
            Card(
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Current selection",
                        style = MaterialTheme.typography.titleLarge,
                    )
                    Text(
                        text = if (orderedSelection.isEmpty()) {
                            "No scopes selected yet."
                        } else {
                            ContractAdapters.selectedScopeTitles(selectedScopes).joinToString()
                        },
                        style = MaterialTheme.typography.bodyLarge,
                    )
                }
            }
        }
    }
}

@Composable
private fun ScopeCard(
    option: ScopeOption,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 104.dp)
            .clickable(onClick = onClick),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Checkbox(
                    checked = selected,
                    onCheckedChange = null,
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

            val accessHint = when {
                option.usesMediaPermission -> "Requires media library permission."
                option.usesStorageAccessFramework -> "Requires user-picked document access."
                option.kind == BackupScopeKind.BACKUP_SCOPE_KIND_ALL_SHARED_STORAGE -> "Requires optional all-files access approval."
                else -> "No special access needed."
            }

            Text(
                text = accessHint,
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.primary,
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun BackupScopeSelectionScreenPreview() {
    BackupDeviceTheme {
        BackupScopeSelectionScreen(
            selectedScopes = ContractAdapters.defaultScopeSelection(),
            onScopeToggle = {},
        )
    }
}

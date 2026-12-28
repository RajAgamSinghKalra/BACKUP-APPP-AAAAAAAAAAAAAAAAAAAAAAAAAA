package com.backupdevice.android.ui

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.backupdevice.android.BackupDeviceApplication
import com.backupdevice.android.data.BackupSettings
import com.backupdevice.android.navigation.AppDestination
import com.backupdevice.android.navigation.BackupNavGraph
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BackupDeviceApp() {
    val application = LocalContext.current.applicationContext as BackupDeviceApplication
    val navController = rememberNavController()
    val coroutineScope = rememberCoroutineScope()
    val settings by application.settingsStore.settings.collectAsState(initial = BackupSettings())

    val navBackStackEntry by navController.currentBackStackEntryAsState()
    val currentDestination = AppDestination.fromRoute(navBackStackEntry?.destination?.route)

    Scaffold(
        topBar = {
            CenterAlignedTopAppBar(
                title = {
                    Text(text = currentDestination.title)
                },
            )
        },
        bottomBar = {
            NavigationBar {
                AppDestination.topLevelDestinations.forEach { destination ->
                    val isSelected = currentDestination.route == destination.route
                    NavigationBarItem(
                        modifier = Modifier.testTag("destination-${destination.route}"),
                        selected = isSelected,
                        onClick = {
                            if (!isSelected) {
                                navController.navigate(destination.route) {
                                    launchSingleTop = true
                                    restoreState = true
                                    popUpTo(navController.graph.findStartDestination().id) {
                                        saveState = true
                                    }
                                }
                            }
                        },
                        icon = {
                            Icon(
                                painter = painterResource(id = destination.iconRes),
                                contentDescription = destination.title,
                            )
                        },
                        label = {
                            Text(text = destination.title)
                        },
                    )
                }
            }
        },
    ) { innerPadding ->
        BackupNavGraph(
            navController = navController,
            selectedScopes = settings.selectedScopes,
            onScopeToggle = { selectedScope ->
                coroutineScope.launch {
                    application.settingsStore.toggleScope(selectedScope)
                }
            },
            idlePolicyPreset = settings.idlePolicyPreset,
            onIdlePolicySelected = {
                coroutineScope.launch {
                    application.settingsStore.setIdlePolicyPreset(it)
                }
            },
            wifiOnly = settings.wifiOnly,
            onWifiOnlyChanged = {
                coroutineScope.launch {
                    application.settingsStore.setWifiOnly(it)
                }
            },
            enhancedIdleDetection = settings.enhancedIdleDetection,
            onEnhancedIdleDetectionChanged = {
                coroutineScope.launch {
                    application.settingsStore.setEnhancedIdleDetection(it)
                }
            },
            onRunBackupNow = {
                coroutineScope.launch {
                    application.backupScheduler.scheduleImmediateBackup()
                }
            },
            modifier = Modifier.padding(innerPadding),
        )
    }
}

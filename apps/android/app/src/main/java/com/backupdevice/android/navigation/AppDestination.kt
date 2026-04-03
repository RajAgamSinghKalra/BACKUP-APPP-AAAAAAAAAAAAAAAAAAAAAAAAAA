package com.backupdevice.android.navigation

sealed class AppDestination(
    val route: String,
    val title: String,
    val iconRes: Int,
) {
    data object ScopeSelection : AppDestination(
        route = "scope_selection",
        title = "Scopes",
        iconRes = android.R.drawable.ic_menu_agenda,
    )

    data object Settings : AppDestination(
        route = "settings",
        title = "Settings",
        iconRes = android.R.drawable.ic_menu_manage,
    )

    companion object {
        val topLevelDestinations: List<AppDestination> = listOf(ScopeSelection, Settings)

        fun fromRoute(route: String?): AppDestination {
            return topLevelDestinations.firstOrNull { it.route == route } ?: ScopeSelection
        }
    }
}


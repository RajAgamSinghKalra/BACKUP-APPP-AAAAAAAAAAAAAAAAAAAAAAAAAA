package com.backupdevice.android.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable

private val LightColorScheme = lightColorScheme(
    primary = StormBlue,
    secondary = SlateBlue,
    tertiary = SandAccent,
    background = CanvasLight,
    surface = SurfaceLight,
)

private val DarkColorScheme = darkColorScheme(
    primary = StormBlueDark,
    secondary = SlateBlueDark,
    tertiary = SandAccentDark,
    background = CanvasDark,
    surface = SurfaceDark,
)

@Composable
fun BackupDeviceTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColorScheme else LightColorScheme,
        typography = BackupTypography,
        content = content,
    )
}


package com.copledot.monodrop.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val MonoDarkScheme = darkColorScheme(
    primary = Color(0xFFF6F6F4),
    onPrimary = Color(0xFF0C0C0E),
    background = Color(0xFF0C0C0E),
    onBackground = Color(0xFFF6F6F4),
    surface = Color(0xFF141417),
    onSurface = Color(0xFFF6F6F4),
    surfaceVariant = Color(0xFF1C1C20),
    onSurfaceVariant = Color(0xFF98989E),
    outline = Color(0xFF2C2C32),
    secondary = Color(0xFF4ADE80),
    error = Color(0xFFF87171)
)

val MonoLightScheme = lightColorScheme(
    primary = Color(0xFF121214),
    onPrimary = Color(0xFFFAFAF8),
    background = Color(0xFFF5F5F3),
    onBackground = Color(0xFF121214),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF121214),
    surfaceVariant = Color(0xFFF0F0EC),
    onSurfaceVariant = Color(0xFF626266),
    outline = Color(0xFFE0E0DA),
    secondary = Color(0xFF15803D),
    error = Color(0xFFB91C1C)
)

@Composable
fun MonoDropTheme(
    darkTheme: Boolean,
    content: @Composable () -> Unit
) {
    MaterialTheme(
        colorScheme = if (darkTheme) MonoDarkScheme else MonoLightScheme,
        content = content
    )
}

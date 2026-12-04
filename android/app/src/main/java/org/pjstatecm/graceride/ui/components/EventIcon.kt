package org.pjstatecm.graceride.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Event
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import coil.request.ImageRequest

object EventIcons {
    val PRESET_KEYS: Set<String> = setOf(
        "church",
        "bookOpen",
        "music",
        "flame",
        "heartHandshake",
        "sparkles",
        "utensils",
        "coffee",
        "cake",
        "users",
        "gift",
        "home",
        "trophy",
        "footprints",
        "waves",
        "bike",
        "tent",
        "mountain",
        "dumbbell",
        "target",
        "gamepad",
        "film",
        "camera",
        "bus",
        "baby",
        "calendar",
        "sun",
        "moon",
    )

    val DEFAULT_KIND_ICON: Map<String, String> = mapOf(
        "badminton" to "trophy",
        "bowling" to "target",
        "kayak" to "waves",
        "walk" to "footprints",
        "other" to "sparkles",
    )

    fun assetUri(icon: String?, kind: String = ""): String? {
        val trimmed = icon?.trim().orEmpty()
        if (trimmed in PRESET_KEYS) {
            return "file:///android_asset/icons/events/$trimmed.webp"
        }
        if (trimmed.isNotEmpty()) {
            val isAsciiPresetKey = trimmed.length >= 3 && trimmed.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it == '_' || it == '-' }
            return if (isAsciiPresetKey) {
                val fallbackKey = DEFAULT_KIND_ICON[kind] ?: "calendar"
                "file:///android_asset/icons/events/$fallbackKey.webp"
            } else {
                null
            }
        }
        val fallbackKey = DEFAULT_KIND_ICON[kind] ?: "calendar"
        return "file:///android_asset/icons/events/$fallbackKey.webp"
    }
}

@Composable
fun EventIcon(
    icon: String?,
    modifier: Modifier = Modifier,
    kind: String = "",
    size: Dp = 22.dp,
) {
    val assetUri = remember(icon, kind) { EventIcons.assetUri(icon, kind) }
    val density = LocalDensity.current
    val emojiSize = remember(size, density.density, density.fontScale) {
        with(density) { (size * 0.72f).coerceAtLeast(12.dp).toSp() }
    }
    if (assetUri != null) {
        val context = LocalContext.current
        var loadFailed by remember(assetUri) { mutableStateOf(false) }
        if (loadFailed) {
            Icon(
                imageVector = Icons.Outlined.Event,
                contentDescription = null,
                tint = LocalContentColor.current,
                modifier = modifier.size(size),
            )
        } else {
            val request = remember(context, assetUri) {
                ImageRequest.Builder(context)
                    .data(assetUri)
                    .crossfade(false)
                    .build()
            }
            AsyncImage(
                model = request,
                contentDescription = null,
                contentScale = ContentScale.Fit,
                onError = { loadFailed = true },
                modifier = modifier.size(size),
            )
        }
    } else {
        Box(
            modifier = modifier.size(size),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = icon?.trim().orEmpty(),
                fontSize = emojiSize,
                maxLines = 1,
            )
        }
    }
}

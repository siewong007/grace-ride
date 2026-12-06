package org.pjstatecm.graceride.ui

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.outlined.Map
import androidx.compose.material.icons.outlined.Navigation
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import androidx.core.graphics.drawable.toBitmap
import coil.Coil
import coil.request.ImageRequest
import coil.request.SuccessResult
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.ui.window.DialogWindowProvider
import androidx.compose.ui.window.SecureFlagPolicy
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.ui.theme.Spacing

/** Preferred turn-by-turn navigation provider for drivers. */
enum class NavProvider(val key: String) {
    ASK("ask"),
    WAZE("waze"),
    GOOGLE_MAPS("google"),
    ;

    companion object {
        fun fromKey(raw: String?): NavProvider = entries.firstOrNull { it.key == raw } ?: ASK
    }
}

private data class PendingNavTarget(
    val lat: Double?,
    val lng: Double?,
    val query: String,
)

/** Launch the system dialer pre-filled with [phone] without requiring CALL_PHONE permission. */
fun dialPhone(context: Context, phone: String) {
    val cleaned = buildString {
        phone.trim().forEachIndexed { idx, ch ->
            if (ch.isDigit() || (ch == '+' && idx == 0)) append(ch)
        }
    }
    if (cleaned.none { it.isDigit() }) return
    val intent = Intent(Intent.ACTION_DIAL, "tel:$cleaned".toUri()).apply {
        if (context !is Activity) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
    try {
        context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        // No dialer activity available on this device.
    } catch (_: SecurityException) {
        // Dialer launch disallowed by policy.
    }
}

private fun isValidMapCoordinate(lat: Double?, lng: Double?): Boolean =
    lat != null && lng != null &&
        lat.isFinite() && lng.isFinite() &&
        lat in -90.0..90.0 && lng in -180.0..180.0 &&
        !(lat == 0.0 && lng == 0.0)

private fun isPackageInstalled(context: Context, packageName: String): Boolean =
    runCatching {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.packageManager.getPackageInfo(packageName, PackageManager.PackageInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            context.packageManager.getPackageInfo(packageName, 0)
        }
        true
    }.getOrDefault(false)

/** Launch Waze turn-by-turn navigation, falling back to `waze.com/ul` in web/browser. */
fun openInWaze(context: Context, lat: Double?, lng: Double?, query: String) {
    val trimmed = query.trim()
    val hasCoords = isValidMapCoordinate(lat, lng)
    val wazeUri = when {
        hasCoords -> "waze://?ll=$lat,$lng&navigate=yes"
        trimmed.isNotEmpty() -> "waze://?q=${Uri.encode(trimmed)}&navigate=yes"
        else -> return
    }
    val intent = Intent(Intent.ACTION_VIEW, wazeUri.toUri()).apply {
        if (context !is Activity) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
    try {
        context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        val webUrl = when {
            hasCoords -> "https://waze.com/ul?ll=$lat,$lng&navigate=yes"
            else -> "https://waze.com/ul?q=${Uri.encode(trimmed)}&navigate=yes"
        }
        openInWebApp(context, webUrl)
    } catch (_: SecurityException) {
        // Cross-app launch disallowed by policy.
    }
}

/** Launch Google Maps turn-by-turn navigation, falling back to [openInMaps]. */
fun openInGoogleMaps(context: Context, lat: Double?, lng: Double?, query: String) {
    val trimmed = query.trim()
    val hasCoords = isValidMapCoordinate(lat, lng)
    val target = when {
        hasCoords -> "google.navigation:q=$lat,$lng"
        trimmed.isNotEmpty() -> "google.navigation:q=${Uri.encode(trimmed)}"
        else -> return
    }
    val intent = Intent(Intent.ACTION_VIEW, target.toUri()).apply {
        if (context !is Activity) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
    try {
        context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        val fallback = if (hasCoords) "$lat,$lng" else trimmed
        openInMaps(context, fallback)
    } catch (_: SecurityException) {
        // Cross-app launch disallowed by policy.
    }
}

/** Launch navigation for ([lat], [lng]) or [query] using [provider]. */
fun openInNavigation(
    context: Context,
    lat: Double?,
    lng: Double?,
    query: String,
    provider: NavProvider = NavProvider.GOOGLE_MAPS,
) {
    when (provider) {
        NavProvider.WAZE -> openInWaze(context, lat, lng, query)
        NavProvider.GOOGLE_MAPS, NavProvider.ASK -> openInGoogleMaps(context, lat, lng, query)
    }
}

/**
 * Returns a navigation callback that respects the user's saved [AppContainer.navAppPref],
 * or opens a clean minimalist Waze vs. Google Maps chooser sheet when set to `"ask"`.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberSmartNavigator(container: AppContainer): (Double?, Double?, String) -> Unit {
    val context = LocalContext.current
    val view = LocalView.current
    val prefRaw by container.navAppPref.collectAsStateWithLifecycle()
    val pref = NavProvider.fromKey(prefRaw)
    var pendingTarget by remember { mutableStateOf<PendingNavTarget?>(null) }

    pendingTarget?.let { target ->
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        var rememberChoice by remember(target) { mutableStateOf(true) }
        val wazeInstalled = remember(context) { isPackageInstalled(context, "com.waze") }
        val mapsInstalled = remember(context) { isPackageInstalled(context, "com.google.android.apps.maps") }
        ModalBottomSheet(
            onDismissRequest = { pendingTarget = null },
            sheetState = sheetState,
            containerColor = MaterialTheme.colorScheme.surface,
        ) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = Spacing.sm, vertical = Spacing.sm),
                verticalArrangement = Arrangement.spacedBy(Spacing.sm),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        stringResource(R.string.nav_chooser_title),
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    if (target.query.isNotBlank()) {
                        Text(
                            target.query,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column {
                        NavOptionRow(
                            title = stringResource(R.string.nav_app_waze),
                            subtitle = stringResource(
                                if (wazeInstalled) R.string.nav_app_installed else R.string.nav_waze_subtitle,
                            ),
                            icon = Icons.Outlined.Navigation,
                            onClick = {
                                UiHaptics.confirm(view)
                                if (rememberChoice) container.setNavAppPref(NavProvider.WAZE.key)
                                openInWaze(context, target.lat, target.lng, target.query)
                                pendingTarget = null
                            },
                        )
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        NavOptionRow(
                            title = stringResource(R.string.nav_app_google),
                            subtitle = stringResource(
                                if (mapsInstalled) R.string.nav_app_installed else R.string.nav_google_subtitle,
                            ),
                            icon = Icons.Outlined.Map,
                            onClick = {
                                UiHaptics.confirm(view)
                                if (rememberChoice) container.setNavAppPref(NavProvider.GOOGLE_MAPS.key)
                                openInGoogleMaps(context, target.lat, target.lng, target.query)
                                pendingTarget = null
                            },
                        )
                    }
                }
                Row(
                    Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = 48.dp)
                        .toggleable(
                            value = rememberChoice,
                            role = Role.Checkbox,
                            onValueChange = {
                                UiHaptics.tick(view)
                                rememberChoice = it
                            },
                        )
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                ) {
                    Checkbox(checked = rememberChoice, onCheckedChange = null)
                    Text(
                        stringResource(R.string.nav_remember_choice),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                OutlinedButton(
                    onClick = { pendingTarget = null },
                    modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp),
                ) {
                    Text(stringResource(R.string.common_cancel))
                }
                Spacer(Modifier.height(Spacing.xs))
            }
        }
    }

    return remember(pref, context) {
        { lat, lng, query ->
            when (pref) {
                NavProvider.WAZE -> openInWaze(context, lat, lng, query)
                NavProvider.GOOGLE_MAPS -> openInGoogleMaps(context, lat, lng, query)
                NavProvider.ASK -> pendingTarget = PendingNavTarget(lat, lng, query)
            }
        }
    }
}

@Composable
private fun NavOptionRow(
    title: String,
    subtitle: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    onClick: () -> Unit,
) {
    Surface(onClick = onClick, color = Color.Transparent) {
        Row(
            Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 56.dp)
                .padding(horizontal = Spacing.sm, vertical = Spacing.xs),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Spacing.sm),
        ) {
            Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
                Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Icon(
                Icons.Outlined.ChevronRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** Open [query] in the native maps app, falling back to OpenStreetMap in the browser. */
fun openInMaps(context: Context, query: String) {
    val trimmed = query.trim()
    if (trimmed.isEmpty()) return
    val intent = Intent(Intent.ACTION_VIEW, "geo:0,0?q=${Uri.encode(trimmed)}".toUri()).apply {
        if (context !is Activity) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
    try {
        context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        openInWebApp(context, "https://www.openstreetmap.org/search?query=${Uri.encode(trimmed)}")
    } catch (_: SecurityException) {
        // Cross-app launch disallowed by policy.
    }
}

/** Launch the system share sheet for plain [text] (e.g. invite links). */
fun shareText(
    context: Context,
    text: String,
    subject: String? = null,
    chooserTitle: String? = null,
) {
    if (text.isBlank()) return
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, text)
        if (!subject.isNullOrBlank()) {
            putExtra(Intent.EXTRA_SUBJECT, subject)
        }
    }
    val chooser = Intent.createChooser(send, chooserTitle).apply {
        if (context !is android.app.Activity) {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }
    try {
        context.startActivity(chooser)
    } catch (_: ActivityNotFoundException) {
        // No share target available on this device.
    } catch (_: SecurityException) {
        // Cross-app launch disallowed by policy.
    }
}

/** Copy plain [text] to the system clipboard and return true if the service accepted it. */
fun copyToClipboard(context: Context, label: String, text: String, sensitive: Boolean = false): Boolean =
    runCatching {
        val cm = context.getSystemService(ClipboardManager::class.java) ?: return false
        val clip = ClipData.newPlainText(label, text).apply {
            if (sensitive && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                description.extras = (description.extras ?: android.os.PersistableBundle()).apply {
                    putBoolean(android.content.ClipDescription.EXTRA_IS_SENSITIVE, true)
                }
            }
        }
        cm.setPrimaryClip(clip)
        true
    }.getOrDefault(false)

private tailrec fun Context.findWindowActivity(): android.app.Activity? = when (this) {
    is android.app.Activity -> this
    is android.content.ContextWrapper -> baseContext?.findWindowActivity()
    else -> null
}

private object SecureWindowRegistry {
    private val counts = java.util.WeakHashMap<android.view.Window, Int>()

    @Synchronized
    fun acquire(window: android.view.Window) {
        val next = (counts[window] ?: 0) + 1
        counts[window] = next
        if (next == 1) {
            window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    @Synchronized
    fun release(window: android.view.Window) {
        val prev = counts[window] ?: return
        val next = (prev - 1).coerceAtLeast(0)
        if (next == 0) {
            counts.remove(window)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
            }
        } else {
            counts[window] = next
        }
    }
}

/**
 * Ref-counted `FLAG_SECURE` window guard for screens and sheets displaying or accepting
 * sensitive PII, home addresses, pass/check-in codes, or unlock credentials.
 */
@Composable
fun SecureScreenEffect() {
    val context = LocalContext.current
    androidx.compose.runtime.DisposableEffect(context) {
        val window = context.findWindowActivity()?.window
        if (window != null) {
            SecureWindowRegistry.acquire(window)
        }
        onDispose {
            if (window != null) {
                SecureWindowRegistry.release(window)
            }
        }
    }
}

/** [DialogProperties] enforcing `FLAG_SECURE` on dialog windows (including on API 33+). */
fun secureDialogProperties(
    dismissOnBackPress: Boolean = true,
    dismissOnClickOutside: Boolean = true,
    usePlatformDefaultWidth: Boolean = true,
    decorFitsSystemWindows: Boolean = true,
): DialogProperties = DialogProperties(
    dismissOnBackPress = dismissOnBackPress,
    dismissOnClickOutside = dismissOnClickOutside,
    securePolicy = SecureFlagPolicy.SecureOn,
    usePlatformDefaultWidth = usePlatformDefaultWidth,
    decorFitsSystemWindows = decorFitsSystemWindows,
)

/** Applies ref-counted `FLAG_SECURE` to the enclosing `DialogWindowProvider` (ModalBottomSheet / Dialog). */
@Composable
fun SecureModalSheetEffect() {
    val view = LocalView.current
    androidx.compose.runtime.DisposableEffect(view) {
        val window = (view.parent as? DialogWindowProvider)?.window
        if (window != null) {
            SecureWindowRegistry.acquire(window)
        }
        onDispose {
            if (window != null) {
                SecureWindowRegistry.release(window)
            }
        }
    }
}

/** Tactile feedback helpers for state transitions, steppers, and confirmation actions. */
object UiHaptics {
    fun tick(view: View) {
        view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
    }

    fun confirm(view: View) {
        val code = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            HapticFeedbackConstants.CONFIRM
        } else {
            HapticFeedbackConstants.VIRTUAL_KEY
        }
        view.performHapticFeedback(code)
    }

    fun reject(view: View) {
        val code = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            HapticFeedbackConstants.REJECT
        } else {
            HapticFeedbackConstants.LONG_PRESS
        }
        view.performHapticFeedback(code)
    }

    fun tap(view: View) {
        view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
    }
}

/**
 * Fetches an authenticated image URL through Coil's cookie-enabled [ImageLoader] and
 * inserts it into the system Pictures/GraceRide gallery via [MediaStore].
 */
suspend fun saveImageUrlToGallery(
    context: Context,
    url: String,
    filenameBase: String,
): Boolean = withContext(Dispatchers.IO) {
    try {
        val loader = Coil.imageLoader(context)
        val req = ImageRequest.Builder(context)
            .data(url)
            .allowHardware(false)
            .build()
        val result = loader.execute(req) as? SuccessResult ?: return@withContext false
        val bmp = result.drawable.toBitmap()
        val safeName = filenameBase
            .replace(Regex("[^A-Za-z0-9._-]"), "_")
            .ifBlank { "graceride_qr" }
            .let { if (it.endsWith(".png", ignoreCase = true)) it else "$it.png" }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q &&
            androidx.core.content.ContextCompat.checkSelfPermission(
                context,
                android.Manifest.permission.WRITE_EXTERNAL_STORAGE,
            ) != android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            // Pre-API 29 without legacy storage permission: avoid SecurityException crash on MediaStore insert.
            return@withContext false
        }
        val resolver = context.contentResolver
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, safeName)
            put(MediaStore.Images.Media.MIME_TYPE, "image/png")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/GraceRide")
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
        }
        val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            ?: return@withContext false
        try {
            val wrote = resolver.openOutputStream(uri)?.use { out ->
                bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            } ?: false
            if (!wrote) {
                resolver.delete(uri, null, null)
                return@withContext false
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val done = ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }
                resolver.update(uri, done, null, null)
            }
            true
        } catch (t: Throwable) {
            resolver.delete(uri, null, null)
            throw t
        }
    } catch (ce: kotlinx.coroutines.CancellationException) {
        throw ce
    } catch (_: Throwable) {
        false
    }
}

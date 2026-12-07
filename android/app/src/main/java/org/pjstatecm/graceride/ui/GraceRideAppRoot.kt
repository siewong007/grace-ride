package org.pjstatecm.graceride.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.withContext
import org.pjstatecm.graceride.MainActivity
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.runSuspendCatching
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.notifications.NotificationHelper
import org.pjstatecm.graceride.notifications.PushTokenRegistrar
import org.pjstatecm.graceride.notifications.RealtimeStreamClient
import org.pjstatecm.graceride.ui.screens.login.BiometricGateScreen
import org.pjstatecm.graceride.ui.screens.login.LoginScreen
import org.pjstatecm.graceride.ui.screens.login.PendingScreen
import org.pjstatecm.graceride.ui.screens.login.TermsScreen
import org.pjstatecm.graceride.ui.screens.login.UnlockScreen
import org.pjstatecm.graceride.ui.shell.GraceRideWebShell

@Composable
fun GraceRideAppRoot(
    container: AppContainer,
    pendingDeepLink: MutableStateFlow<String?>? = null,
    pendingNotifItemId: MutableStateFlow<Long?>? = null,
) {
    val authState by container.auth.state.collectAsStateWithLifecycle()
    val biometricEnrollment by container.biometric.enrollment.collectAsStateWithLifecycle()
    val biometricAppUnlocked by container.biometric.appUnlocked.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val resources = LocalResources.current
    val notifPermLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }

    LaunchedEffect(Unit) { container.auth.refresh() }

    // Sync dynamic app shortcut, push tokens, and notification preferences once unlocked.
    val syncKey = (authState as? AuthState.SignedIn)?.let {
        Triple(it.me.id, it.me.termsAccepted, it.me.can("drive"))
    }
    LaunchedEffect(syncKey, biometricEnrollment?.userId, biometricAppUnlocked) {
        val signedIn = authState as? AuthState.SignedIn ?: run {
            withContext(Dispatchers.IO) {
                runCatching { ShortcutManagerCompat.removeDynamicShortcuts(context, listOf("drive_hub")) }
            }
            return@LaunchedEffect
        }
        if (!signedIn.me.termsAccepted) return@LaunchedEffect
        if (biometricEnrollment?.userId == signedIn.me.id && !biometricAppUnlocked) {
            return@LaunchedEffect
        }
        withContext(Dispatchers.IO) {
            if (signedIn.me.can("drive")) {
                val intent = android.content.Intent(
                    android.content.Intent.ACTION_VIEW,
                    "graceride://open/drive".toUri(),
                    context,
                    MainActivity::class.java,
                )
                val shortcut = ShortcutInfoCompat.Builder(context, "drive_hub")
                    .setShortLabel(resources.getString(R.string.shortcut_drive_short))
                    .setLongLabel(resources.getString(R.string.shortcut_drive_long))
                    .setIcon(IconCompat.createWithResource(context, R.drawable.ic_launcher_monochrome))
                    .setIntent(intent)
                    .build()
                runCatching { ShortcutManagerCompat.pushDynamicShortcut(context, shortcut) }
            } else {
                runCatching { ShortcutManagerCompat.removeDynamicShortcuts(context, listOf("drive_hub")) }
            }
            runSuspendCatching {
                val prefs = container.community.notificationPrefs()
                RealtimeStreamClient.writeCachedPrefs(container.secureStore, prefs)
            }
            runSuspendCatching {
                PushTokenRegistrar.syncIfAuthenticated(
                    context = context,
                    community = container.community,
                    store = container.secureStore,
                    authState = signedIn,
                )
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !NotificationHelper.hasPostPermission(context)) {
            notifPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    var publicShellPath by remember { mutableStateOf<String?>(null) }
    var showReadOnlyTerms by remember { mutableStateOf(false) }

    LaunchedEffect(authState) {
        if (authState !is AuthState.SignedOut && publicShellPath != null) {
            publicShellPath = null
        }
    }

    LaunchedEffect(pendingDeepLink, authState, publicShellPath) {
        val flow = pendingDeepLink ?: return@LaunchedEffect
        if (authState !is AuthState.SignedOut || publicShellPath != null) return@LaunchedEffect
        flow.collect { link ->
            if (link != null && Routes.isPublicPath(link)) {
                flow.value = null
                publicShellPath = Routes.sanitizePathWithQuery(link)
            }
        }
    }

    when (val state = authState) {
        AuthState.Loading -> {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
        }
        AuthState.SignedOut -> {
            val pub = publicShellPath
            when {
                pub != null -> GraceRideWebShell(
                    container = container,
                    initialPath = pub,
                    pendingDeepLink = pendingDeepLink,
                    pendingNotifItemId = pendingNotifItemId,
                    isPublicRoute = true,
                    onBackToLogin = { publicShellPath = null },
                )
                showReadOnlyTerms -> TermsScreen(
                    container = container,
                    readOnly = true,
                    onBack = { showReadOnlyTerms = false },
                    onOpenLicenses = { openInWebApp(context, container.webUrl("/licenses")) },
                )
                else -> LoginScreen(
                    container = container,
                    onOpenTerms = { showReadOnlyTerms = true },
                    onOpenLicenses = { openInWebApp(context, container.webUrl("/licenses")) },
                )
            }
        }
        is AuthState.Pending -> PendingScreen(container)
        is AuthState.Locked -> UnlockScreen(container)
        is AuthState.SignedIn -> {
            val me = state.me
            val gated = biometricEnrollment?.userId == me.id && !biometricAppUnlocked
            when {
                !me.termsAccepted -> TermsScreen(container)
                gated -> BiometricGateScreen(container, me)
                else -> {
                    val initialTarget = remember(me.id) {
                        val raw = pendingDeepLink?.value
                        val clean = Routes.sanitizePathWithQuery(raw)
                        val itemId = pendingNotifItemId?.value
                        if (clean != null && pendingDeepLink != null) {
                            pendingDeepLink.value = null
                            if (pendingNotifItemId != null) pendingNotifItemId.value = null
                            clean to itemId
                        } else {
                            Routes.HOME to null
                        }
                    }
                    val initialNotifId = initialTarget.second
                    LaunchedEffect(me.id, initialNotifId) {
                        if (initialNotifId != null && initialNotifId > 0L) {
                            runSuspendCatching {
                                val res = container.community.readOne(initialNotifId)
                                container.auth.updateUnread(res.unread)
                            }
                        }
                    }
                    GraceRideWebShell(
                        container = container,
                        initialPath = initialTarget.first,
                        pendingDeepLink = pendingDeepLink,
                        pendingNotifItemId = pendingNotifItemId,
                    )
                }
            }
        }
    }
}

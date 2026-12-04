package org.pjstatecm.graceride.ui.screens.profile

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.HelpOutline
import androidx.compose.material.icons.automirrored.outlined.Logout
import androidx.compose.material.icons.automirrored.outlined.ReceiptLong
import androidx.compose.material.icons.automirrored.outlined.AltRoute
import androidx.compose.material.icons.outlined.AdminPanelSettings
import androidx.compose.material.icons.outlined.Assessment
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.BarChart
import androidx.compose.material.icons.outlined.Campaign
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Groups
import androidx.compose.material.icons.outlined.Gavel
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.LocationOn
import androidx.compose.material.icons.outlined.NotificationsActive
import androidx.compose.material.icons.outlined.Palette
import androidx.compose.material.icons.outlined.PeopleOutline
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.RequestQuote
import androidx.compose.material.icons.outlined.Security
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.Me
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.notifications.NotificationHelper
import org.pjstatecm.graceride.domain.RideStatusKind
import org.pjstatecm.graceride.domain.RoleLabels
import org.pjstatecm.graceride.ui.AppRoute
import org.pjstatecm.graceride.ui.LocalBottomBarClearance
import org.pjstatecm.graceride.ui.NavProvider
import org.pjstatecm.graceride.ui.Routes
import org.pjstatecm.graceride.ui.components.AdaptiveContentFrame
import org.pjstatecm.graceride.ui.components.GrokBotSpec
import org.pjstatecm.graceride.ui.components.MemberAvatar
import org.pjstatecm.graceride.ui.components.SectionHeader
import org.pjstatecm.graceride.ui.components.StatusPill
import org.pjstatecm.graceride.ui.secureDialogProperties
import org.pjstatecm.graceride.ui.theme.Spacing
import org.pjstatecm.graceride.ui.theme.ThemeMode

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ProfileScreen(container: AppContainer, nav: NavHostController) {
    val vm: ProfileViewModel = viewModel(factory = ProfileViewModel.factory(container))
    val state by vm.state.collectAsStateWithLifecycle()
    val biometricEnrollment by vm.biometricEnrollment.collectAsStateWithLifecycle()
    val authState by container.auth.state.collectAsStateWithLifecycle()
    val themeModeKey by container.themeMode.collectAsStateWithLifecycle()
    val navAppPref by container.navAppPref.collectAsStateWithLifecycle()
    val autoArriveGate by container.autoArriveGate.collectAsStateWithLifecycle()
    val context = LocalContext.current

    val liveMe = when (val a = authState) {
        is AuthState.SignedIn -> a.me
        is AuthState.Pending -> a.me
        is AuthState.Locked -> a.me
        else -> null
    }
    val me = liveMe ?: state.me
    val snackbar = remember { SnackbarHostState() }
    val savedMsg = stringResource(R.string.profile_saved)
    var showAvatarEditor by remember { mutableStateOf(false) }
    var showSignOutConfirm by remember { mutableStateOf(false) }

    LaunchedEffect(me?.id) {
        if (me != null) {
            vm.loadBiometrics()
            vm.loadPasskeys()
        }
    }

    LaunchedEffect(me?.status) {
        if (me != null && me.status != "pending") {
            vm.loadNotificationPrefs()
        }
    }

    LaunchedEffect(state.message) {
        if (state.message == "saved") {
            snackbar.showSnackbar(savedMsg)
            vm.clearMessage()
        }
    }

    LaunchedEffect(state.error, showAvatarEditor) {
        val err = state.error
        if (err != null && !showAvatarEditor) {
            snackbar.showSnackbar(err)
            vm.clearError()
        }
    }

    val themeLabel = when (ThemeMode.fromKey(themeModeKey)) {
        ThemeMode.LIGHT -> stringResource(R.string.profile_theme_light)
        ThemeMode.DARK -> stringResource(R.string.profile_theme_dark)
        ThemeMode.SYSTEM -> stringResource(R.string.profile_theme_system)
    }
    val langLabel = if (state.lang == "zh") {
        stringResource(R.string.profile_lang_zh)
    } else {
        stringResource(R.string.profile_lang_en)
    }
    val onWord = stringResource(R.string.common_on)
    val offWord = stringResource(R.string.common_off)
    val lifecycleOwner = LocalLifecycleOwner.current
    var osNotifsEnabled by remember { mutableStateOf(NotificationHelper.areNotificationsEnabled(context)) }
    DisposableEffect(lifecycleOwner, context) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                osNotifsEnabled = NotificationHelper.areNotificationsEnabled(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }
    val pushOn = state.notifPrefs?.pushOptIn ?: me?.pushOptIn ?: true
    val waOn = state.notifPrefs?.whatsappOptIn ?: me?.whatsappOptIn ?: false
    val telegramOn = state.notifPrefs?.telegramChatId?.isNotBlank() == true
    val notifSummary = if (!osNotifsEnabled) {
        stringResource(R.string.notif_summary_os_off)
    } else {
        buildString {
            append(
                stringResource(
                    R.string.notif_summary_channels,
                    if (pushOn) onWord else offWord,
                    if (waOn) onWord else offWord,
                ),
            )
            if (telegramOn) {
                append(" · ")
                append(stringResource(R.string.notif_summary_telegram_on))
            }
        }
    }
    val bioEnabledHere = me != null && biometricEnrollment?.userId == me.id
    val lockText = when (val mins = me?.autoLockMins ?: 0) {
        0 -> stringResource(R.string.profile_auto_lock_default)
        in Int.MIN_VALUE..-1 -> stringResource(R.string.profile_auto_lock_off)
        else -> stringResource(R.string.profile_auto_lock_mins, mins)
    }
    val securitySummary = buildList {
        if (bioEnabledHere) add(stringResource(R.string.profile_biometric_summary_on))
        add(stringResource(R.string.profile_passkey_count, state.passkeys.size))
        add(lockText)
    }.joinToString(" · ")
    val navLabel = when (navAppPref) {
        NavProvider.WAZE.key -> stringResource(R.string.nav_app_waze)
        NavProvider.GOOGLE_MAPS.key -> stringResource(R.string.nav_app_google)
        else -> stringResource(R.string.nav_app_ask)
    }
    val driverPrefSummary = buildList {
        add(navLabel)
        if (autoArriveGate) add(stringResource(R.string.driver_auto_arrive_title))
    }.joinToString(" · ")

    val bottomClearance = LocalBottomBarClearance.current

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        snackbarHost = { SnackbarHost(snackbar, modifier = Modifier.padding(bottom = bottomClearance)) },
    ) { padding ->
        AdaptiveContentFrame(
            maxWidth = 840.dp,
            compactHorizontalPadding = 0.dp,
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.sm),
                verticalArrangement = Arrangement.spacedBy(Spacing.sm),
                contentPadding = PaddingValues(top = Spacing.sm, bottom = Spacing.sm + bottomClearance),
            ) {
            // 1. Identity Header Card
            item {
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Row(
                        Modifier.fillMaxWidth().padding(Spacing.sm),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Spacing.sm),
                    ) {
                        Box(
                            modifier = Modifier.clickable { showAvatarEditor = true },
                            contentAlignment = Alignment.BottomEnd,
                        ) {
                            MemberAvatar(
                                name = me?.name ?: "",
                                photoUrl = me?.photoFileId?.let(container::fileUrl),
                                avatarColor = me?.avatarColor,
                                avatarIcon = me?.avatarIcon,
                                size = 68.dp,
                            )
                            Surface(
                                color = MaterialTheme.colorScheme.primary,
                                contentColor = MaterialTheme.colorScheme.onPrimary,
                                shape = CircleShape,
                                border = BorderStroke(2.dp, MaterialTheme.colorScheme.surface),
                                modifier = Modifier.size(24.dp),
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Icon(
                                        Icons.Outlined.Edit,
                                        contentDescription = stringResource(R.string.profile_edit_avatar),
                                        modifier = Modifier.size(13.dp),
                                    )
                                }
                            }
                        }
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .clickable { nav.navigate(AppRoute.PersonalDetails) },
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(
                                me?.name ?: "",
                                style = MaterialTheme.typography.headlineSmall,
                                color = MaterialTheme.colorScheme.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                me?.email ?: "",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            val roles = me?.roles.orEmpty()
                            if (roles.isNotEmpty()) {
                                FlowRow(
                                    horizontalArrangement = Arrangement.spacedBy(Spacing.xxs),
                                    verticalArrangement = Arrangement.spacedBy(Spacing.xxs),
                                ) {
                                    roles.forEach { roleKey ->
                                        Surface(
                                            color = MaterialTheme.colorScheme.primaryContainer,
                                            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                            shape = CircleShape,
                                        ) {
                                            val roleLabel = RoleLabels.builtInLabelRes(roleKey)?.let { stringResource(it) }
                                                ?: me?.roleNames?.get(roleKey)
                                                ?: roleKey
                                            Text(
                                                roleLabel,
                                                style = MaterialTheme.typography.labelMedium,
                                                modifier = Modifier.padding(horizontal = Spacing.xs, vertical = 2.dp),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 2. Account & Saved Setup (non-duplicated ride tools only)
            item { SectionHeader(stringResource(R.string.profile_section_setup)) }
            item {
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column {
                        ProfileRow(
                            label = stringResource(R.string.profile_personal),
                            subtitle = me?.phone?.takeIf { it.isNotBlank() }
                                ?: stringResource(R.string.profile_phone_not_set),
                            icon = Icons.Outlined.Person,
                        ) { nav.navigate(AppRoute.PersonalDetails) }
                        if (me?.can("rides") == true) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            ProfileRow(
                                label = stringResource(R.string.saved_addresses_title),
                                icon = Icons.Outlined.LocationOn,
                            ) { nav.navigate(AppRoute.SavedAddresses) }
                        }
                        if (me != null) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            ProfileRow(
                                label = stringResource(R.string.profile_family_and_proxy),
                                subtitle = stringResource(R.string.profile_family_and_proxy_desc),
                                icon = Icons.Outlined.Groups,
                            ) { nav.navigate(AppRoute.Family) }
                        }
                        if (me?.can("drive") == true) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            ProfileRow(
                                label = stringResource(R.string.driver_settings_title),
                                subtitle = driverPrefSummary,
                                icon = Icons.Outlined.DirectionsCar,
                            ) { nav.navigate(AppRoute.DriverSettings) }
                        }
                    }
                }
            }

            // 3. Preferences, Alerts, Security & Studio (sliding into native sub-screens)
            item { SectionHeader(stringResource(R.string.profile_preferences)) }
            item {
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column {
                        ProfileRow(
                            label = stringResource(R.string.profile_appearance_lang),
                            subtitle = "$themeLabel · $langLabel",
                            icon = Icons.Outlined.Palette,
                        ) { nav.navigate(AppRoute.AppearanceSettings) }
                        if (me != null && me.status != "pending") {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            ProfileRow(
                                label = stringResource(R.string.notif_prefs_title),
                                subtitle = notifSummary,
                                icon = Icons.Outlined.NotificationsActive,
                            ) { nav.navigate(AppRoute.NotificationSettings) }
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        val hasStrongSecurity = bioEnabledHere || state.passkeys.isNotEmpty() || (me?.totpEnabled == true)
                        ProfileRow(
                            label = stringResource(R.string.profile_security),
                            subtitle = securitySummary,
                            icon = Icons.Outlined.Security,
                            trailing = {
                                StatusPill(
                                    text = stringResource(if (hasStrongSecurity) R.string.profile_health_ok else R.string.profile_health_setup),
                                    kind = if (hasStrongSecurity) RideStatusKind.ACTIVE else RideStatusKind.PENDING,
                                )
                            },
                        ) { nav.navigate(AppRoute.SecuritySettings) }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        ProfileRow(
                            label = stringResource(R.string.profile_open_grok_studio),
                            icon = Icons.Outlined.AutoAwesome,
                        ) {
                            val gb = GrokBotSpec.parse(me?.avatarIcon)
                            nav.navigate(AppRoute.Studio(gb?.shape, gb?.color, gb?.face))
                        }
                    }
                }
            }

            // 3a. Member Tools (Reimbursements, Monthly Report, Help & Guides)
            if (me != null && me.status != "pending") {
                val memberTools = buildList<Triple<Int, ImageVector, AppRoute>> {
                    if (me.can("reimbursements")) add(Triple(R.string.profile_reimbursements, Icons.Outlined.RequestQuote, AppRoute.Reimbursements))
                    if (me.can("report")) add(Triple(R.string.profile_report, Icons.Outlined.Assessment, AppRoute.Report))
                    if (me.can("help") || me.can("admin_help")) add(Triple(R.string.profile_help, Icons.AutoMirrored.Outlined.HelpOutline, AppRoute.Help()))
                }
                if (memberTools.isNotEmpty()) {
                    item { SectionHeader(stringResource(R.string.profile_section_tools)) }
                    item {
                        OutlinedCard(
                            modifier = Modifier.fillMaxWidth(),
                            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                        ) {
                            Column {
                                memberTools.forEachIndexed { idx, (labelRes, icon, route) ->
                                    if (idx > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(labelRes),
                                        icon = icon,
                                    ) { nav.navigate(route) }
                                }
                            }
                        }
                    }
                }
            }

            // 3b. Native staff & admin workspaces (100% native navigation, no web handoff)
            if (me != null && me.status != "pending") {
                val hasConsole = me.can("admin_dashboard") || Routes.canAdminConsole(me)
                val hasTraffic = Routes.canTrafficHub(me)
                val hasMembers = Routes.canAdminMembers(me)
                val hasSettlements = Routes.canManageSettlements(me)
                val hasAdminReimb = me.can("admin_reimb_review") || me.can("admin_reimb_pay")
                val hasAnnouncements = Routes.canManageAnnouncements(me)
                val hasAdminReports = me.can("admin_reports")
                val hasRoles = me.can("admin_roles")
                val hasAudit = me.can("admin_audit")
                val hasSettings = me.can("admin_settings") || me.can("admin_groups")
                if (hasConsole || hasTraffic || hasMembers || hasSettlements || hasAdminReimb ||
                    hasAnnouncements || hasAdminReports || hasRoles || hasAudit || hasSettings
                ) {
                    item { SectionHeader(stringResource(R.string.profile_section_admin)) }
                    item {
                        OutlinedCard(
                            modifier = Modifier.fillMaxWidth(),
                            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                        ) {
                            Column {
                                var needDivider = false
                                if (hasConsole) {
                                    ProfileRow(
                                        label = stringResource(R.string.admin_console_title),
                                        icon = Icons.Outlined.AdminPanelSettings,
                                    ) { nav.navigate(AppRoute.AdminConsole) }
                                    needDivider = true
                                }
                                if (hasTraffic) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.profile_traffic_workspace),
                                        subtitle = stringResource(R.string.profile_traffic_workspace_desc),
                                        icon = Icons.AutoMirrored.Outlined.AltRoute,
                                    ) { nav.navigate(AppRoute.TrafficHub()) }
                                    needDivider = true
                                }
                                if (hasMembers) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.profile_admin_members),
                                        subtitle = stringResource(R.string.profile_admin_members_desc),
                                        icon = Icons.Outlined.PeopleOutline,
                                    ) { nav.navigate(AppRoute.AdminMembers()) }
                                    needDivider = true
                                }
                                if (hasSettlements) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.profile_settlements),
                                        icon = Icons.AutoMirrored.Outlined.ReceiptLong,
                                    ) { nav.navigate(AppRoute.Settlements) }
                                    needDivider = true
                                }
                                if (hasAdminReimb) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.reimb_admin_title),
                                        icon = Icons.Outlined.RequestQuote,
                                    ) { nav.navigate(AppRoute.AdminReimbursements()) }
                                    needDivider = true
                                }
                                if (hasAnnouncements) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.profile_admin_announcements),
                                        subtitle = stringResource(R.string.profile_admin_announcements_desc),
                                        icon = Icons.Outlined.Campaign,
                                    ) { nav.navigate(AppRoute.Announcements(manage = true)) }
                                    needDivider = true
                                }
                                if (hasAdminReports) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.profile_admin_reports),
                                        icon = Icons.Outlined.BarChart,
                                    ) { nav.navigate(AppRoute.AdminReports()) }
                                    needDivider = true
                                }
                                if (hasRoles) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.roles_title),
                                        icon = Icons.Outlined.Shield,
                                    ) { nav.navigate(AppRoute.AdminRoles) }
                                    needDivider = true
                                }
                                if (hasAudit) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.audit_title),
                                        icon = Icons.Outlined.History,
                                    ) { nav.navigate(AppRoute.AdminAudit) }
                                    needDivider = true
                                }
                                if (hasSettings) {
                                    if (needDivider) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                    ProfileRow(
                                        label = stringResource(R.string.settings_title),
                                        icon = Icons.Outlined.Settings,
                                    ) { nav.navigate(AppRoute.AdminSettings()) }
                                }
                            }
                        }
                    }
                }
            }

            // 4b. Legal & open-source notices
            item { SectionHeader(stringResource(R.string.profile_section_legal)) }
            item {
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column {
                        ProfileRow(
                            label = stringResource(R.string.profile_terms),
                            icon = Icons.Outlined.Description,
                        ) { nav.navigate(AppRoute.TermsPublic) }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        ProfileRow(
                            label = stringResource(R.string.profile_licenses),
                            icon = Icons.Outlined.Gavel,
                        ) { nav.navigate(AppRoute.Licenses) }
                    }
                }
            }

            // 5. Clean single Sign Out action (Sign out all devices lives inside Security Settings)
            item {
                OutlinedButton(
                    onClick = { showSignOutConfirm = true },
                    modifier = Modifier.fillMaxWidth().padding(top = Spacing.xs).defaultMinSize(minHeight = 48.dp),
                ) {
                    Icon(Icons.AutoMirrored.Outlined.Logout, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(Spacing.xs))
                    Text(stringResource(R.string.profile_logout))
                }
            }
        }
        }
    }

    if (showSignOutConfirm) {
        AlertDialog(
            onDismissRequest = { showSignOutConfirm = false },
            properties = secureDialogProperties(),
            title = { Text(stringResource(R.string.profile_signout_confirm_title)) },
            text = { Text(stringResource(R.string.profile_signout_confirm_body)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showSignOutConfirm = false
                        vm.logout()
                    },
                ) {
                    Text(stringResource(R.string.profile_logout), color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { showSignOutConfirm = false }) {
                    Text(stringResource(R.string.common_cancel))
                }
            },
        )
    }

    if (showAvatarEditor && me != null) {
        AvatarEditorSheet(
            me = me,
            photoUrlFor = container::fileUrl,
            busy = state.busy,
            error = state.error,
            onDismiss = {
                vm.clearError()
                showAvatarEditor = false
            },
            onOpenFullStudio = { spec ->
                vm.clearError()
                showAvatarEditor = false
                nav.navigate(AppRoute.Studio(spec.shape, spec.color, spec.face))
            },
            onSavePhoto = { uri, color ->
                if (uri != null) {
                    vm.saveAvatarPhoto(context, uri, color) { showAvatarEditor = false }
                } else if (me.photoFileId != null) {
                    vm.saveAvatarPhotoColor(me.photoFileId, color) { showAvatarEditor = false }
                }
            },
            onSaveStyle = { icon, color ->
                vm.saveAvatarStyle(icon, color) { showAvatarEditor = false }
            },
        )
    }
}

package org.pjstatecm.graceride.ui.screens.home

import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.AltRoute
import androidx.compose.material.icons.outlined.AdminPanelSettings
import androidx.compose.material.icons.outlined.Call
import androidx.compose.material.icons.outlined.Campaign
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Navigation
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.Payments
import androidx.compose.material.icons.outlined.Place
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.TouchApp
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.Ride
import org.pjstatecm.graceride.ui.Routes
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.ui.AppRoute
import org.pjstatecm.graceride.ui.LocalBottomBarClearance
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.AdaptiveContentFrame
import org.pjstatecm.graceride.ui.components.AdaptiveTwoColumnRow
import org.pjstatecm.graceride.ui.components.AnimatedOfflineBanner
import org.pjstatecm.graceride.ui.components.BrandMarkMode
import org.pjstatecm.graceride.ui.components.CalloutBanner
import org.pjstatecm.graceride.ui.components.EmptyView
import org.pjstatecm.graceride.ui.components.ErrorView
import org.pjstatecm.graceride.ui.components.EventCard
import org.pjstatecm.graceride.ui.components.GraceRideBrandMark
import org.pjstatecm.graceride.ui.components.GraceRideWordmark
import org.pjstatecm.graceride.ui.components.HomeSkeleton
import org.pjstatecm.graceride.ui.components.LocalGlobalOfflineBannerVisible
import org.pjstatecm.graceride.ui.components.MemberAvatar
import org.pjstatecm.graceride.ui.components.NotificationBellButton
import org.pjstatecm.graceride.ui.components.OnboardingChecklistCard
import org.pjstatecm.graceride.ui.components.QuickJumpSheet
import org.pjstatecm.graceride.ui.components.RideCard
import org.pjstatecm.graceride.ui.components.RideStatusPill
import org.pjstatecm.graceride.ui.components.SectionHeader
import org.pjstatecm.graceride.ui.components.ShareCard
import org.pjstatecm.graceride.ui.components.friendlyTime
import org.pjstatecm.graceride.ui.dialPhone
import org.pjstatecm.graceride.ui.navigateTab
import org.pjstatecm.graceride.ui.theme.LocalStatusColors
import org.pjstatecm.graceride.ui.theme.SeasonalGreetingBanner
import org.pjstatecm.graceride.ui.theme.Spacing
import org.pjstatecm.graceride.ui.theme.tabular

private data class QuickActionItem(
    val label: String,
    val icon: ImageVector,
    val badgeCount: Int = 0,
    val onClick: () -> Unit,
)

internal fun shouldShowHomeOfflineBanner(
    offline: Boolean,
    offlineSnapshotAt: Long?,
    globalOfflineVisible: Boolean,
): Boolean = offline && offlineSnapshotAt == null && !globalOfflineVisible

internal fun shouldShowHomeOfflineSnapshotBanner(
    offlineSnapshotAt: Long?,
    globalOfflineVisible: Boolean,
): Boolean = offlineSnapshotAt != null && !globalOfflineVisible

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(container: AppContainer, nav: NavHostController) {
    org.pjstatecm.graceride.ui.SecureScreenEffect()
    val vm: HomeViewModel = viewModel(factory = HomeViewModel.factory(container))
    val state by vm.state.collectAsStateWithLifecycle()
    val authState by container.auth.state.collectAsStateWithLifecycle()
    val me = (authState as? AuthState.SignedIn)?.me ?: state.me
    val unreadCount = me?.unread ?: 0
    val lifecycleOwner = LocalLifecycleOwner.current
    val view = LocalView.current
    val density = LocalDensity.current
    val bottomClearance = LocalBottomBarClearance.current
    var resumedOnce by rememberSaveable { mutableStateOf(false) }
    var showQuickJump by rememberSaveable { mutableStateOf(false) }
    var expandedAnnIds by rememberSaveable { mutableStateOf(emptySet<Long>()) }

    LaunchedEffect(me?.id, me?.onboardingDismissed, me?.status, state.onboardingDismissedLocal) {
        if (me != null && me.status == "active" && !me.onboardingDismissed && !state.onboardingDismissedLocal) {
            vm.loadOnboardingChecks()
        }
    }

    if (showQuickJump) {
        QuickJumpSheet(
            me = me,
            onNavigate = { route -> nav.navigate(route) },
            onDismiss = { showQuickJump = false },
        )
    }

    DisposableEffect(lifecycleOwner) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                if (resumedOnce) {
                    vm.refresh()
                    // Signup and withdrawal happen on other screens. Re-read the checklist
                    // or a cancelled signup stays marked done for the rest of this session.
                    vm.loadOnboardingChecks()
                } else {
                    resumedOnce = true
                }
            }
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }

    val viewMode = when {
        state.loading -> "loading"
        state.error != null &&
            state.nextRide == null &&
            state.unpaidShares.isEmpty() &&
            state.events.isEmpty() &&
            state.announcements.isEmpty() &&
            state.drivingToday.isEmpty() &&
            state.nextUpcomingDrive == null -> "error"
        else -> "content"
    }

    Crossfade(targetState = viewMode, animationSpec = tween(200), label = "home_state") { mode ->
        when (mode) {
            "loading" -> HomeSkeleton(Modifier.padding(bottom = bottomClearance))
            "error" -> ErrorView(
                message = state.error ?: "",
                bottomClearance = bottomClearance,
                onRetry = vm::refresh,
            )
            else -> Column(Modifier.fillMaxSize()) {
                AdaptiveContentFrame(maxWidth = 920.dp, compactHorizontalPadding = 0.dp) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = Spacing.sm, vertical = Spacing.xs),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                        ) {
                            GraceRideBrandMark(
                                modifier = Modifier.size(28.dp),
                                mode = BrandMarkMode.IDLE_HOP,
                            )
                            GraceRideWordmark(fontSize = 20.sp)
                        }
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Spacing.xxs),
                        ) {
                            val unreadState = if (unreadCount > 0) {
                                stringResource(R.string.notif_a11y_unread_count, unreadCount)
                            } else {
                                null
                            }
                            IconButton(onClick = { showQuickJump = true }) {
                                Icon(
                                    Icons.Outlined.Search,
                                    contentDescription = stringResource(R.string.quick_jump_title),
                                )
                            }
                            NotificationBellButton(
                                unreadCount = unreadCount,
                                onClick = { nav.navigate(AppRoute.Notifications) },
                                contentDescription = stringResource(R.string.notif_title),
                                modifier = Modifier.semantics {
                                    if (unreadState != null) stateDescription = unreadState
                                },
                            )
                            val profileLabel = stringResource(R.string.nav_profile)
                            Box(
                                modifier = Modifier
                                    .size(48.dp)
                                    .clip(CircleShape)
                                    .clickable(
                                        role = Role.Button,
                                        onClickLabel = profileLabel,
                                    ) {
                                        UiHaptics.tick(view)
                                        nav.navigateTab(AppRoute.Profile)
                                    }
                                    .semantics(mergeDescendants = true) {
                                        contentDescription = profileLabel
                                    },
                                contentAlignment = Alignment.Center,
                            ) {
                                MemberAvatar(
                                    name = me?.name ?: "",
                                    photoUrl = me?.photoFileId?.let(container::fileUrl),
                                    avatarColor = me?.avatarColor,
                                    avatarIcon = me?.avatarIcon,
                                    size = 34.dp,
                                )
                            }
                        }
                    }
                }
                val globalOfflineVisible = LocalGlobalOfflineBannerVisible.current
                AnimatedOfflineBanner(
                    visible = shouldShowHomeOfflineBanner(
                        offline = state.offline,
                        offlineSnapshotAt = state.offlineSnapshotAt,
                        globalOfflineVisible = globalOfflineVisible,
                    ),
                    modifier = Modifier.padding(horizontal = Spacing.sm, vertical = Spacing.xxs),
                )
                PullToRefreshBox(isRefreshing = state.refreshing, onRefresh = vm::refresh, modifier = Modifier.weight(1f)) {
                    AdaptiveContentFrame(maxWidth = 920.dp, compactHorizontalPadding = 0.dp) {
                        LazyColumn(
                            Modifier.fillMaxSize().padding(horizontal = Spacing.sm),
                            verticalArrangement = Arrangement.spacedBy(Spacing.sm),
                            contentPadding = PaddingValues(top = Spacing.xs, bottom = Spacing.sm + bottomClearance),
                        ) {
                        item(key = "home_header") {
                            Column {
                                Text(
                                    stringResource(R.string.home_greeting, me?.name ?: ""),
                                    style = MaterialTheme.typography.headlineSmall,
                                    color = MaterialTheme.colorScheme.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    KlTime.displayDate(KlTime.today()),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }

                        val canTraffic = me != null && Routes.canTrafficHub(me)
                        item(key = "home_seasonal_banner") {
                            SeasonalGreetingBanner(onCelebrate = {
                                UiHaptics.tick(view)
                                container.triggerSeasonalBurst()
                            })
                        }
                        val canShowQuick = me?.can("rides") == true || me?.can("costs") == true || me?.can("drive") == true || canTraffic
                        if (canShowQuick) {
                            item(key = "home_quick_actions") {
                                val quickActions = buildList {
                                    if (me?.can("rides") == true) {
                                        add(
                                            QuickActionItem(
                                                label = stringResource(R.string.home_quick_rides),
                                                icon = Icons.Outlined.DirectionsCar,
                                                onClick = { nav.navigate(AppRoute.Rides) },
                                            ),
                                        )
                                    }
                                    if (me?.can("costs") == true) {
                                        add(
                                            QuickActionItem(
                                                label = stringResource(R.string.home_quick_costs),
                                                icon = Icons.Outlined.Payments,
                                                badgeCount = state.unpaidShareCount,
                                                onClick = { nav.navigate(AppRoute.Costs) },
                                            ),
                                        )
                                    }
                                    if (me?.can("drive") == true) {
                                        add(
                                            QuickActionItem(
                                                label = stringResource(R.string.shortcut_drive_short),
                                                icon = Icons.Outlined.Navigation,
                                                onClick = { nav.navigate(AppRoute.DriveHub) },
                                            ),
                                        )
                                    }
                                    if (canTraffic && size < 4) {
                                        val s = state.trafficStats
                                        val trafficCount = if (s != null) {
                                            (s.pendingApproval + s.pendingPlanDrafts + s.pendingRideDrafts).toInt().coerceAtLeast(0)
                                        } else {
                                            0
                                        }
                                        add(
                                            QuickActionItem(
                                                label = stringResource(R.string.home_quick_traffic),
                                                icon = Icons.AutoMirrored.Outlined.AltRoute,
                                                badgeCount = trafficCount,
                                                onClick = { nav.navigateTab(AppRoute.TrafficHub()) },
                                            ),
                                        )
                                    }
                                    if (me?.can("rides") == true && size < 4) {
                                        add(
                                            QuickActionItem(
                                                label = stringResource(R.string.history_title),
                                                icon = Icons.Outlined.History,
                                                onClick = { nav.navigate(AppRoute.History) },
                                            ),
                                        )
                                    }
                                }
                                val useGrid = density.fontScale >= 1.15f && quickActions.size >= 3
                                if (useGrid) {
                                    Column(verticalArrangement = Arrangement.spacedBy(Spacing.xs)) {
                                        quickActions.chunked(2).forEach { rowItems ->
                                            Row(
                                                Modifier.fillMaxWidth(),
                                                horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                                            ) {
                                                rowItems.forEach { action ->
                                                    QuickActionTile(
                                                        item = action,
                                                        maxLines = 2,
                                                        modifier = Modifier.weight(1f),
                                                    )
                                                }
                                                if (rowItems.size == 1) Spacer(Modifier.weight(1f))
                                            }
                                        }
                                    }
                                } else {
                                    Row(
                                        Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                                    ) {
                                        quickActions.forEach { action ->
                                            QuickActionTile(
                                                item = action,
                                                modifier = Modifier.weight(1f),
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        if (shouldShowHomeOfflineSnapshotBanner(state.offlineSnapshotAt, globalOfflineVisible)) {
                            state.offlineSnapshotAt?.let { savedAt ->
                                val cachedTime = KlTime.formatEpochMillis(savedAt)
                                item(key = "home_offline_snapshot") {
                                    CalloutBanner(
                                        icon = Icons.Outlined.Schedule,
                                        text = stringResource(R.string.drive_offline_snapshot, cachedTime),
                                        containerColor = MaterialTheme.colorScheme.surfaceVariant,
                                        contentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }

                        if (canTraffic) {
                            item(key = "home_traffic_card") {
                                val stats = state.trafficStats
                                val statusColors = LocalStatusColors.current
                                OutlinedCard(
                                    modifier = Modifier.fillMaxWidth(),
                                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                                ) {
                                    Column(
                                        Modifier.padding(Spacing.sm),
                                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                                    ) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                                        ) {
                                            Icon(
                                                Icons.AutoMirrored.Outlined.AltRoute,
                                                contentDescription = null,
                                                tint = MaterialTheme.colorScheme.primary,
                                            )
                                            Text(
                                                stringResource(R.string.home_traffic_card_title),
                                                style = MaterialTheme.typography.titleMedium,
                                                color = MaterialTheme.colorScheme.onSurface,
                                                modifier = Modifier.weight(1f),
                                            )
                                            TextButton(
                                                onClick = { nav.navigateTab(AppRoute.TrafficHub()) },
                                                modifier = Modifier.defaultMinSize(minHeight = 48.dp),
                                            ) {
                                                Text(stringResource(R.string.home_view_all))
                                            }
                                        }
                                        if (stats != null) {
                                            val pendingDrafts = stats.pendingPlanDrafts + stats.pendingRideDrafts
                                            val returnedDrafts = stats.myReturnedPlanDrafts + stats.myReturnedRideDrafts
                                            if (stats.pendingApproval > 0 || stats.noDriver > 0 || pendingDrafts > 0 || returnedDrafts > 0) {
                                                FlowRow(
                                                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                                                    verticalArrangement = Arrangement.spacedBy(Spacing.xxs),
                                                ) {
                                                    if (stats.pendingApproval > 0) {
                                                        Surface(
                                                            onClick = {
                                                                nav.navigate(AppRoute.TrafficHub(tab = "rides", status = "pending_approval"))
                                                            },
                                                            shape = CircleShape,
                                                            color = statusColors.warningSoft,
                                                            contentColor = statusColors.warning,
                                                        ) {
                                                            Text(
                                                                stringResource(R.string.home_traffic_pending_approval, stats.pendingApproval),
                                                                style = MaterialTheme.typography.labelMedium,
                                                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                                            )
                                                        }
                                                    }
                                                    if (stats.noDriver > 0) {
                                                        Surface(
                                                            onClick = {
                                                                nav.navigate(AppRoute.TrafficHub(tab = "rides", status = "pending_driver"))
                                                            },
                                                            shape = CircleShape,
                                                            color = MaterialTheme.colorScheme.secondaryContainer,
                                                            contentColor = MaterialTheme.colorScheme.onSecondaryContainer,
                                                        ) {
                                                            Text(
                                                                stringResource(R.string.home_traffic_no_driver, stats.noDriver),
                                                                style = MaterialTheme.typography.labelMedium,
                                                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                                            )
                                                        }
                                                    }
                                                    if (pendingDrafts > 0 && me.canApprovePlan()) {
                                                        Surface(
                                                            onClick = {
                                                                if (stats.pendingPlanDrafts > 0) {
                                                                    nav.navigate(AppRoute.TrafficHub(tab = "plans", planFilter = "pending"))
                                                                } else {
                                                                    nav.navigate(AppRoute.TrafficHub(tab = "rides", view = "drafts"))
                                                                }
                                                            },
                                                            shape = CircleShape,
                                                            color = statusColors.warningSoft,
                                                            contentColor = statusColors.warning,
                                                        ) {
                                                            Text(
                                                                stringResource(R.string.home_traffic_drafts_pending, pendingDrafts),
                                                                style = MaterialTheme.typography.labelMedium,
                                                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                                            )
                                                        }
                                                    }
                                                    if (returnedDrafts > 0) {
                                                        Surface(
                                                            onClick = {
                                                                if (stats.myReturnedPlanDrafts > 0) {
                                                                    nav.navigate(AppRoute.TrafficHub(tab = "plans", planFilter = "returned"))
                                                                } else {
                                                                    nav.navigate(AppRoute.TrafficHub(tab = "rides", view = "drafts"))
                                                                }
                                                            },
                                                            shape = CircleShape,
                                                            color = statusColors.warningSoft,
                                                            contentColor = statusColors.warning,
                                                        ) {
                                                            Text(
                                                                stringResource(R.string.home_traffic_drafts_returned, returnedDrafts),
                                                                style = MaterialTheme.typography.labelMedium,
                                                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                                            )
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        val canAdminMembers = me != null && Routes.canAdminMembers(me)
                        val canManageAnn = me != null && Routes.canManageAnnouncements(me)
                        if (canAdminMembers || canManageAnn) {
                            item(key = "home_admin_card") {
                                val stats = state.trafficStats
                                val statusColors = LocalStatusColors.current
                                OutlinedCard(
                                    modifier = Modifier.fillMaxWidth(),
                                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                                ) {
                                    Column(
                                        Modifier.padding(Spacing.sm),
                                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                                    ) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                                        ) {
                                            Icon(
                                                Icons.Outlined.AdminPanelSettings,
                                                contentDescription = null,
                                                tint = MaterialTheme.colorScheme.primary,
                                            )
                                            Text(
                                                stringResource(R.string.home_admin_card_title),
                                                style = MaterialTheme.typography.titleMedium,
                                                color = MaterialTheme.colorScheme.onSurface,
                                                modifier = Modifier.weight(1f),
                                            )
                                        }
                                        FlowRow(
                                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                                            verticalArrangement = Arrangement.spacedBy(Spacing.xxs),
                                        ) {
                                            if (canAdminMembers) {
                                                Surface(
                                                    onClick = { nav.navigate(AppRoute.AdminMembers()) },
                                                    shape = CircleShape,
                                                    color = MaterialTheme.colorScheme.primaryContainer,
                                                    contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                                ) {
                                                    Text(
                                                        stringResource(R.string.home_admin_members_btn),
                                                        style = MaterialTheme.typography.labelMedium,
                                                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                                    )
                                                }
                                                if (stats != null && stats.pendingMembers > 0) {
                                                    Surface(
                                                        onClick = {
                                                            nav.navigate(AppRoute.AdminMembers(tab = "members", status = "pending"))
                                                        },
                                                        shape = CircleShape,
                                                        color = statusColors.warningSoft,
                                                        contentColor = statusColors.warning,
                                                    ) {
                                                        Text(
                                                            pluralStringResource(R.plurals.home_admin_pending_members_plural, stats.pendingMembers.toInt(), stats.pendingMembers),
                                                            style = MaterialTheme.typography.labelMedium,
                                                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                                        )
                                                    }
                                                }
                                                if (stats != null && stats.pendingRecovery > 0 && me?.can("admin_recovery") == true) {
                                                    Surface(
                                                        onClick = { nav.navigate(AppRoute.AdminMembers(tab = "recovery")) },
                                                        shape = CircleShape,
                                                        color = statusColors.warningSoft,
                                                        contentColor = statusColors.warning,
                                                    ) {
                                                        Text(
                                                            stringResource(R.string.home_admin_pending_recovery, stats.pendingRecovery),
                                                            style = MaterialTheme.typography.labelMedium,
                                                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                                        )
                                                    }
                                                }
                                            }
                                            if (canManageAnn) {
                                                Surface(
                                                    onClick = { nav.navigate(AppRoute.Announcements(manage = true)) },
                                                    shape = CircleShape,
                                                    color = MaterialTheme.colorScheme.secondaryContainer,
                                                    contentColor = MaterialTheme.colorScheme.onSecondaryContainer,
                                                ) {
                                                    Row(
                                                        verticalAlignment = Alignment.CenterVertically,
                                                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                                                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                                    ) {
                                                        Icon(
                                                            Icons.Outlined.Campaign,
                                                            contentDescription = null,
                                                            modifier = Modifier.size(16.dp),
                                                        )
                                                        Text(
                                                            stringResource(R.string.home_admin_announcements_btn),
                                                            style = MaterialTheme.typography.labelMedium,
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if (me != null && me.status == "active" && !me.onboardingDismissed && !state.onboardingDismissedLocal && state.onboardingLoaded) {
                            item(key = "onboarding_checklist") {
                                OnboardingChecklistCard(
                                    me = me,
                                    hasSavedPlace = state.onboardingHasPlace,
                                    hasRide = state.onboardingHasRide,
                                    hasEvent = state.onboardingHasEvent,
                                    hasVehicle = state.onboardingHasVehicle,
                                    onNavigate = { route -> nav.navigate(route) },
                                    onHide = vm::dismissOnboarding,
                                    modifier = Modifier.animateItem(),
                                )
                            }
                        }

                        val nextRideItem = state.nextRide
                        if (nextRideItem != null && state.unpaidShares.isNotEmpty()) {
                            val ride = nextRideItem
                            item(key = "home_next_ride_and_shares") {
                                AdaptiveTwoColumnRow(
                                    twoColumnBreakpoint = 680.dp,
                                    first = {
                                        SectionHeader(stringResource(R.string.home_next_ride))
                                        NextRideHeroCard(
                                            ride = ride,
                                            container = container,
                                            onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                                        )
                                    },
                                    second = {
                                        SectionHeader(
                                            title = stringResource(R.string.home_unpaid_shares),
                                            actionText = stringResource(R.string.home_view_all),
                                            count = state.unpaidShareCount,
                                        ) { nav.navigate(AppRoute.Costs) }
                                        state.unpaidShares.forEach { share ->
                                            ShareCard(
                                                share,
                                                canPay = state.me?.can("costs", "update") == true,
                                                onPay = { nav.navigate(AppRoute.Costs) },
                                            )
                                        }
                                    },
                                )
                            }
                        } else {
                            state.nextRide?.let { ride ->
                                item(key = "home_next_ride_header") { SectionHeader(stringResource(R.string.home_next_ride)) }
                                item(key = "home_next_ride_${ride.id}") {
                                    NextRideHeroCard(
                                        ride = ride,
                                        container = container,
                                        onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                                    )
                                }
                            }

                            if (state.unpaidShares.isNotEmpty()) {
                                item(key = "home_unpaid_header") {
                                    SectionHeader(
                                        title = stringResource(R.string.home_unpaid_shares),
                                        actionText = stringResource(R.string.home_view_all),
                                        count = state.unpaidShareCount,
                                    ) { nav.navigate(AppRoute.Costs) }
                                }
                                items(state.unpaidShares, key = { "share-${it.id}" }) { share ->
                                    ShareCard(
                                        share,
                                        canPay = state.me?.can("costs", "update") == true,
                                        onPay = { nav.navigate(AppRoute.Costs) },
                                        modifier = Modifier.animateItem(),
                                    )
                                }
                            }
                        }

                        if (me?.can("drive") == true && (state.drivingToday.isNotEmpty() || state.nextUpcomingDrive != null)) {
                            item(key = "home_driving_header") { SectionHeader(stringResource(R.string.home_today_driving)) }
                            if (state.drivingToday.isNotEmpty()) {
                                items(state.drivingToday, key = { "drive-${it.id}" }) { ride ->
                                    RideCard(
                                        ride,
                                        onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                                        photoUrlFor = container::fileUrl,
                                        modifier = Modifier.animateItem(),
                                    )
                                }
                            } else if (state.nextUpcomingDrive != null) {
                                val upcoming = state.nextUpcomingDrive!!
                                item(key = "home_next_upcoming_drive_${upcoming.id}") {
                                    OutlinedCard(
                                        onClick = { nav.navigate(AppRoute.RideDetail(upcoming.id)) },
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Column(Modifier.padding(Spacing.sm), verticalArrangement = Arrangement.spacedBy(Spacing.xxs)) {
                                            Row(
                                                Modifier.fillMaxWidth(),
                                                horizontalArrangement = Arrangement.SpaceBetween,
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                Text(
                                                    stringResource(R.string.home_next_drive_upcoming, KlTime.displayDate(upcoming.pickupAt)),
                                                    style = MaterialTheme.typography.titleSmall,
                                                    color = MaterialTheme.colorScheme.onSurface,
                                                    modifier = Modifier.weight(1f),
                                                )
                                                RideStatusPill(upcoming.status)
                                            }
                                            Text(
                                                "${KlTime.displayTime(upcoming.pickupAt)} · ${upcoming.passenger.name} · ${upcoming.area.name} → ${upcoming.destination}",
                                                style = MaterialTheme.typography.bodyMedium.tabular(),
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            )
                                        }
                                    }
                                }
                            }
                            val remainingUpcoming = if (state.drivingToday.isNotEmpty()) state.upcomingDrives else state.upcomingDrives.drop(1)
                            if (remainingUpcoming.isNotEmpty()) {
                                items(remainingUpcoming.take(3), key = { "upcoming-drive-${it.id}" }) { ride ->
                                    OutlinedCard(
                                        onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                                        modifier = Modifier.fillMaxWidth().animateItem(),
                                    ) {
                                        Column(Modifier.padding(Spacing.sm), verticalArrangement = Arrangement.spacedBy(Spacing.xxs)) {
                                            Row(
                                                Modifier.fillMaxWidth(),
                                                horizontalArrangement = Arrangement.SpaceBetween,
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                Text(
                                                    stringResource(R.string.home_drive_for, ride.passenger.name),
                                                    style = MaterialTheme.typography.titleSmall,
                                                    color = MaterialTheme.colorScheme.onSurface,
                                                    modifier = Modifier.weight(1f),
                                                )
                                                RideStatusPill(ride.status)
                                            }
                                            Text(
                                                "${KlTime.displayDate(ride.pickupAt)} · ${KlTime.displayTime(ride.pickupAt)} · ${ride.destination}",
                                                style = MaterialTheme.typography.bodyMedium.tabular(),
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        if (state.events.isNotEmpty()) {
                            item(key = "home_events_header") {
                                SectionHeader(
                                    title = stringResource(R.string.home_upcoming_events),
                                    actionText = stringResource(R.string.home_view_all),
                                ) { nav.navigateTab(AppRoute.Events) }
                            }
                            items(state.events, key = { "event-${it.id}" }) { event ->
                                EventCard(
                                    event,
                                    onClick = { nav.navigate(AppRoute.EventDetail(event.id)) },
                                    modifier = Modifier.animateItem(),
                                )
                            }
                        }

                        if (state.announcements.isNotEmpty()) {
                            item(key = "home_ann_header") {
                                SectionHeader(
                                    title = stringResource(R.string.home_announcements),
                                    actionText = stringResource(R.string.home_view_all),
                                ) { nav.navigate(AppRoute.Announcements(manage = me?.can("admin_announcements") == true)) }
                            }
                            items(state.announcements, key = { "ann-${it.id}" }) { ann ->
                                val expanded = ann.id in expandedAnnIds
                                var hasOverflow by remember(ann.id, ann.body) {
                                    mutableStateOf(ann.body.length > 140 || ann.body.count { it == '\n' } >= 3)
                                }
                                val toggleExpand = {
                                    expandedAnnIds = if (expanded) expandedAnnIds - ann.id else expandedAnnIds + ann.id
                                }
                                val cardContent: @Composable () -> Unit = {
                                    Column(
                                        Modifier.padding(Spacing.sm).animateContentSize(tween(200)),
                                        verticalArrangement = Arrangement.spacedBy(Spacing.xxs),
                                    ) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            if (ann.pinned) {
                                                Icon(
                                                    Icons.Outlined.PushPin,
                                                    contentDescription = null,
                                                    tint = MaterialTheme.colorScheme.primary,
                                                    modifier = Modifier.size(16.dp),
                                                )
                                            }
                                            Text(
                                                ann.title,
                                                style = MaterialTheme.typography.titleSmall,
                                                color = MaterialTheme.colorScheme.onSurface,
                                            )
                                        }
                                        if (ann.body.isNotBlank()) {
                                            Text(
                                                ann.body,
                                                style = MaterialTheme.typography.bodyMedium,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                maxLines = if (expanded) Int.MAX_VALUE else 3,
                                                overflow = TextOverflow.Ellipsis,
                                                onTextLayout = { res ->
                                                    if (!expanded && res.hasVisualOverflow) {
                                                        hasOverflow = true
                                                    }
                                                },
                                            )
                                        }
                                        if (hasOverflow) {
                                            Text(
                                                stringResource(if (expanded) R.string.common_show_less else R.string.common_read_more),
                                                style = MaterialTheme.typography.labelMedium,
                                                color = MaterialTheme.colorScheme.primary,
                                                modifier = Modifier.padding(top = 4.dp),
                                            )
                                        }
                                    }
                                }
                                if (hasOverflow || expanded) {
                                    OutlinedCard(
                                        onClick = toggleExpand,
                                        modifier = Modifier.fillMaxWidth().animateItem(),
                                    ) { cardContent() }
                                } else {
                                    OutlinedCard(
                                        modifier = Modifier.fillMaxWidth().animateItem(),
                                    ) { cardContent() }
                                }
                            }
                        }

                        if (!canTraffic &&
                            !canAdminMembers &&
                            !canManageAnn &&
                            state.nextRide == null &&
                            state.unpaidShares.isEmpty() &&
                            state.drivingToday.isEmpty() &&
                            state.nextUpcomingDrive == null &&
                            state.events.isEmpty() &&
                            state.announcements.isEmpty()
                        ) {
                            item(key = "home_empty") {
                                EmptyView(
                                    text = stringResource(R.string.home_no_ride),
                                    icon = Icons.Outlined.DirectionsCar,
                                    actionLabel = if (me?.can("events", "view") == true) stringResource(R.string.ride_new_browse_events) else null,
                                    onAction = if (me?.can("events", "view") == true) { { nav.navigateTab(AppRoute.Events) } } else null,
                                )
                            }
                        }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun QuickActionTile(
    item: QuickActionItem,
    modifier: Modifier = Modifier,
    maxLines: Int = 1,
) {
    Surface(
        onClick = item.onClick,
        color = MaterialTheme.colorScheme.surface,
        shape = MaterialTheme.shapes.medium,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        modifier = modifier.defaultMinSize(minHeight = 68.dp),
    ) {
        Column(
            Modifier.padding(horizontal = Spacing.xs, vertical = Spacing.xs),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
        ) {
            BadgedBox(
                badge = {
                    if (item.badgeCount > 0) {
                        Badge { Text(if (item.badgeCount > 99) "99+" else item.badgeCount.toString()) }
                    }
                },
            ) {
                Icon(
                    imageVector = item.icon,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(22.dp),
                )
            }
            Text(
                item.label,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurface,
                textAlign = TextAlign.Center,
                maxLines = maxLines,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun NextRideHeroCard(
    ride: Ride,
    container: AppContainer,
    onClick: () -> Unit,
) {
    val context = LocalContext.current
    val c = LocalStatusColors.current
    val isLive = ride.status == "in_progress"
    OutlinedCard(
        onClick = onClick,
        border = BorderStroke(
            width = if (isLive) 1.5.dp else 1.dp,
            color = if (isLive) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant,
        ),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.animateContentSize(tween(200))) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = Spacing.sm, vertical = Spacing.xs),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(
                        Icons.Outlined.Schedule,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(18.dp),
                    )
                    Text(
                        friendlyTime(ride.pickupAt),
                        style = MaterialTheme.typography.titleMedium.tabular(),
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xxs),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (ride.leg == "return") {
                        Surface(
                            color = MaterialTheme.colorScheme.primaryContainer,
                            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                            shape = CircleShape,
                        ) {
                            Text(
                                stringResource(R.string.ride_leg_return),
                                style = MaterialTheme.typography.labelMedium,
                                modifier = Modifier.padding(horizontal = Spacing.xs, vertical = 2.dp),
                            )
                        }
                    }
                    RideStatusPill(ride.status)
                }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

            Column(
                Modifier.padding(Spacing.sm),
                verticalArrangement = Arrangement.spacedBy(Spacing.xs),
            ) {
                // Visual route connector
                Row(
                    Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier.fillMaxHeight().padding(top = 6.dp, bottom = 4.dp).width(16.dp),
                    ) {
                        Box(
                            Modifier
                                .size(10.dp)
                                .clip(CircleShape)
                                .background(MaterialTheme.colorScheme.primary),
                        )
                        Box(
                            Modifier
                                .padding(vertical = 3.dp)
                                .width(2.dp)
                                .weight(1f)
                                .background(MaterialTheme.colorScheme.outlineVariant),
                        )
                        Icon(
                            Icons.Outlined.Place,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                    Column(
                        Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                    ) {
                        Text(
                            ride.area.name + (ride.pickupAddress?.let { " — $it" } ?: ""),
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            ride.destination,
                            style = MaterialTheme.typography.titleMedium,
                            color = MaterialTheme.colorScheme.onSurface,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                if (ride.delayMinutes > 0 && ride.pickedUpAt == null) {
                    CalloutBanner(
                        icon = Icons.Outlined.Schedule,
                        text = stringResource(R.string.ride_driver_delay, ride.delayMinutes),
                        containerColor = c.warningSoft,
                        contentColor = c.warning,
                    )
                }
                if (ride.pickedUpAt == null) {
                    ride.arrivedAtGateAt?.takeIf { it.isNotBlank() }?.let { arrived ->
                        CalloutBanner(
                            icon = Icons.Outlined.DirectionsCar,
                            text = stringResource(R.string.ride_arrived_gate, KlTime.time(arrived)),
                            containerColor = c.infoSoft,
                            contentColor = c.info,
                        )
                    }
                }
                if (ride.needsAttention) {
                    CalloutBanner(
                        icon = Icons.Outlined.WarningAmber,
                        text = stringResource(R.string.ride_attention) +
                            (if (ride.attentionReason.isNotBlank()) ": ${ride.attentionReason}" else ""),
                        containerColor = c.warningSoft,
                        contentColor = c.warning,
                    )
                }

                ride.driver?.let { driver ->
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                    ) {
                        MemberAvatar(
                            name = driver.name ?: "",
                            photoUrl = driver.photoFileId?.let(container::fileUrl),
                            avatarColor = driver.avatarColor,
                            avatarIcon = driver.avatarIcon,
                            size = 36.dp,
                        )
                        Column(Modifier.weight(1f)) {
                            Text(
                                driver.name?.takeIf { it.isNotBlank() } ?: "—",
                                style = MaterialTheme.typography.titleSmall,
                                color = MaterialTheme.colorScheme.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            val vehicleSummary = driver.vehicle?.let { v ->
                                listOfNotNull(
                                    v.color?.takeIf { it.isNotBlank() },
                                    v.model.takeIf { it.isNotBlank() },
                                    v.plate?.takeIf { it.isNotBlank() },
                                ).joinToString(" · ")
                            }.orEmpty()
                            if (vehicleSummary.isNotBlank()) {
                                Text(
                                    vehicleSummary,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        driver.phone?.takeIf { it.isNotBlank() }?.let { phone ->
                            FilledTonalIconButton(onClick = { dialPhone(context, phone) }) {
                                Icon(
                                    Icons.Outlined.Call,
                                    contentDescription = stringResource(R.string.common_call),
                                )
                            }
                        }
                    }
                }

                val actionHintRes = when {
                    ride.viewer.isPassenger && ride.status == "pending_passenger" -> R.string.home_action_respond
                    ride.viewer.isPassenger && (ride.status == "confirmed" || ride.status == "in_progress") && ride.pickedUpAt == null ->
                        R.string.home_action_readiness
                    else -> null
                }
                if (actionHintRes != null) {
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceContainerLow,
                        shape = MaterialTheme.shapes.small,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            Modifier.padding(horizontal = Spacing.xs, vertical = Spacing.xxs + 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Icon(
                                Icons.Outlined.TouchApp,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(16.dp),
                            )
                            Text(
                                stringResource(actionHintRes),
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                    }
                }
            }
        }
    }
}

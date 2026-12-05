package org.pjstatecm.graceride.ui.screens.events

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.clickable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.EventAvailable
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.ui.theme.graceRidePrimaryButtonColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import org.pjstatecm.graceride.ui.components.AdaptiveContentFrame
import org.pjstatecm.graceride.ui.components.AdaptiveTabRow
import org.pjstatecm.graceride.ui.components.NotificationBellButton
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.EventItem
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.domain.RideStatus
import org.pjstatecm.graceride.domain.RideStatusKind
import org.pjstatecm.graceride.ui.AppRoute
import org.pjstatecm.graceride.ui.LocalBottomBarClearance
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.AnimatedOfflineBanner
import org.pjstatecm.graceride.ui.components.DayOption
import org.pjstatecm.graceride.ui.components.DayStrip
import org.pjstatecm.graceride.ui.components.EmptyView
import org.pjstatecm.graceride.ui.components.ErrorView
import org.pjstatecm.graceride.ui.components.EventCard
import org.pjstatecm.graceride.ui.components.EventIcon
import org.pjstatecm.graceride.ui.components.GraceRideSpringEasing
import org.pjstatecm.graceride.ui.components.InlineButtonSpinner
import org.pjstatecm.graceride.ui.components.ScheduleTimeline
import org.pjstatecm.graceride.ui.components.SkeletonLoadingList
import org.pjstatecm.graceride.ui.components.TimelineBadge
import org.pjstatecm.graceride.ui.components.TimelineKind
import org.pjstatecm.graceride.ui.components.TimelineNode
import org.pjstatecm.graceride.ui.components.TimelineState
import org.pjstatecm.graceride.ui.components.animatorsEnabled
import org.pjstatecm.graceride.ui.components.friendlyTime
import org.pjstatecm.graceride.ui.theme.LocalStatusColors
import org.pjstatecm.graceride.ui.theme.Spacing

private data class DatedNode(
    val sortAt: String,
    val dayKey: String,
    val node: TimelineNode,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventsScreen(container: AppContainer, nav: NavHostController) {
    val vm: EventsViewModel = viewModel(factory = EventsViewModel.factory(container))
    val state by vm.state.collectAsStateWithLifecycle()
    val snackbar = remember { SnackbarHostState() }
    val context = LocalContext.current
    val resources = LocalResources.current
    val view = LocalView.current
    val authState by container.auth.state.collectAsStateWithLifecycle()
    val currentMe = (authState as? org.pjstatecm.graceride.data.repo.AuthState.SignedIn)?.me ?: container.auth.me
    val canCreateEvent = currentMe?.can("events", "create") == true
    LaunchedEffect(canCreateEvent, state.tab) {
        if (!canCreateEvent && state.tab == 3) {
            vm.setTab(0)
        }
    }
    val publishedNotice = stringResource(R.string.event_published_notice)
    val unpublishedNotice = stringResource(R.string.event_unpublished_notice)
    var pendingPublish by remember { mutableStateOf<EventItem?>(null) }
    var pendingUnpublish by remember { mutableStateOf<EventItem?>(null) }
    var onlyGoing by rememberSaveable { mutableStateOf(false) }
    val lifecycleOwner = LocalLifecycleOwner.current
    var resumedOnce by rememberSaveable { mutableStateOf(false) }
    val scannerUnavailableMsg = stringResource(R.string.event_scanner_unavailable)
    val scope = rememberCoroutineScope()

    LaunchedEffect(currentMe?.id, state.tab) {
        if (currentMe != null && state.tab == 0) {
            vm.loadActiveCheckins()
        }
    }

    DisposableEffect(lifecycleOwner) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                if (resumedOnce) {
                    vm.refresh()
                    vm.loadActiveCheckins()
                } else {
                    resumedOnce = true
                }
            }
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }

    LaunchedEffect(state.message) {
        state.message?.let {
            snackbar.showSnackbar(it)
            vm.clearMessage()
        }
    }
    LaunchedEffect(state.actionNotice) {
        when (state.actionNotice) {
            EventActionNotice.PUBLISHED -> snackbar.showSnackbar(publishedNotice)
            EventActionNotice.UNPUBLISHED -> snackbar.showSnackbar(unpublishedNotice)
            null -> Unit
        }
        if (state.actionNotice != null) vm.clearNotice()
    }

    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize()) {
            val unreadCount = currentMe?.unread ?: 0
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = Spacing.sm, end = Spacing.xxs, top = Spacing.xs, bottom = Spacing.xxs),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    stringResource(R.string.events_title),
                    style = MaterialTheme.typography.headlineSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                val unreadState = if (unreadCount > 0) {
                    stringResource(R.string.notif_a11y_unread_count, unreadCount)
                } else {
                    null
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (canCreateEvent) {
                        FilledTonalButton(
                            onClick = { nav.navigate(AppRoute.EventNew()) },
                            contentPadding = PaddingValues(horizontal = Spacing.sm, vertical = 4.dp),
                        ) {
                            Icon(Icons.Outlined.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.event_create_btn), style = MaterialTheme.typography.labelLarge)
                        }
                    }
                    NotificationBellButton(
                        unreadCount = unreadCount,
                        onClick = { nav.navigate(AppRoute.Notifications) },
                        contentDescription = stringResource(R.string.notif_title),
                        modifier = Modifier.semantics {
                            if (unreadState != null) stateDescription = unreadState
                        },
                    )
                }
            }
            val tabItems: @Composable () -> Unit = {
                Tab(
                    selected = state.tab == 0,
                    onClick = { UiHaptics.tick(view); vm.setTab(0) },
                    text = { Text(stringResource(R.string.events_tab_upcoming), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                )
                Tab(
                    selected = state.tab == 1,
                    onClick = { UiHaptics.tick(view); vm.setTab(1) },
                    text = { Text(stringResource(R.string.events_tab_my_schedule), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                )
                Tab(
                    selected = state.tab == 2,
                    onClick = { UiHaptics.tick(view); vm.setTab(2) },
                    text = { Text(stringResource(R.string.events_tab_past), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                )
                if (canCreateEvent) {
                    Tab(
                        selected = state.tab == 3,
                        onClick = { UiHaptics.tick(view); vm.setTab(3) },
                        text = { Text(stringResource(R.string.events_tab_managing), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
            AdaptiveTabRow(
                selectedTabIndex = state.tab.coerceIn(0, if (canCreateEvent) 3 else 2),
                scrollableBelow = if (canCreateEvent) 560.dp else 400.dp,
                edgePadding = Spacing.xs,
            ) {
                tabItems()
            }

            AnimatedOfflineBanner(
                visible = !state.loading && state.offline,
                modifier = Modifier.padding(horizontal = Spacing.sm, vertical = Spacing.xxs),
            )

            val tabSnapshots = remember { mutableStateMapOf<Int, EventsUiState>() }
            LaunchedEffect(state.tab, state.loading, state) {
                if (!state.loading) {
                    tabSnapshots[state.tab] = state
                }
            }

            AdaptiveContentFrame(maxWidth = 920.dp, compactHorizontalPadding = 0.dp, modifier = Modifier.weight(1f)) {
                AnimatedContent(
                    targetState = state.tab,
                    transitionSpec = {
                        if (animatorsEnabled()) {
                            val dir = if (targetState > initialState) 1 else -1
                            (slideInHorizontally(tween(240, easing = GraceRideSpringEasing)) { it * dir } +
                                fadeIn(tween(180)))
                                .togetherWith(
                                    slideOutHorizontally(tween(220, easing = GraceRideSpringEasing)) { (-it / 3) * dir } +
                                        fadeOut(tween(140)),
                                )
                        } else {
                            fadeIn(tween(120)).togetherWith(fadeOut(tween(100)))
                        }
                    },
                    label = "events_tab",
                    modifier = Modifier.fillMaxSize(),
                ) { tab ->
                val tabState = if (tab == state.tab) state else (tabSnapshots[tab] ?: state)
                val innerMode = when {
                    tabState.loading -> "loading"
                    tabState.error != null && tabState.events.isEmpty() -> "error"
                    else -> "content"
                }
                Crossfade(
                    targetState = innerMode,
                    animationSpec = tween(180),
                    label = "events_tab_state_$tab",
                ) { mode ->
                    when (mode) {
                        "loading" -> SkeletonLoadingList(count = 4)
                        "error" -> ErrorView(tabState.error ?: "", onRetry = vm::refresh)
                        else -> when (tab) {
                            1 -> MyScheduleContent(tabState, vm::refresh, { UiHaptics.tick(view); vm.selectDay(it) }, { vm.setTab(0) }, nav)
                            3 -> ManagingContent(
                                state = tabState,
                                onRefresh = vm::refresh,
                                onToggleHideDrafts = vm::toggleHideDrafts,
                                onOpenEvent = { nav.navigate(AppRoute.EventDetail(it)) },
                                onPublishClick = { pendingPublish = it },
                                onUnpublishClick = { pendingUnpublish = it },
                            )
                            else -> {
                                val isUpcomingTab = tab == 0
                                val hasSignedUp = isUpcomingTab && tabState.events.any {
                                    it.mySignup?.status == "going" || it.mySignup?.status == "waitlist"
                                }
                                val visibleEvents = if (isUpcomingTab && onlyGoing && hasSignedUp) {
                                    tabState.events.filter { it.mySignup?.status == "going" || it.mySignup?.status == "waitlist" }
                                } else {
                                    tabState.events
                                }
                                PullToRefreshBox(isRefreshing = tabState.refreshing, onRefresh = vm::refresh) {
                                    val bottomClearance = LocalBottomBarClearance.current
                                    LazyColumn(
                                        Modifier.fillMaxSize().padding(horizontal = Spacing.sm),
                                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                                        contentPadding = PaddingValues(top = Spacing.xs, bottom = Spacing.xs + bottomClearance),
                                    ) {
                                        if (isUpcomingTab && tabState.checkinEvents.isNotEmpty()) {
                                            item(key = "active-checkin-banner") {
                                                val firstCheckin = tabState.checkinEvents.first()
                                                OutlinedCard(
                                                    onClick = { nav.navigate(AppRoute.EventDetail(firstCheckin.id, openCheckin = true)) },
                                                    modifier = Modifier.fillMaxWidth(),
                                                ) {
                                                    Column(
                                                        Modifier
                                                            .fillMaxWidth()
                                                            .padding(horizontal = Spacing.sm, vertical = Spacing.sm),
                                                        verticalArrangement = Arrangement.spacedBy(Spacing.sm),
                                                    ) {
                                                        Row(
                                                            Modifier.fillMaxWidth(),
                                                            verticalAlignment = Alignment.CenterVertically,
                                                            horizontalArrangement = Arrangement.spacedBy(Spacing.sm),
                                                        ) {
                                                            Surface(
                                                                color = MaterialTheme.colorScheme.primaryContainer,
                                                                contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                                                shape = CircleShape,
                                                                modifier = Modifier.size(40.dp),
                                                            ) {
                                                                Box(contentAlignment = Alignment.Center) {
                                                                    Icon(Icons.Outlined.QrCodeScanner, contentDescription = null, modifier = Modifier.size(20.dp))
                                                                }
                                                            }
                                                            Column(Modifier.weight(1f)) {
                                                                Text(
                                                                    stringResource(R.string.events_active_checkin),
                                                                    style = MaterialTheme.typography.labelMedium,
                                                                    color = MaterialTheme.colorScheme.primary,
                                                                    maxLines = 1,
                                                                    overflow = TextOverflow.Ellipsis,
                                                                )
                                                                Text(
                                                                    firstCheckin.title,
                                                                    style = MaterialTheme.typography.titleSmall,
                                                                    maxLines = 2,
                                                                    overflow = TextOverflow.Ellipsis,
                                                                )
                                                            }
                                                        }
                                                        FilledTonalButton(
                                                            enabled = !state.checkinBusy,
                                                            modifier = Modifier.fillMaxWidth(),
                                                            onClick = {
                                                                UiHaptics.tick(view)
                                                                org.pjstatecm.graceride.platform.launchNativeQrScanner(
                                                                    context = context,
                                                                    onResult = { raw ->
                                                                        val parsed = org.pjstatecm.graceride.platform.parseCheckinInput(raw, firstCheckin.id)
                                                                        val codeVal = when (parsed) {
                                                                            is org.pjstatecm.graceride.platform.CheckinParseResult.Code -> parsed.value.ifBlank { raw.trim() }
                                                                            else -> raw.trim()
                                                                        }
                                                                        vm.checkinByCode(codeVal) { res ->
                                                                            val evTitle = res.title.ifBlank { firstCheckin.title }
                                                                            val msg = resources.getString(
                                                                                if (res.alreadyAttended) R.string.event_checkin_already else R.string.event_checkin_success,
                                                                                evTitle,
                                                                            )
                                                                            scope.launch { snackbar.showSnackbar(msg) }
                                                                        }
                                                                    },
                                                                    onUnavailable = {
                                                                        scope.launch { snackbar.showSnackbar(scannerUnavailableMsg) }
                                                                        nav.navigate(AppRoute.EventDetail(firstCheckin.id, openCheckin = true))
                                                                    },
                                                                )
                                                            },
                                                        ) {
                                                            if (state.checkinBusy) {
                                                                InlineButtonSpinner()
                                                            } else {
                                                                Icon(Icons.Outlined.QrCodeScanner, contentDescription = null, modifier = Modifier.size(18.dp))
                                                                Spacer(Modifier.width(Spacing.xxs))
                                                                Text(
                                                                    stringResource(R.string.events_scan_qr_checkin),
                                                                    maxLines = 1,
                                                                    overflow = TextOverflow.Ellipsis,
                                                                )
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if (hasSignedUp) {
                                            item(key = "filter-going") {
                                                FilterChip(
                                                    selected = onlyGoing,
                                                    onClick = { UiHaptics.tick(view); onlyGoing = !onlyGoing },
                                                    label = { Text(stringResource(R.string.events_filter_going)) },
                                                )
                                            }
                                        }
                                        if (visibleEvents.isEmpty()) item(key = "events-empty") { EmptyView(stringResource(R.string.events_empty)) }
                                        items(visibleEvents, key = { it.id }) { event ->
                                            val needed = if (isUpcomingTab) tabState.requestsByEvent[event.id] ?: 0 else 0
                                            val nowKl = KlTime.nowStamp()
                                            val notStartedYet = event.startsAt.take(16).replace('T', ' ') >= nowKl
                                            val unsigned = event.mySignup == null || event.mySignup.status == "cancelled"
                                            val canQuickRsvp = isUpcomingTab &&
                                                unsigned &&
                                                event.status == "published" &&
                                                notStartedYet &&
                                                (event.signupDeadline.isNullOrBlank() ||
                                                    event.signupDeadline.take(16).replace('T', ' ') >= nowKl)
                                            val primaryRideRef = event.myRide ?: event.myReturnRide
                                            val isGoingEvent = event.mySignup?.status == "going"
                                            val transportSummary = when {
                                                primaryRideRef != null -> stringResource(RideStatus.labelRes(primaryRideRef.status))
                                                isGoingEvent && event.mySignup?.selfTransport == true -> stringResource(R.string.event_going_own_way)
                                                isGoingEvent && notStartedYet -> stringResource(R.string.event_workflow_transport_pending)
                                                else -> null
                                            }
                                            val canBookMissingLeg = isGoingEvent &&
                                                notStartedYet &&
                                                currentMe?.can("rides", "create") == true &&
                                                (event.myRide == null || event.myReturnRide == null) &&
                                                event.mySignup?.selfTransport != true
                                            val transportActionLabel = when {
                                                primaryRideRef != null -> stringResource(R.string.notif_action_view)
                                                canBookMissingLeg -> stringResource(R.string.ride_request)
                                                else -> null
                                            }
                                            val onTransportAction: (() -> Unit)? = when {
                                                primaryRideRef != null -> ({ nav.navigate(AppRoute.RideDetail(primaryRideRef.id)) })
                                                canBookMissingLeg -> ({
                                                    nav.navigate(AppRoute.RideNew(event.id))
                                                })
                                                else -> null
                                            }
                                            EventCard(
                                                event,
                                                onClick = { nav.navigate(AppRoute.EventDetail(event.id)) },
                                                modifier = Modifier.animateItem(),
                                                ridesNeeded = needed,
                                                showSpotsLeft = isUpcomingTab,
                                                quickRsvpLabel = if (canQuickRsvp) stringResource(R.string.quick_rsvp_btn) else null,
                                                onQuickRsvp = if (canQuickRsvp) ({ vm.openQuickRsvp(event) }) else null,
                                                transportSummary = transportSummary,
                                                transportActionLabel = transportActionLabel,
                                                onTransportAction = onTransportAction,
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
        }
        SnackbarHost(
            hostState = snackbar,
            modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = LocalBottomBarClearance.current),
        )
    }

    pendingPublish?.let { target ->
        AlertDialog(
            onDismissRequest = { pendingPublish = null },
            title = { Text(stringResource(R.string.event_publish)) },
            text = { Text(stringResource(R.string.event_publish_confirm)) },
            confirmButton = {
                TextButton(onClick = {
                    vm.publishEvent(target.id)
                    pendingPublish = null
                }) { Text(stringResource(R.string.common_confirm)) }
            },
            dismissButton = {
                TextButton(onClick = { pendingPublish = null }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }

    pendingUnpublish?.let { target ->
        AlertDialog(
            onDismissRequest = { pendingUnpublish = null },
            title = { Text(stringResource(R.string.event_unpublish)) },
            text = { Text(stringResource(R.string.event_unpublish_confirm)) },
            confirmButton = {
                TextButton(onClick = {
                    vm.unpublishEvent(target.id)
                    pendingUnpublish = null
                }) { Text(stringResource(R.string.common_confirm)) }
            },
            dismissButton = {
                TextButton(onClick = { pendingUnpublish = null }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }

    val quickTarget = state.quickRsvpTarget
    if (quickTarget != null) {
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        var selectedGroupId by remember(quickTarget.id, quickTarget.joinAs) {
            mutableStateOf(quickTarget.joinAs.firstOrNull()?.id)
        }
        val joinedMsg = stringResource(R.string.quick_rsvp_joined)
        val waitlistMsg = stringResource(R.string.quick_rsvp_waitlist)
        val canRideCreate = currentMe?.can("rides", "create") == true
        val canDriveCreate = currentMe?.can("drive", "create") == true

        ModalBottomSheet(onDismissRequest = vm::dismissQuickRsvp, sheetState = sheetState) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = Spacing.sm)
                    .padding(bottom = Spacing.md),
                verticalArrangement = Arrangement.spacedBy(Spacing.sm),
            ) {
                Text(quickTarget.title, style = MaterialTheme.typography.titleLarge)
                if (state.quickRsvpStep == "group") {
                    if (state.quickRsvpLoading) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Spacing.xs)) {
                            InlineButtonSpinner()
                            Text(stringResource(R.string.common_loading), style = MaterialTheme.typography.bodyMedium)
                        }
                    } else if (state.quickRsvpLoadFailed) {
                        state.quickRsvpError?.let { err ->
                            Text(err, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                        }
                        OutlinedButton(
                            onClick = { vm.openQuickRsvp(quickTarget) },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(stringResource(R.string.common_retry))
                        }
                    } else {
                        if (quickTarget.joinAs.isNotEmpty()) {
                            Text(stringResource(R.string.event_join_as_group), style = MaterialTheme.typography.titleSmall)
                            Column {
                                quickTarget.joinAs.forEach { g ->
                                    Row(
                                        Modifier
                                            .fillMaxWidth()
                                            .clickable { selectedGroupId = g.id }
                                            .padding(vertical = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        RadioButton(
                                            selected = selectedGroupId == g.id,
                                            onClick = { selectedGroupId = g.id },
                                        )
                                        Text(g.name, style = MaterialTheme.typography.bodyMedium)
                                    }
                                }
                            }
                        }
                        state.quickRsvpError?.let { err ->
                            Text(err, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                        }
                        Button(
                            onClick = {
                                vm.confirmQuickRsvp(
                                    asGroupId = selectedGroupId,
                                    onWaitlistDone = { status ->
                                        scope.launch {
                                            snackbar.showSnackbar(if (status == "waitlist") waitlistMsg else joinedMsg)
                                        }
                                    },
                                    onJoinedNoTransport = {},
                                )
                            },
                            enabled = !state.quickRsvpBusy && (quickTarget.joinAs.isEmpty() || selectedGroupId != null),
                            colors = graceRidePrimaryButtonColors(),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            if (state.quickRsvpBusy) {
                                InlineButtonSpinner()
                            } else {
                                val full = quickTarget.capacity > 0 && quickTarget.going >= quickTarget.capacity
                                Text(stringResource(if (full) R.string.event_waitlist else R.string.event_signup))
                            }
                        }
                    }
                } else {
                    Text(joinedMsg, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
                    Text(stringResource(R.string.quick_rsvp_transport_title), style = MaterialTheme.typography.titleSmall)
                    if (canRideCreate) {
                        Button(
                            onClick = {
                                val eid = quickTarget.id
                                vm.dismissQuickRsvp()
                                nav.navigate(AppRoute.RideNew(eventId = eid))
                            },
                            colors = graceRidePrimaryButtonColors(),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Outlined.DirectionsCar, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(Spacing.xs))
                            Text(stringResource(R.string.event_need_ride))
                        }
                    }
                    if (canDriveCreate) {
                        OutlinedButton(
                            onClick = {
                                val eid = quickTarget.id
                                vm.dismissQuickRsvp()
                                nav.navigate(AppRoute.EventDetail(eid))
                            },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(stringResource(R.string.event_offer_drive))
                        }
                    }
                    TextButton(
                        onClick = vm::quickRsvpSelfTransport,
                        enabled = !state.quickRsvpBusy,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(stringResource(R.string.event_going_own_way))
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ManagingContent(
    state: EventsUiState,
    onRefresh: () -> Unit,
    onToggleHideDrafts: () -> Unit,
    onOpenEvent: (Long) -> Unit,
    onPublishClick: (EventItem) -> Unit,
    onUnpublishClick: (EventItem) -> Unit,
) {
    PullToRefreshBox(isRefreshing = state.refreshing, onRefresh = onRefresh) {
        val bottomClearance = LocalBottomBarClearance.current
        LazyColumn(
            Modifier.fillMaxSize().padding(horizontal = Spacing.sm),
            verticalArrangement = Arrangement.spacedBy(Spacing.xs),
            contentPadding = PaddingValues(top = Spacing.xs, bottom = Spacing.xs + bottomClearance),
        ) {
            item {
                val filterLabel = if (!state.hideDrafts && state.draftCount > 0) {
                    stringResource(R.string.events_hide_drafts_count, state.draftCount)
                } else {
                    stringResource(R.string.events_hide_drafts)
                }
                FilterChip(
                    selected = state.hideDrafts,
                    onClick = onToggleHideDrafts,
                    label = { Text(filterLabel) },
                )
            }
            if (state.events.isEmpty()) {
                item {
                    if (state.hideDrafts) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                            modifier = Modifier.fillMaxWidth().padding(vertical = Spacing.lg),
                        ) {
                            EmptyView(stringResource(R.string.events_drafts_hidden_empty))
                            OutlinedButton(onClick = onToggleHideDrafts) {
                                Text(stringResource(R.string.events_show_drafts))
                            }
                        }
                    } else {
                        EmptyView(stringResource(R.string.events_empty))
                    }
                }
            }
            items(state.events, key = { it.id }) { event ->
                val busy = state.busyEventId == event.id
                ManagingEventCard(
                    event = event,
                    busy = busy,
                    onClick = { onOpenEvent(event.id) },
                    onPublishClick = { onPublishClick(event) },
                    onUnpublishClick = { onUnpublishClick(event) },
                    modifier = Modifier.animateItem(),
                )
            }
        }
    }
}

@Composable
private fun ManagingEventCard(
    event: EventItem,
    busy: Boolean,
    onClick: () -> Unit,
    onPublishClick: () -> Unit,
    onUnpublishClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = LocalStatusColors.current
    OutlinedCard(onClick = onClick, modifier = modifier.fillMaxWidth()) {
        Column(Modifier.padding(Spacing.sm), verticalArrangement = Arrangement.spacedBy(Spacing.xs)) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.weight(1f),
                ) {
                    EventIcon(icon = event.icon, kind = event.kind, size = 22.dp)
                    Text(
                        event.title,
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                }
                if (event.status == "draft") {
                    Surface(color = c.warningSoft, contentColor = c.warning, shape = CircleShape) {
                        Text(
                            stringResource(R.string.event_status_draft),
                            style = MaterialTheme.typography.labelMedium,
                            modifier = Modifier.padding(horizontal = Spacing.xs, vertical = Spacing.xxs),
                        )
                    }
                } else if (event.status == "cancelled") {
                    Surface(color = c.dangerSoft, contentColor = c.danger, shape = CircleShape) {
                        Text(
                            stringResource(R.string.event_status_cancelled),
                            style = MaterialTheme.typography.labelMedium,
                            modifier = Modifier.padding(horizontal = Spacing.xs, vertical = Spacing.xxs),
                        )
                    }
                } else if (event.status == "finished") {
                    Surface(color = c.infoSoft, contentColor = c.info, shape = CircleShape) {
                        Text(
                            stringResource(R.string.event_status_finished),
                            style = MaterialTheme.typography.labelMedium,
                            modifier = Modifier.padding(horizontal = Spacing.xs, vertical = Spacing.xxs),
                        )
                    }
                }
            }
            Text(
                friendlyTime(event.startsAt) + (if (event.location.isNotBlank()) " · " + event.location else ""),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (event.canPublish || event.canUnpublish) {
                Row(horizontalArrangement = Arrangement.spacedBy(Spacing.xs)) {
                    if (event.canPublish) {
                        Button(onClick = onPublishClick, enabled = !busy) {
                            if (busy) {
                                InlineButtonSpinner(color = MaterialTheme.colorScheme.onPrimary)
                            } else {
                                Text(stringResource(R.string.event_publish))
                            }
                        }
                    }
                    if (event.canUnpublish) {
                        OutlinedButton(onClick = onUnpublishClick, enabled = !busy) {
                            if (busy) {
                                InlineButtonSpinner()
                            } else {
                                Text(stringResource(R.string.event_unpublish))
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MyScheduleContent(
    state: EventsUiState,
    onRefresh: () -> Unit,
    onSelectDay: (String) -> Unit,
    onBrowseUpcoming: () -> Unit,
    nav: NavHostController,
) {
    val dayGroups = buildScheduleGroups(state, nav)
    val days = dayGroups.map { (dayKey, _) ->
        DayOption(
            key = dayKey,
            weekday = KlTime.weekdayShort(dayKey),
            dateLabel = KlTime.dayMonthShort(dayKey),
        )
    }
    val effectiveDay = if (state.selectedDay != "all" && days.any { it.key == state.selectedDay }) {
        state.selectedDay
    } else {
        "all"
    }
    val visibleGroups = if (effectiveDay == "all") dayGroups else dayGroups.filter { it.first == effectiveDay }

    PullToRefreshBox(isRefreshing = state.refreshing, onRefresh = onRefresh) {
        val bottomClearance = LocalBottomBarClearance.current
        if (dayGroups.isEmpty()) {
            LazyColumn(
                Modifier.fillMaxSize().padding(Spacing.sm),
                contentPadding = PaddingValues(bottom = bottomClearance),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                item {
                    EmptyView(
                        text = stringResource(R.string.events_schedule_empty_title),
                        icon = Icons.Outlined.EventAvailable,
                        subtitle = stringResource(R.string.events_schedule_empty_desc),
                        actionLabel = stringResource(R.string.events_browse_upcoming),
                        onAction = onBrowseUpcoming,
                    )
                }
            }
        } else {
            LazyColumn(
                Modifier.fillMaxSize().padding(horizontal = Spacing.sm),
                verticalArrangement = Arrangement.spacedBy(Spacing.sm),
                contentPadding = PaddingValues(top = Spacing.xs, bottom = Spacing.xs + bottomClearance),
            ) {
                if (days.size >= 2) {
                    item {
                        DayStrip(
                            days = days,
                            selectedDay = effectiveDay,
                            onSelect = onSelectDay,
                            allLabel = stringResource(R.string.events_all_days),
                        )
                    }
                }
                items(visibleGroups, key = { it.first }) { (dayKey, nodes) ->
                    Column(
                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                        modifier = Modifier.animateItem(),
                    ) {
                        if (effectiveDay == "all") {
                            Text(
                                KlTime.displayDate(dayKey),
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        OutlinedCard(Modifier.fillMaxWidth()) {
                            ScheduleTimeline(
                                items = nodes,
                                modifier = Modifier.padding(Spacing.sm),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun buildScheduleGroups(
    state: EventsUiState,
    nav: NavHostController,
): List<Pair<String, List<TimelineNode>>> {
    val dated = mutableListOf<DatedNode>()
    val ridesByEvent = state.myRides.filter { !it.isProxy }.mapNotNull { ride -> ride.event?.id?.let { it to ride } }.toMap()
    val drivesByEvent = state.myDrives.mapNotNull { ride -> ride.event?.id?.let { it to ride } }.toMap()

    state.events
        .filter { it.mySignup?.status == "going" || it.mySignup?.status == "waitlist" }
        .forEach { event ->
            val going = event.mySignup?.status == "going"
            val hasTransport = event.myRide != null ||
                event.myReturnRide != null ||
                event.mySignup?.selfTransport == true ||
                ridesByEvent.containsKey(event.id) ||
                drivesByEvent.containsKey(event.id)
            val subtitle = buildString {
                if (event.location.isNotBlank()) append(event.location)
                if (going && !hasTransport) {
                    if (isNotEmpty()) append(" · ")
                    append(stringResource(R.string.event_workflow_transport_pending))
                }
            }.ifBlank { null }
            val dayKey = KlTime.date(event.startsAt)
            if (dayKey.length == 10) {
                dated += DatedNode(
                    sortAt = event.startsAt,
                    dayKey = dayKey,
                    node = TimelineNode(
                        id = "event-${event.id}",
                        timeLabel = KlTime.time(event.startsAt),
                        title = event.title,
                        subtitle = subtitle,
                        kind = TimelineKind.EVENT,
                        state = if (going) TimelineState.ACTIVE else TimelineState.UPCOMING,
                        badge = TimelineBadge(
                            stringResource(if (going) R.string.event_going else R.string.event_waitlist),
                            if (going) RideStatusKind.ACTIVE else RideStatusKind.PENDING,
                        ),
                        eventIcon = event.icon,
                        eventKind = event.kind,
                        onClick = { nav.navigate(AppRoute.EventDetail(event.id)) },
                    ),
                )
            }
        }

    val seenRides = mutableSetOf<Long>()
    state.myRides.forEach { ride ->
        if (!seenRides.add(ride.id)) return@forEach
        val isReturn = ride.leg == "return"
        val dayKey = KlTime.date(ride.pickupAt)
        val proxyName = if (ride.isProxy && !ride.proxy?.riderName.isNullOrBlank()) ride.proxy!!.riderName else null
        if (dayKey.length == 10) {
            dated += DatedNode(
                sortAt = ride.pickupAt,
                dayKey = dayKey,
                node = TimelineNode(
                    id = "ride-${ride.id}",
                    timeLabel = KlTime.time(ride.pickupAt),
                    title = if (proxyName != null) {
                        "$proxyName · " + (if (isReturn) stringResource(R.string.event_return_ride)
                        else stringResource(R.string.event_timeline_ride_to, ride.destination))
                    } else if (isReturn) {
                        stringResource(R.string.event_return_ride)
                    } else {
                        stringResource(R.string.event_timeline_ride_to, ride.destination)
                    },
                    subtitle = listOfNotNull(ride.driver?.name, ride.area.name).joinToString(" · ").ifBlank { null },
                    kind = if (isReturn) TimelineKind.RETURN else TimelineKind.RIDE,
                    state = scheduleStateForRide(ride.status),
                    badge = TimelineBadge(stringResource(RideStatus.labelRes(ride.status)), RideStatus.kind(ride.status)),
                    onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                ),
            )
        }
    }

    state.myDrives.forEach { ride ->
        val riderName = org.pjstatecm.graceride.domain.RideDisplay.riderShortDisplay(ride)
        val dayKey = KlTime.date(ride.pickupAt)
        if (dayKey.length == 10) {
            dated += DatedNode(
                sortAt = ride.pickupAt,
                dayKey = dayKey,
                node = TimelineNode(
                    id = "drive-${ride.id}",
                    timeLabel = KlTime.time(ride.pickupAt),
                    title = stringResource(R.string.event_timeline_drive_for, riderName),
                    subtitle = org.pjstatecm.graceride.domain.RideDisplay.routeHeadline(ride),
                    kind = TimelineKind.DRIVE,
                    state = scheduleStateForRide(ride.status),
                    badge = TimelineBadge(stringResource(RideStatus.labelRes(ride.status)), RideStatus.kind(ride.status)),
                    onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                ),
            )
        }
    }

    dated.sortBy { KlTime.sortKey(it.sortAt) }
    val grouped = linkedMapOf<String, MutableList<TimelineNode>>()
    dated.forEach { item ->
        grouped.getOrPut(item.dayKey) { mutableListOf() }.add(item.node)
    }
    return grouped.entries.map { it.key to it.value }
}

private fun scheduleStateForRide(status: String): TimelineState = when (status) {
    "completed", "no_show", "alt_transport", "cancelled" -> TimelineState.DONE
    "confirmed", "in_progress" -> TimelineState.ACTIVE
    else -> TimelineState.UPCOMING
}

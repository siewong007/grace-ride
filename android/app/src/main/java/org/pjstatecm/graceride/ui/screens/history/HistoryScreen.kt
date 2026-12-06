package org.pjstatecm.graceride.ui.screens.history

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.History
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.data.api.Ride
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.notifications.RealtimeEvent
import org.pjstatecm.graceride.ui.AppRoute
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.AdaptiveContentFrame
import org.pjstatecm.graceride.ui.components.AnimatedOfflineBanner
import org.pjstatecm.graceride.ui.components.EmptyView
import org.pjstatecm.graceride.ui.components.ErrorView
import org.pjstatecm.graceride.ui.components.InlineButtonSpinner
import org.pjstatecm.graceride.ui.components.RideCard
import org.pjstatecm.graceride.ui.components.SectionHeader
import org.pjstatecm.graceride.ui.components.SkeletonLoadingList
import org.pjstatecm.graceride.ui.theme.Spacing
import java.time.YearMonth
import java.time.format.TextStyle
import java.util.Locale

private enum class HistoryFilter { ALL, COMPLETED, CANCELLED, RETURN }

data class HistoryUiState(
    val loading: Boolean = true,
    val refreshing: Boolean = false,
    val loadingMore: Boolean = false,
    val loadMoreError: String? = null,
    val offline: Boolean = false,
    val error: String? = null,
    val rides: List<Ride> = emptyList(),
    val nextBefore: String? = null,
)

class HistoryViewModel(private val container: AppContainer) : ViewModel() {
    private val _state = MutableStateFlow(HistoryUiState())
    val state: StateFlow<HistoryUiState> = _state.asStateFlow()
    private var loadJob: kotlinx.coroutines.Job? = null
    private var moreJob: kotlinx.coroutines.Job? = null

    init {
        load(first = true)
        viewModelScope.launch {
            container.realtimeStream.events.collect { ev ->
                if (ev != RealtimeEvent.Resume && ev != RealtimeEvent.Chat) refresh()
            }
        }
        viewModelScope.launch {
            container.networkMonitor.isOnline.drop(1).filter { it }.collect { refresh() }
        }
    }

    fun clearError() {
        _state.value = _state.value.copy(error = null)
    }

    fun refresh() = load(first = false)

    private fun load(first: Boolean) {
        loadJob?.cancel()
        moreJob?.cancel()
        val me = container.auth.me
        if (me?.can("rides", "view") != true) {
            _state.value = _state.value.copy(loading = false, refreshing = false, loadingMore = false)
            return
        }
        val uid = me.id
        loadJob = viewModelScope.launch {
            _state.value = _state.value.copy(
                loading = first && _state.value.rides.isEmpty(),
                refreshing = !first || _state.value.rides.isNotEmpty(),
                loadingMore = false,
                loadMoreError = null,
            )
            try {
                val page = container.rides.pastPage(before = null, limit = 30)
                withContext(Dispatchers.IO) {
                    container.offlineCache.write(uid, "history_rides", page.items, ListSerializer(Ride.serializer()))
                }
                _state.value = _state.value.copy(
                    loading = false,
                    refreshing = false,
                    loadMoreError = null,
                    rides = page.items,
                    nextBefore = page.nextBefore,
                    error = null,
                    offline = false,
                )
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                val isOffline = e.status == 0
                val cached = if (isOffline && _state.value.rides.isEmpty()) {
                    withContext(Dispatchers.IO) {
                        container.offlineCache.read(uid, "history_rides", ListSerializer(Ride.serializer()))?.data
                    }
                } else {
                    null
                }
                _state.value = _state.value.copy(
                    loading = false,
                    refreshing = false,
                    rides = cached ?: _state.value.rides,
                    error = if (isOffline) null else e.message,
                    offline = isOffline,
                )
            } catch (e: Exception) {
                _state.value = _state.value.copy(
                    loading = false,
                    refreshing = false,
                    error = e.message,
                )
            }
        }
    }

    fun loadMore() {
        val cursor = _state.value.nextBefore ?: return
        if (_state.value.loading || _state.value.loadingMore) return
        moreJob?.cancel()
        moreJob = viewModelScope.launch {
            _state.value = _state.value.copy(loadingMore = true, loadMoreError = null)
            try {
                val page = container.rides.pastPage(before = cursor, limit = 30)
                val merged = (_state.value.rides + page.items).distinctBy { it.id }
                _state.value = _state.value.copy(
                    loadingMore = false,
                    loadMoreError = null,
                    rides = merged,
                    nextBefore = page.nextBefore,
                )
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                _state.value = _state.value.copy(
                    loadingMore = false,
                    loadMoreError = e.message,
                    offline = e.status == 0 || _state.value.offline,
                )
            } catch (e: Exception) {
                _state.value = _state.value.copy(
                    loadingMore = false,
                    loadMoreError = e.message,
                )
            }
        }
    }

    companion object {
        fun factory(container: AppContainer) = viewModelFactory { initializer { HistoryViewModel(container) } }
    }
}

private fun formatMonthLabel(ym: String): String {
    val parsed = runCatching { YearMonth.parse(ym) }.getOrNull() ?: return ym
    val month = parsed.month.getDisplayName(TextStyle.FULL, Locale.getDefault())
    return "$month ${parsed.year}"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HistoryScreen(container: AppContainer, nav: NavHostController) {
    org.pjstatecm.graceride.ui.SecureScreenEffect()
    val vm: HistoryViewModel = viewModel(factory = HistoryViewModel.factory(container))
    val state by vm.state.collectAsStateWithLifecycle()
    val authState by container.auth.state.collectAsStateWithLifecycle()
    val me = (authState as? AuthState.SignedIn)?.me ?: container.auth.me
    val lifecycleOwner = LocalLifecycleOwner.current
    val view = LocalView.current
    val snackbar = remember { SnackbarHostState() }
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    var resumedOnce by rememberSaveable { mutableStateOf(false) }
    var filter by rememberSaveable { mutableStateOf(HistoryFilter.ALL) }

    LaunchedEffect(me?.id) {
        if (me != null && state.rides.isEmpty() && !state.loading) {
            vm.refresh()
        }
    }

    LaunchedEffect(state.error, state.rides.size) {
        val err = state.error
        if (err != null && state.rides.isNotEmpty()) {
            snackbar.showSnackbar(err)
            vm.clearError()
        }
    }

    DisposableEffect(lifecycleOwner) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                if (resumedOnce) vm.refresh() else resumedOnce = true
            }
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }

    val filteredRides = remember(state.rides, filter) {
        when (filter) {
            HistoryFilter.ALL -> state.rides
            HistoryFilter.COMPLETED -> state.rides.filter { it.status == "completed" }
            HistoryFilter.CANCELLED -> state.rides.filter { it.status == "cancelled" }
            HistoryFilter.RETURN -> state.rides.filter { it.leg == "return" }
        }
    }
    val groupedByMonth = remember(filteredRides) {
        filteredRides.groupBy { ride ->
            val d = KlTime.date(ride.pickupAt)
            if (d.length >= 7) d.substring(0, 7) else ""
        }
    }

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.history_title)) },
                navigationIcon = {
                    IconButton(onClick = { nav.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.a11y_back))
                    }
                },
                scrollBehavior = scrollBehavior,
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        val viewMode = when {
            state.loading -> "loading"
            (state.error != null || state.offline) && state.rides.isEmpty() -> "error"
            else -> "content"
        }
        Crossfade(
            targetState = viewMode,
            animationSpec = tween(200),
            label = "history_state",
            modifier = Modifier.padding(padding),
        ) { mode ->
            when (mode) {
                "loading" -> SkeletonLoadingList(count = 4)
                "error" -> ErrorView(
                    message = state.error ?: stringResource(R.string.error_network),
                    onRetry = vm::refresh,
                )
                else -> Column(Modifier.fillMaxSize()) {
                    AnimatedOfflineBanner(
                        visible = state.offline,
                        modifier = Modifier.padding(horizontal = Spacing.sm, vertical = Spacing.xxs),
                    )
                    if (state.rides.isNotEmpty()) {
                        LazyRow(
                            modifier = Modifier.fillMaxWidth(),
                            contentPadding = PaddingValues(horizontal = Spacing.sm, vertical = Spacing.xxs),
                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                        ) {
                            val chips = listOf(
                                HistoryFilter.ALL to R.string.notif_filter_all,
                                HistoryFilter.COMPLETED to R.string.ride_step_done,
                                HistoryFilter.CANCELLED to R.string.ride_status_cancelled,
                                HistoryFilter.RETURN to R.string.ride_leg_return,
                            )
                            items(chips, key = { it.first.name }) { (chipFilter, labelRes) ->
                                FilterChip(
                                    selected = filter == chipFilter,
                                    onClick = {
                                        UiHaptics.tick(view)
                                        filter = chipFilter
                                    },
                                    label = { Text(stringResource(labelRes), maxLines = 1) },
                                )
                            }
                        }
                    }
                    PullToRefreshBox(
                        isRefreshing = state.refreshing,
                        onRefresh = vm::refresh,
                        modifier = Modifier.weight(1f),
                    ) {
                        val listState = rememberLazyListState()
                        val shouldLoadMore by remember(
                            state.nextBefore,
                            state.loadingMore,
                            state.loadMoreError,
                            state.offline,
                            filteredRides.size,
                        ) {
                            derivedStateOf {
                                val total = listState.layoutInfo.totalItemsCount
                                val lastVisible = listState.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
                                state.nextBefore != null &&
                                    !state.loadingMore &&
                                    state.loadMoreError == null &&
                                    !state.offline &&
                                    total > 0 &&
                                    lastVisible >= total - 3
                            }
                        }
                        LaunchedEffect(shouldLoadMore) {
                            if (shouldLoadMore) vm.loadMore()
                        }
                        AdaptiveContentFrame(
                            maxWidth = 920.dp,
                            compactHorizontalPadding = 0.dp,
                            modifier = Modifier.fillMaxSize(),
                        ) {
                            LazyColumn(
                                state = listState,
                                modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.sm),
                                verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                                contentPadding = PaddingValues(vertical = Spacing.xs),
                            ) {
                                if (filteredRides.isEmpty()) {
                                    item(key = "history_empty") {
                                        EmptyView(
                                            text = stringResource(R.string.history_empty),
                                            icon = Icons.Outlined.History,
                                        )
                                    }
                                } else {
                                    groupedByMonth.forEach { (ym, monthRides) ->
                                        if (ym.isNotEmpty()) {
                                            item(key = "month_$ym") {
                                                SectionHeader(formatMonthLabel(ym), count = monthRides.size)
                                            }
                                        }
                                        items(monthRides, key = { it.id }) { ride ->
                                            RideCard(
                                                ride,
                                                photoUrlFor = container::fileUrl,
                                                onClick = { nav.navigate(AppRoute.RideDetail(ride.id)) },
                                                modifier = Modifier.animateItem(),
                                            )
                                        }
                                    }
                                }
                                if (state.loadMoreError != null) {
                                    item(key = "history_load_more_error") {
                                        Text(
                                            state.loadMoreError ?: stringResource(R.string.error_network),
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.error,
                                            modifier = Modifier.padding(top = Spacing.xs),
                                        )
                                    }
                                }
                                if (state.nextBefore != null) {
                                    item(key = "history_load_more") {
                                        OutlinedButton(
                                            onClick = vm::loadMore,
                                            enabled = !state.loadingMore,
                                            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp),
                                        ) {
                                            if (state.loadingMore) {
                                                InlineButtonSpinner()
                                            } else {
                                                Text(
                                                    stringResource(
                                                        if (state.loadMoreError != null) R.string.common_retry
                                                        else R.string.history_load_more,
                                                    ),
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
    }
}

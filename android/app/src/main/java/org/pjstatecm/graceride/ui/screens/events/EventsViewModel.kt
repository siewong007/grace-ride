package org.pjstatecm.graceride.ui.screens.events

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.data.api.CheckinResp
import org.pjstatecm.graceride.data.api.EventItem
import org.pjstatecm.graceride.data.api.Ride
import org.pjstatecm.graceride.data.api.runSuspendCatching
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.notifications.RealtimeEvent

enum class EventActionNotice { PUBLISHED, UNPUBLISHED }

data class EventsUiState(
    val tab: Int = 0,
    val loading: Boolean = true,
    val refreshing: Boolean = false,
    val offline: Boolean = false,
    val error: String? = null,
    val events: List<EventItem> = emptyList(),
    val myRides: List<Ride> = emptyList(),
    val myDrives: List<Ride> = emptyList(),
    val selectedDay: String = "all",
    val checkinEvents: List<EventItem> = emptyList(),
    val checkinBusy: Boolean = false,
    val requestsByEvent: Map<Long, Int> = emptyMap(),
    val hideDrafts: Boolean = false,
    val draftCount: Int = 0,
    val busyEventId: Long? = null,
    val message: String? = null,
    val actionNotice: EventActionNotice? = null,
    val quickRsvpTarget: EventItem? = null,
    val quickRsvpLoading: Boolean = false,
    val quickRsvpLoadFailed: Boolean = false,
    val quickRsvpBusy: Boolean = false,
    val quickRsvpStep: String = "group",
    val quickRsvpError: String? = null,
)

class EventsViewModel(private val container: AppContainer) : ViewModel() {
    private val _state = MutableStateFlow(EventsUiState())
    val state: StateFlow<EventsUiState> = _state.asStateFlow()
    private var loadJob: Job? = null
    private var quickRsvpJob: Job? = null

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

    fun setTab(tab: Int) {
        if (tab == _state.value.tab) return
        _state.value = _state.value.copy(
            tab = tab,
            selectedDay = "all",
            events = emptyList(),
            myRides = emptyList(),
            myDrives = emptyList(),
            error = null,
            loading = true,
        )
        load(first = true)
    }

    fun selectDay(dayKey: String) {
        _state.value = _state.value.copy(selectedDay = dayKey)
    }

    fun toggleHideDrafts() {
        _state.value = _state.value.copy(hideDrafts = !_state.value.hideDrafts, refreshing = true)
        load(first = false)
    }

    fun publishEvent(id: Long) {
        if (_state.value.busyEventId != null) return
        loadJob?.cancel()
        _state.value = _state.value.copy(busyEventId = id, message = null, actionNotice = null)
        viewModelScope.launch {
            try {
                container.events.publish(id)
                reloadData(first = false)
                _state.value = _state.value.copy(actionNotice = EventActionNotice.PUBLISHED)
            } catch (e: ApiException) {
                _state.value = _state.value.copy(message = e.message)
            } finally {
                _state.value = _state.value.copy(busyEventId = null)
            }
        }
    }

    fun unpublishEvent(id: Long) {
        if (_state.value.busyEventId != null) return
        loadJob?.cancel()
        _state.value = _state.value.copy(busyEventId = id, message = null, actionNotice = null)
        viewModelScope.launch {
            try {
                container.events.unpublish(id)
                if (_state.value.hideDrafts) {
                    _state.value = _state.value.copy(draftCount = _state.value.draftCount + 1)
                }
                reloadData(first = false)
                _state.value = _state.value.copy(actionNotice = EventActionNotice.UNPUBLISHED)
            } catch (e: ApiException) {
                _state.value = _state.value.copy(message = e.message)
            } finally {
                _state.value = _state.value.copy(busyEventId = null)
            }
        }
    }

    fun clearMessage() {
        _state.value = _state.value.copy(message = null)
    }

    fun clearNotice() {
        _state.value = _state.value.copy(actionNotice = null)
    }

    fun openQuickRsvp(event: EventItem) {
        quickRsvpJob?.cancel()
        _state.value = _state.value.copy(
            quickRsvpTarget = event,
            quickRsvpLoading = true,
            quickRsvpLoadFailed = false,
            quickRsvpBusy = false,
            quickRsvpStep = "group",
            quickRsvpError = null,
        )
        quickRsvpJob = viewModelScope.launch {
            try {
                val full = container.events.detail(event.id)
                if (_state.value.quickRsvpTarget?.id == event.id) {
                    _state.value = _state.value.copy(
                        quickRsvpTarget = full,
                        quickRsvpLoading = false,
                        quickRsvpLoadFailed = false,
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                if (_state.value.quickRsvpTarget?.id == event.id) {
                    _state.value = _state.value.copy(
                        quickRsvpLoading = false,
                        quickRsvpLoadFailed = true,
                        quickRsvpError = e.message,
                    )
                }
            }
        }
    }

    fun dismissQuickRsvp() {
        quickRsvpJob?.cancel()
        quickRsvpJob = null
        _state.value = _state.value.copy(
            quickRsvpTarget = null,
            quickRsvpLoading = false,
            quickRsvpLoadFailed = false,
            quickRsvpBusy = false,
            quickRsvpError = null,
        )
    }

    fun checkinByCode(code: String, onSuccess: (CheckinResp) -> Unit) {
        val clean = code.trim()
        if (_state.value.checkinBusy || clean.isEmpty()) return
        _state.value = _state.value.copy(checkinBusy = true, message = null)
        viewModelScope.launch {
            try {
                val res = container.events.checkinByCode(clean)
                reloadData(first = false)
                loadActiveCheckins()
                _state.value = _state.value.copy(checkinBusy = false)
                onSuccess(res)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.value = _state.value.copy(checkinBusy = false, message = e.message)
            }
        }
    }

    fun loadActiveCheckins() {
        val uid = container.auth.me?.id ?: return
        viewModelScope.launch {
            runSuspendCatching { container.events.checkinActive() }
                .onSuccess { list ->
                    if (container.auth.me?.id == uid) {
                        _state.value = _state.value.copy(checkinEvents = list)
                    }
                }
        }
    }

    fun confirmQuickRsvp(asGroupId: Long?, onWaitlistDone: (String) -> Unit, onJoinedNoTransport: () -> Unit) {
        val target = _state.value.quickRsvpTarget ?: return
        if (_state.value.quickRsvpBusy) return
        _state.value = _state.value.copy(quickRsvpBusy = true, quickRsvpError = null)
        viewModelScope.launch {
            try {
                val resp = container.events.signup(
                    id = target.id,
                    needRide = false,
                    offerDrive = false,
                    asGroupId = asGroupId,
                )
                reloadData(first = false)
                if (resp.status == "waitlist") {
                    _state.value = _state.value.copy(quickRsvpBusy = false, quickRsvpTarget = null)
                    onWaitlistDone("waitlist")
                } else {
                    val canTransport = container.auth.me?.let { it.can("rides", "create") || it.can("drive", "create") } == true
                    if (canTransport) {
                        _state.value = _state.value.copy(quickRsvpBusy = false, quickRsvpStep = "transport")
                        onJoinedNoTransport()
                    } else {
                        _state.value = _state.value.copy(quickRsvpBusy = false, quickRsvpTarget = null)
                        onWaitlistDone("going")
                    }
                }
            } catch (e: ApiException) {
                _state.value = _state.value.copy(quickRsvpBusy = false, quickRsvpError = e.message)
            }
        }
    }

    fun quickRsvpSelfTransport() {
        val target = _state.value.quickRsvpTarget ?: return
        if (_state.value.quickRsvpBusy) return
        _state.value = _state.value.copy(quickRsvpBusy = true, quickRsvpError = null)
        viewModelScope.launch {
            try {
                container.events.setSelfTransport(target.id, true)
                reloadData(first = false)
                _state.value = _state.value.copy(quickRsvpBusy = false, quickRsvpTarget = null)
            } catch (e: ApiException) {
                _state.value = _state.value.copy(quickRsvpBusy = false, quickRsvpError = e.message)
            }
        }
    }

    fun refresh() = load(first = false)

    private fun load(first: Boolean) {
        loadJob?.cancel()
        _state.value = _state.value.copy(loading = first, refreshing = !first)
        loadJob = viewModelScope.launch {
            reloadData(first)
        }
    }

    private suspend fun reloadData(first: Boolean) {
        val tab = _state.value.tab
        val uid = container.auth.me?.id
        val cacheKey = when (tab) {
            0 -> "events_upcoming"
            2 -> "events_past"
            else -> null
        }
        if (first && uid != null && cacheKey != null) {
            val cached = withContext(Dispatchers.IO) {
                container.offlineCache.read(uid, cacheKey, ListSerializer(EventItem.serializer()))
            }
            if (cached != null && _state.value.events.isEmpty() && _state.value.tab == tab) {
                _state.value = _state.value.copy(
                    loading = false,
                    refreshing = true,
                    events = cached.data,
                )
            } else if (_state.value.tab == tab) {
                _state.value = _state.value.copy(loading = true, refreshing = false)
            }
        } else {
            _state.value = _state.value.copy(loading = first, refreshing = !first)
        }
        try {
            val hideDrafts = _state.value.hideDrafts
            val eventsDeferred = coroutineScope {
                val evDef = async {
                    when (tab) {
                        2 -> container.events.past()
                        3 -> container.events.managing(hideDrafts = hideDrafts)
                        else -> container.events.upcoming()
                    }
                }
                val reqDef = async {
                    if (tab == 0 && container.auth.me?.can("drive") == true) {
                        try {
                            container.rides.driverRequests(mineAreas = true)
                                .mapNotNull { it.event?.id }
                                .groupingBy { it }
                                .eachCount()
                        } catch (_: ApiException) {
                            emptyMap()
                        }
                    } else {
                        emptyMap()
                    }
                }
                val ridesDef = async {
                    if (tab == 1 && container.auth.me?.can("rides") == true) {
                        try {
                            container.rides.upcoming()
                        } catch (_: ApiException) {
                            emptyList()
                        }
                    } else {
                        emptyList()
                    }
                }
                val drivesDef = async {
                    if (tab == 1 && container.auth.me?.can("drive") == true) {
                        try {
                            container.rides.drivingToday(KlTime.today(), KlTime.todayPlusDays(60))
                        } catch (_: ApiException) {
                            emptyList()
                        }
                    } else {
                        emptyList()
                    }
                }
                Triple(
                    evDef.await(),
                    reqDef.await(),
                    ridesDef.await() to drivesDef.await(),
                )
            }
            val events = eventsDeferred.first
            val requestsByEvent = eventsDeferred.second
            val myRides = eventsDeferred.third.first
            val myDrives = eventsDeferred.third.second
            if (uid != null && cacheKey != null) {
                withContext(Dispatchers.IO) {
                    container.offlineCache.write(uid, cacheKey, events, ListSerializer(EventItem.serializer()))
                }
            }
            val draftCount = if (tab == 3 && !hideDrafts) {
                events.count { it.status == "draft" }
            } else {
                _state.value.draftCount
            }
            if (_state.value.tab == tab) {
                _state.value = _state.value.copy(
                    loading = false,
                    refreshing = false,
                    events = events,
                    myRides = myRides,
                    myDrives = myDrives,
                    requestsByEvent = requestsByEvent,
                    draftCount = draftCount,
                    error = null,
                    offline = false,
                )
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: ApiException) {
            if (_state.value.tab == tab) {
                _state.value = _state.value.copy(
                    loading = false, refreshing = false,
                    error = if (e.status == 0) null else e.message,
                    offline = e.status == 0,
                )
            }
        }
    }

    companion object {
        fun factory(container: AppContainer) = viewModelFactory { initializer { EventsViewModel(container) } }
    }
}

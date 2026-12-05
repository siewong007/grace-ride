package org.pjstatecm.graceride.data.cache

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.data.repo.RidesRepository
import org.pjstatecm.graceride.data.session.SecureStore
import java.util.UUID

@Serializable
data class QueuedRideAction(
    val id: String = UUID.randomUUID().toString(),
    val rideId: Long,
    val kind: String,
    val minutes: Int? = null,
    val readinessStatus: String? = null,
    val notes: String? = null,
    val createdAtMs: Long = System.currentTimeMillis(),
)

/**
 * Durable offline queue for high-frequency driver trip status & passenger readiness transitions.
 * Actions triggered offline (`ApiException.status == 0`) are deduplicated per `(rideId, kind)` and
 * flushed in FIFO order when connectivity returns or when the user taps "Sync now".
 */
class OfflineActionQueue(private val store: SecureStore?, private val sessionReady: () -> Boolean = { true }) {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val mutex = Mutex()
    @Volatile
    var sessionGeneration = 0L
        private set

    private val _pending = MutableStateFlow(loadInitial())
    val pending: StateFlow<List<QueuedRideAction>> = _pending.asStateFlow()

    private val _syncing = MutableStateFlow(false)
    val syncing: StateFlow<Boolean> = _syncing.asStateFlow()

    private fun loadInitial(): List<QueuedRideAction> {
        val raw = store?.getString(STORAGE_KEY) ?: return emptyList()
        return runCatching {
            json.decodeFromString(ListSerializer(QueuedRideAction.serializer()), raw)
        }.getOrDefault(emptyList())
    }

    private fun persist(list: List<QueuedRideAction>) {
        if (list.isEmpty()) {
            store?.remove(STORAGE_KEY)
        } else {
            store?.putString(STORAGE_KEY, json.encodeToString(ListSerializer(QueuedRideAction.serializer()), list))
        }
        _pending.value = list
    }

    @Synchronized
    fun enqueue(
        rideId: Long,
        kind: String,
        minutes: Int? = null,
        readinessStatus: String? = null,
        notes: String? = null,
        generation: Long = sessionGeneration,
    ): QueuedRideAction? {
        if (generation != sessionGeneration || !sessionReady()) return null
        val item = QueuedRideAction(
            id = UUID.randomUUID().toString(),
            rideId = rideId,
            kind = kind,
            minutes = minutes,
            readinessStatus = readinessStatus,
            notes = notes,
            createdAtMs = System.currentTimeMillis(),
        )
        val filtered = _pending.value.filterNot { it.rideId == rideId && it.kind == kind }
        if (runCatching { persist(filtered + item) }.isFailure) return null
        return item
    }

    fun pendingForRide(rideId: Long): List<QueuedRideAction> =
        _pending.value.filter { it.rideId == rideId }

    @Synchronized
    fun clear() {
        sessionGeneration++
        persist(emptyList())
    }

    @Synchronized
    private fun remove(action: QueuedRideAction): Boolean {
        val current = _pending.value
        if (action !in current) return false
        persist(current - action)
        return true
    }

    /**
     * Replays queued items in FIFO order.
     * Permanent client errors (e.g. `409 RIDE_STATUS_CHANGED`) retire that action.
     * A session gate, rate limit, or temporary failure pauses the FIFO until another sync.
     */
    suspend fun flush(rides: RidesRepository): Int = mutex.withLock {
        val initial = _pending.value
        if (initial.isEmpty() || !sessionReady()) return@withLock 0
        _syncing.value = true
        var syncedCount = 0
        try {
            for (action in initial) {
                if (!sessionReady()) break
                if (action !in _pending.value) continue
                val succeeded = try {
                    replayAction(rides, action)
                    true
                } catch (e: ApiException) {
                    if (e.status !in 400..499 || e.status in setOf(401, 408, 423, 425, 429) ||
                        e.code == "SESSION_LOCKED" || e.code == "ACCOUNT_PENDING" || e.code == "TERMS_REQUIRED"
                    ) break
                    false
                }
                if (remove(action) && succeeded) syncedCount++
            }
            syncedCount
        } finally {
            _syncing.value = false
        }
    }

    private suspend fun replayAction(rides: RidesRepository, action: QueuedRideAction) {
        when (action.kind) {
            KIND_START -> rides.startRide(action.rideId)
            KIND_ARRIVED_GATE -> rides.arrivedGate(action.rideId)
            KIND_PICKUP -> rides.pickupRide(action.rideId)
            KIND_COMPLETE -> rides.completeRide(action.rideId)
            KIND_DELAY -> rides.driverDelay(action.rideId, action.minutes ?: 10)
            KIND_READINESS -> rides.readiness(action.rideId, action.readinessStatus ?: "ready", action.notes)
        }
    }

    companion object {
        const val STORAGE_KEY = "offline_action_queue_v1"
        const val KIND_START = "start"
        const val KIND_ARRIVED_GATE = "arrived_gate"
        const val KIND_PICKUP = "pickup"
        const val KIND_COMPLETE = "complete"
        const val KIND_DELAY = "delay"
        const val KIND_READINESS = "readiness"
    }
}

import Foundation
import Observation

public struct QueuedRideAction: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var rideId: Int64
    public var kind: String
    public var minutes: Int?
    public var readinessStatus: String?
    public var notes: String?
    public var createdAtMs: Int64

    public init(
        id: String = UUID().uuidString,
        rideId: Int64,
        kind: String,
        minutes: Int? = nil,
        readinessStatus: String? = nil,
        notes: String? = nil,
        createdAtMs: Int64 = PersistentCookieJar.currentMillis()
    ) {
        self.id = id
        self.rideId = rideId
        self.kind = kind
        self.minutes = minutes
        self.readinessStatus = readinessStatus
        self.notes = notes
        self.createdAtMs = createdAtMs
    }
}

/// Durable offline FIFO queue for high-frequency driver trip status & passenger readiness transitions.
@MainActor
@Observable
public final class OfflineActionQueue {
    public static let storageKey = "offline_action_queue_v1"
    public static let kindStart = "start"
    public static let kindArrivedGate = "arrived_gate"
    public static let kindPickup = "pickup"
    public static let kindComplete = "complete"
    public static let kindDelay = "delay"
    public static let kindReadiness = "readiness"

    private let store: SecureStore?
    private let sessionReady: @MainActor () -> Bool
    private var flushTask: Task<Int, Never>?

    public private(set) var sessionGeneration: UInt64 = 0
    public private(set) var pending: [QueuedRideAction] = []
    public private(set) var syncing: Bool = false

    public init(
        store: SecureStore?,
        sessionReady: @escaping @MainActor () -> Bool = { true }
    ) {
        self.store = store
        self.sessionReady = sessionReady
        self.pending = Self.loadInitial(store: store)
    }

    private static func loadInitial(store: SecureStore?) -> [QueuedRideAction] {
        guard let raw = store?.getString(storageKey),
              let data = raw.data(using: .utf8),
              let decoded = try? JSONDecoder().decode([QueuedRideAction].self, from: data) else {
            return []
        }
        return decoded
    }

    private func persist(_ list: [QueuedRideAction]) {
        if list.isEmpty {
            store?.remove(Self.storageKey)
        } else if let data = try? JSONEncoder().encode(list),
                  let raw = String(data: data, encoding: .utf8) {
            store?.putString(Self.storageKey, raw)
        }
        pending = list
    }

    @discardableResult
    public func enqueue(
        rideId: Int64,
        kind: String,
        minutes: Int? = nil,
        readinessStatus: String? = nil,
        notes: String? = nil,
        generation: UInt64? = nil
    ) -> QueuedRideAction? {
        let gen = generation ?? sessionGeneration
        guard gen == sessionGeneration, sessionReady() else { return nil }
        let item = QueuedRideAction(
            rideId: rideId,
            kind: kind,
            minutes: minutes,
            readinessStatus: readinessStatus,
            notes: notes
        )
        let filtered = pending.filter { !($0.rideId == rideId && $0.kind == kind) }
        persist(filtered + [item])
        return item
    }

    public func pendingForRide(_ rideId: Int64) -> [QueuedRideAction] {
        pending.filter { $0.rideId == rideId }
    }

    public func clear() {
        sessionGeneration &+= 1
        persist([])
    }

    @discardableResult
    private func remove(_ action: QueuedRideAction) -> Bool {
        guard let idx = pending.firstIndex(of: action) else { return false }
        var next = pending
        next.remove(at: idx)
        persist(next)
        return true
    }

    /// Replays queued items in FIFO order. Permanent client errors (4xx except transient/auth gates)
    /// retire the single item; session gates, rate limits, or offline errors stop flushing cleanly.
    @discardableResult
    public func flush(rides: RidesRepository) async -> Int {
        if let existing = flushTask {
            return await existing.value
        }
        let task = Task<Int, Never> { @MainActor [weak self] in
            guard let self else { return 0 }
            let snapshot = self.pending
            guard !snapshot.isEmpty, self.sessionReady() else { return 0 }
            let startGen = self.sessionGeneration
            self.syncing = true
            defer { self.syncing = false }

            var syncedCount = 0
            for action in snapshot {
                guard self.sessionGeneration == startGen, self.sessionReady() else { break }
                guard self.pending.contains(action) else { continue }
                let succeeded: Bool
                do {
                    try await self.replayAction(rides: rides, action: action)
                    succeeded = true
                } catch let e as ApiException {
                    let retryStatuses: Set<Int> = [401, 408, 423, 425, 429]
                    let gateCodes: Set<String> = ["SESSION_LOCKED", "ACCOUNT_PENDING", "TERMS_REQUIRED"]
                    if !(400..<500).contains(e.status) || retryStatuses.contains(e.status) || gateCodes.contains(e.code ?? "") {
                        break
                    }
                    succeeded = false
                } catch {
                    break
                }
                guard self.sessionGeneration == startGen else { break }
                if self.remove(action) && succeeded {
                    syncedCount += 1
                }
            }
            return syncedCount
        }
        flushTask = task
        let count = await task.value
        flushTask = nil
        return count
    }

    private func replayAction(rides: RidesRepository, action: QueuedRideAction) async throws {
        switch action.kind {
        case Self.kindStart:
            _ = try await rides.startRide(id: action.rideId)
        case Self.kindArrivedGate:
            _ = try await rides.arrivedGate(id: action.rideId)
        case Self.kindPickup:
            _ = try await rides.pickupRide(id: action.rideId)
        case Self.kindComplete:
            _ = try await rides.completeRide(id: action.rideId)
        case Self.kindDelay:
            _ = try await rides.driverDelay(id: action.rideId, minutes: action.minutes ?? 10)
        case Self.kindReadiness:
            _ = try await rides.readiness(id: action.rideId, status: action.readinessStatus ?? "ready", notes: action.notes)
        default:
            break
        }
    }
}

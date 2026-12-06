import XCTest
@testable import GraceRideKit

@MainActor
final class OfflineActionQueueTests: XCTestCase {

    override func tearDown() {
        MockURLProtocol.reset()
        super.tearDown()
    }

    private func makeRidesRepo(urlSessionConfig: URLSessionConfiguration) -> RidesRepository {
        let container = AppContainer(
            secureStore: InMemorySecureStore(),
            offlineCache: OfflineCache(cacheDir: nil),
            networkMonitor: NetworkMonitor(startMonitoring: false),
            uiDefaults: nil,
            widgetUserDefaults: nil,
            urlSessionConfiguration: urlSessionConfig,
            debugMode: true,
            initialBaseURL: "http://127.0.0.1:8080/"
        )
        return container.rides
    }

    func testEnqueueDeduplicatesSameRideAndKindAndClearBumpsGeneration() {
        let store = InMemorySecureStore()
        let ready = LockedBox(true)
        let queue = OfflineActionQueue(store: store, sessionReady: { ready.value })

        let first = queue.enqueue(rideId: 10, kind: OfflineActionQueue.kindReadiness, readinessStatus: "delayed")
        let second = queue.enqueue(rideId: 10, kind: OfflineActionQueue.kindReadiness, readinessStatus: "ready")
        XCTAssertNotNil(first)
        XCTAssertNotNil(second)
        XCTAssertEqual(queue.pendingForRide(10).count, 1)
        XCTAssertEqual(queue.pendingForRide(10).first?.readinessStatus, "ready")

        // Stale generation is ignored cleanly.
        let gen0 = queue.sessionGeneration
        queue.clear()
        XCTAssertEqual(queue.pending.count, 0)
        XCTAssertGreaterThan(queue.sessionGeneration, gen0)
        XCTAssertNil(queue.enqueue(rideId: 10, kind: OfflineActionQueue.kindStart, generation: gen0))

        // Session locked / signed-out refuses enqueue.
        ready.withValue { $0 = false }
        XCTAssertNil(queue.enqueue(rideId: 11, kind: OfflineActionQueue.kindStart))

        // Rehydrated queue reads persisted JSON from SecureStore.
        ready.withValue { $0 = true }
        XCTAssertNotNil(queue.enqueue(rideId: 12, kind: OfflineActionQueue.kindPickup))
        let rehydrated = OfflineActionQueue(store: store, sessionReady: { true })
        XCTAssertEqual(rehydrated.pending.count, 1)
        XCTAssertEqual(rehydrated.pending.first?.rideId, 12)
    }

    func testFlushReplaysSuccessRetiresPermanent4xxAndStopsOn5xxOrOffline() async {
        let store = InMemorySecureStore()
        let queue = OfflineActionQueue(store: store, sessionReady: { true })
        queue.enqueue(rideId: 1, kind: OfflineActionQueue.kindStart)
        queue.enqueue(rideId: 2, kind: OfflineActionQueue.kindPickup)
        queue.enqueue(rideId: 3, kind: OfflineActionQueue.kindComplete)

        let seenPaths = LockedBox<[String]>([])
        let cfg = URLSessionConfiguration.ephemeral
        cfg.protocolClasses = [MockURLProtocol.self]
        MockURLProtocol.setHandler { req in
            let path = req.url?.path ?? ""
            seenPaths.withValue { $0.append(path) }
            if path == "/api/rides/1/start" {
                return (HTTPURLResponse(url: req.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!, Data(#"{"ok":true}"#.utf8))
            }
            if path == "/api/rides/2/pickup" {
                // Permanent conflict retires ride 2 item but continues to ride 3.
                return (HTTPURLResponse(url: req.url!, statusCode: 409, httpVersion: nil, headerFields: nil)!, Data(#"{"code":"RIDE_STATUS_CHANGED","error":"Conflict"}"#.utf8))
            }
            // Transient 503 stops flushing and preserves ride 3.
            return (HTTPURLResponse(url: req.url!, statusCode: 503, httpVersion: nil, headerFields: nil)!, Data(#"{"error":"Unavailable"}"#.utf8))
        }

        let repo = makeRidesRepo(urlSessionConfig: cfg)
        let synced = await queue.flush(rides: repo)
        XCTAssertEqual(synced, 1)
        XCTAssertEqual(seenPaths.value, ["/api/rides/1/start", "/api/rides/2/pickup", "/api/rides/3/complete"])
        XCTAssertEqual(queue.pending.map(\.rideId), [3])
    }
}

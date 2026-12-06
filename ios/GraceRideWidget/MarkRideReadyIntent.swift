import AppIntents
import Foundation
import GraceRideKit
import WidgetKit

struct MarkRideReadyIntent: AppIntent {
    static let title: LocalizedStringResource = "Mark Ride Ready"
    static let description = IntentDescription("Confirm you are ready for your upcoming church ride pickup.")
    static var authenticationPolicy: IntentAuthenticationPolicy { .requiresLocalDeviceAuthentication }
    static var isDiscoverable: Bool { false }

    @Parameter(title: "Ride ID")
    var rideId: Int

    init() {}

    init(rideId: Int) {
        self.rideId = rideId
    }

    func perform() async throws -> some IntentResult {
        let container = await MainActor.run {
            let suiteDefaults = UserDefaults(suiteName: WidgetSnapshotStore.appGroupSuiteName)
            return AppContainer(widgetUserDefaults: suiteDefaults)
        }
        do {
            let sessionActive: Bool = await MainActor.run {
                guard container.cookieJar.hasCookies(),
                      let raw = container.secureStore.getString(AuthRepository.cachedMeKey),
                      let data = raw.data(using: .utf8),
                      let cachedMe = try? JSONDecoder().decode(Me.self, from: data),
                      !cachedMe.locked,
                      !container.auth.isCachedIdleExpired(cachedMe) else {
                    return false
                }
                return true
            }
            guard sessionActive else {
                await MainActor.run {
                    let suiteDefaults = UserDefaults(suiteName: WidgetSnapshotStore.appGroupSuiteName)
                    WidgetSnapshotStore.clear(store: container.secureStore, userDefaults: suiteDefaults)
                    container.invalidate()
                }
                WidgetCenter.shared.reloadAllTimelines()
                return .result()
            }
            _ = try await container.rides.readiness(id: Int64(rideId), status: Readiness.ready)
            await MainActor.run {
                let suiteDefaults = UserDefaults(suiteName: WidgetSnapshotStore.appGroupSuiteName)
                WidgetSnapshotStore.markReadyLocally(
                    rideId: Int64(rideId),
                    status: Readiness.ready,
                    store: container.secureStore,
                    userDefaults: suiteDefaults
                )
                container.invalidate()
            }
            WidgetCenter.shared.reloadAllTimelines()
            return .result()
        } catch {
            await MainActor.run {
                container.invalidate()
            }
            throw error
        }
    }
}

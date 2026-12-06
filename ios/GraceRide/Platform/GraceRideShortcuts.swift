import AppIntents
import Foundation

#if os(iOS)
struct BookRideIntent: AppIntent {
    static let title: LocalizedStringResource = "Book a Ride"
    static let description = IntentDescription("Open Grace Ride to request a ride for an upcoming event.")
    static let openAppWhenRun: Bool = true

    @MainActor
    func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .graceridePendingRoute, object: "/ride-new")
        return .result()
    }
}

struct OpenEventsIntent: AppIntent {
    static let title: LocalizedStringResource = "View Church Events"
    static let description = IntentDescription("Open upcoming events in Grace Ride.")
    static let openAppWhenRun: Bool = true

    @MainActor
    func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .graceridePendingRoute, object: "/events")
        return .result()
    }
}

struct OpenDriveHubIntent: AppIntent {
    static let title: LocalizedStringResource = "Open Drive Hub"
    static let description = IntentDescription("Open the driver carpool schedule and requests.")
    static let openAppWhenRun: Bool = true

    @MainActor
    func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .graceridePendingRoute, object: "/drive")
        return .result()
    }
}

struct GraceRideShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: BookRideIntent(),
            phrases: [
                "Book a ride in \(.applicationName)",
                "Request church ride in \(.applicationName)",
            ],
            shortTitle: "Book Ride",
            systemImageName: "car.fill"
        )
        AppShortcut(
            intent: OpenEventsIntent(),
            phrases: [
                "Open events in \(.applicationName)",
                "Show church events in \(.applicationName)",
            ],
            shortTitle: "Events",
            systemImageName: "calendar"
        )
        AppShortcut(
            intent: OpenDriveHubIntent(),
            phrases: [
                "Open drive hub in \(.applicationName)",
                "Start driving in \(.applicationName)",
            ],
            shortTitle: "Drive Hub",
            systemImageName: "steeringwheel"
        )
    }
}
#endif

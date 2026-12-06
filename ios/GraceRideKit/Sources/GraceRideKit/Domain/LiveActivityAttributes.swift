import Foundation

#if canImport(ActivityKit) && os(iOS)
import ActivityKit

@available(iOS 16.2, *)
public struct GraceRideActivityAttributes: ActivityAttributes, Sendable {
    public struct ContentState: Codable, Hashable, Sendable {
        public var status: String
        public var etaMins: Int?
        public var driverName: String?
        public var updatedAt: Date

        public init(
            status: String,
            etaMins: Int? = nil,
            driverName: String? = nil,
            updatedAt: Date = Date()
        ) {
            self.status = status
            self.etaMins = etaMins
            self.driverName = driverName
            self.updatedAt = updatedAt
        }
    }

    public var rideId: Int64
    public var eventTitle: String
    public var leg: String

    public init(rideId: Int64, eventTitle: String, leg: String = "outbound") {
        self.rideId = rideId
        self.eventTitle = eventTitle
        self.leg = leg
    }
}
#endif

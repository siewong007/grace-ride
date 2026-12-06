import Foundation

// MARK: - Dynamic Reference Codes & Feature Flags

public struct PublicCodeItem: Codable, Equatable, Hashable, Identifiable, Sendable {
    public var id: String { "\(groupKey):\(code)" }
    public var groupKey: String
    public var code: String
    public var labelEn: String
    public var labelZh: String
    public var labelMs: String
    public var descriptionEn: String
    public var descriptionZh: String
    public var icon: String
    public var colorToken: String
    public var sortOrder: Int
    public var isDefault: Bool
    public var isActive: Bool

    public init(
        groupKey: String = "",
        code: String,
        labelEn: String = "",
        labelZh: String = "",
        labelMs: String = "",
        descriptionEn: String = "",
        descriptionZh: String = "",
        icon: String = "",
        colorToken: String = "",
        sortOrder: Int = 0,
        isDefault: Bool = false,
        isActive: Bool = true
    ) {
        self.groupKey = groupKey
        self.code = code
        self.labelEn = labelEn
        self.labelZh = labelZh
        self.labelMs = labelMs
        self.descriptionEn = descriptionEn
        self.descriptionZh = descriptionZh
        self.icon = icon
        self.colorToken = colorToken
        self.sortOrder = sortOrder
        self.isDefault = isDefault
        self.isActive = isActive
    }

    public func localizedLabel(lang: String) -> String {
        if lang.hasPrefix("zh") {
            return labelZh.isEmpty ? (labelEn.isEmpty ? code : labelEn) : labelZh
        }
        return labelEn.isEmpty ? (labelZh.isEmpty ? code : labelZh) : labelEn
    }

    enum CodingKeys: String, CodingKey {
        case groupKey = "group_key"
        case code
        case labelEn = "label_en"
        case labelZh = "label_zh"
        case labelMs = "label_ms"
        case descriptionEn = "description_en"
        case descriptionZh = "description_zh"
        case icon
        case colorToken = "color_token"
        case sortOrder = "sort_order"
        case isDefault = "is_default"
        case isActive = "is_active"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        groupKey = try c.decodeOrDefault(String.self, forKey: .groupKey, default: "")
        code = try c.decode(String.self, forKey: .code)
        labelEn = try c.decodeOrDefault(String.self, forKey: .labelEn, default: "")
        labelZh = try c.decodeOrDefault(String.self, forKey: .labelZh, default: "")
        labelMs = try c.decodeOrDefault(String.self, forKey: .labelMs, default: "")
        descriptionEn = try c.decodeOrDefault(String.self, forKey: .descriptionEn, default: "")
        descriptionZh = try c.decodeOrDefault(String.self, forKey: .descriptionZh, default: "")
        icon = try c.decodeOrDefault(String.self, forKey: .icon, default: "")
        colorToken = try c.decodeOrDefault(String.self, forKey: .colorToken, default: "")
        sortOrder = try c.decodeOrDefault(Int.self, forKey: .sortOrder, default: 0)
        isDefault = try c.decodeOrDefault(Bool.self, forKey: .isDefault, default: false)
        isActive = try c.decodeOrDefault(Bool.self, forKey: .isActive, default: true)
    }
}

public struct PublicCodeGroup: Codable, Equatable, Sendable {
    public var groupKey: String
    public var nameEn: String
    public var nameZh: String

    enum CodingKeys: String, CodingKey {
        case groupKey = "group_key"
        case nameEn = "name_en"
        case nameZh = "name_zh"
    }
}

public struct PublicCodesResp: Codable, Equatable, Sendable {
    public var version: Int
    public var etag: String
    public var groups: [PublicCodeGroup]
    public var items: [String: [PublicCodeItem]]

    public init(
        version: Int = 0,
        etag: String = "",
        groups: [PublicCodeGroup] = [],
        items: [String: [PublicCodeItem]] = [:]
    ) {
        self.version = version
        self.etag = etag
        self.groups = groups
        self.items = items
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decodeOrDefault(Int.self, forKey: .version, default: 0)
        etag = try c.decodeOrDefault(String.self, forKey: .etag, default: "")
        groups = try c.decodeOrDefault([PublicCodeGroup].self, forKey: .groups, default: [])
        items = try c.decodeOrDefault([String: [PublicCodeItem]].self, forKey: .items, default: [:])
    }
}

public struct PublicFeaturesResp: Codable, Equatable, Sendable {
    public var features: [String: Bool]
    public var etag: String

    public init(features: [String: Bool] = [:], etag: String = "") {
        self.features = features
        self.etag = etag
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        features = try c.decodeOrDefault([String: Bool].self, forKey: .features, default: [:])
        etag = try c.decodeOrDefault(String.self, forKey: .etag, default: "")
    }
}

// MARK: - Sign in with Apple, TOTP, Password & PDPA Erasure

public struct AppleAuthConfig: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var clientId: String?

    public init(enabled: Bool = false, clientId: String? = nil) {
        self.enabled = enabled
        self.clientId = clientId
    }

    enum CodingKeys: String, CodingKey {
        case enabled
        case clientId = "client_id"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        enabled = try c.decodeOrDefault(Bool.self, forKey: .enabled, default: false)
        clientId = try c.decodeIfPresent(String.self, forKey: .clientId)
    }
}

public struct AppleNativeReq: Codable, Sendable {
    public var idToken: String
    public var name: String?

    public init(idToken: String, name: String? = nil) {
        self.idToken = idToken
        self.name = name
    }

    enum CodingKeys: String, CodingKey {
        case idToken = "id_token"
        case name
    }
}

public struct AppleNativeResp: Codable, Equatable, Sendable {
    public var ok: Bool
    public var requiresTotp: Bool

    public init(ok: Bool = true, requiresTotp: Bool = false) {
        self.ok = ok
        self.requiresTotp = requiresTotp
    }

    enum CodingKeys: String, CodingKey {
        case ok
        case requiresTotp = "requires_totp"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        ok = try c.decodeOrDefault(Bool.self, forKey: .ok, default: true)
        requiresTotp = try c.decodeOrDefault(Bool.self, forKey: .requiresTotp, default: false)
    }
}

public struct TotpSetupResp: Codable, Equatable, Sendable {
    public var secret: String
    public var url: String

    public init(secret: String = "", url: String = "") {
        self.secret = secret
        self.url = url
    }
}

public struct TotpCodeReq: Codable, Sendable {
    public var code: String
    public init(code: String) { self.code = code }
}

public struct TotpEnableResp: Codable, Equatable, Sendable {
    public var ok: Bool
    public var backupCodes: [String]

    enum CodingKeys: String, CodingKey {
        case ok
        case backupCodes = "backup_codes"
    }

    public init(ok: Bool = true, backupCodes: [String] = []) {
        self.ok = ok
        self.backupCodes = backupCodes
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        ok = try c.decodeOrDefault(Bool.self, forKey: .ok, default: true)
        backupCodes = try c.decodeOrDefault([String].self, forKey: .backupCodes, default: [])
    }
}

public struct BackupCodesResp: Codable, Equatable, Sendable {
    public var ok: Bool
    public var backupCodes: [String]

    enum CodingKeys: String, CodingKey {
        case ok
        case backupCodes = "backup_codes"
    }

    public init(ok: Bool = true, backupCodes: [String] = []) {
        self.ok = ok
        self.backupCodes = backupCodes
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        ok = try c.decodeOrDefault(Bool.self, forKey: .ok, default: true)
        backupCodes = try c.decodeOrDefault([String].self, forKey: .backupCodes, default: [])
    }
}

public struct SetPasswordReq: Codable, Sendable {
    public var current: String?
    public var newPassword: String

    public init(current: String? = nil, newPassword: String) {
        self.current = current
        self.newPassword = newPassword
    }

    enum CodingKeys: String, CodingKey {
        case current
        case newPassword = "new_password"
    }
}

public struct ErasureRequestReq: Codable, Sendable {
    public var reason: String?
    public var deactivateNow: Bool?

    public init(reason: String? = nil, deactivateNow: Bool? = nil) {
        self.reason = reason
        self.deactivateNow = deactivateNow
    }

    enum CodingKeys: String, CodingKey {
        case reason
        case deactivateNow = "deactivate_now"
    }
}

public struct ErasureRequestResp: Codable, Equatable, Sendable {
    public var ok: Bool
    public var deactivated: Bool

    public init(ok: Bool = true, deactivated: Bool = false) {
        self.ok = ok
        self.deactivated = deactivated
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        ok = try c.decodeOrDefault(Bool.self, forKey: .ok, default: true)
        deactivated = try c.decodeOrDefault(Bool.self, forKey: .deactivated, default: false)
    }
}

// MARK: - Push Subscriptions List & Test

public struct WebPushSubDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var deviceLabel: String
    public var endpointPreview: String
    public var createdAt: String
    public var lastDeliveredAt: String?

    enum CodingKeys: String, CodingKey {
        case id
        case deviceLabel = "device_label"
        case endpointPreview = "endpoint_preview"
        case createdAt = "created_at"
        case lastDeliveredAt = "last_delivered_at"
    }
}

public struct MobilePushSubDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var platform: String
    public var provider: String
    public var deviceLabel: String
    public var createdAt: String
    public var lastDeliveredAt: String?

    enum CodingKeys: String, CodingKey {
        case id, platform, provider
        case deviceLabel = "device_label"
        case createdAt = "created_at"
        case lastDeliveredAt = "last_delivered_at"
    }
}

public struct PushSubscriptionsResp: Codable, Equatable, Sendable {
    public var web: [WebPushSubDto]
    public var mobile: [MobilePushSubDto]

    public init(web: [WebPushSubDto] = [], mobile: [MobilePushSubDto] = []) {
        self.web = web
        self.mobile = mobile
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        web = try c.decodeOrDefault([WebPushSubDto].self, forKey: .web, default: [])
        mobile = try c.decodeOrDefault([MobilePushSubDto].self, forKey: .mobile, default: [])
    }
}

public struct PushTestResp: Codable, Equatable, Sendable {
    public var ok: Bool
    public var delivered: Int
    public var total: Int

    public init(ok: Bool = true, delivered: Int = 0, total: Int = 0) {
        self.ok = ok
        self.delivered = delivered
        self.total = total
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        ok = try c.decodeOrDefault(Bool.self, forKey: .ok, default: true)
        delivered = try c.decodeOrDefault(Int.self, forKey: .delivered, default: 0)
        total = try c.decodeOrDefault(Int.self, forKey: .total, default: 0)
    }
}

// MARK: - Visitors & Event CRUD

public struct VisitorPassDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var name: String
    public var phone: String
    public var rideId: Int64?
    public var rideStatus: String?
    public var state: String
    public var validFrom: String
    public var validUntil: String

    enum CodingKeys: String, CodingKey {
        case id, name, phone, state
        case rideId = "ride_id"
        case rideStatus = "ride_status"
        case validFrom = "valid_from"
        case validUntil = "valid_until"
    }
}

public struct CreateVisitorPassReq: Codable, Sendable {
    public var name: String
    public var phone: String
    public var pickupAt: String
    public var pickupAreaId: Int64
    public var pickupAddress: String
    public var seats: Int

    public init(
        name: String,
        phone: String = "",
        pickupAt: String,
        pickupAreaId: Int64,
        pickupAddress: String,
        seats: Int = 1
    ) {
        self.name = name
        self.phone = phone
        self.pickupAt = pickupAt
        self.pickupAreaId = pickupAreaId
        self.pickupAddress = pickupAddress
        self.seats = seats
    }

    enum CodingKeys: String, CodingKey {
        case name, phone, seats
        case pickupAt = "pickup_at"
        case pickupAreaId = "pickup_area_id"
        case pickupAddress = "pickup_address"
    }
}

public struct CreateVisitorPassResp: Codable, Equatable, Sendable {
    public var id: Int64
    public var url: String
    public var rideId: Int64
    public var validFrom: String
    public var validUntil: String

    enum CodingKeys: String, CodingKey {
        case id, url
        case rideId = "ride_id"
        case validFrom = "valid_from"
        case validUntil = "valid_until"
    }
}

public struct VisitorUrlResp: Codable, Equatable, Sendable {
    public var url: String
}

public struct EventUpsertReq: Codable, Sendable {
    public var title: String
    public var kind: String
    public var icon: String?
    public var description: String
    public var startsAt: String
    public var location: String
    public var capacity: Int64
    public var costNote: String
    public var signupDeadline: String?
    public var groupIds: [Int64]
    public var asGroupIds: [Int64]
    public var attendanceEnabled: Bool
    public var mileageClaimable: Bool
    public var areaId: Int64?
    public var status: String?

    public init(
        title: String,
        kind: String,
        icon: String? = nil,
        description: String = "",
        startsAt: String,
        location: String,
        capacity: Int64 = 0,
        costNote: String = "",
        signupDeadline: String? = nil,
        groupIds: [Int64],
        asGroupIds: [Int64] = [],
        attendanceEnabled: Bool = true,
        mileageClaimable: Bool = false,
        areaId: Int64? = nil,
        status: String? = nil
    ) {
        self.title = title
        self.kind = kind
        self.icon = icon
        self.description = description
        self.startsAt = startsAt
        self.location = location
        self.capacity = capacity
        self.costNote = costNote
        self.signupDeadline = signupDeadline
        self.groupIds = groupIds
        self.asGroupIds = asGroupIds
        self.attendanceEnabled = attendanceEnabled
        self.mileageClaimable = mileageClaimable
        self.areaId = areaId
        self.status = status
    }

    enum CodingKeys: String, CodingKey {
        case title, kind, icon, description, location, capacity, status
        case startsAt = "starts_at"
        case costNote = "cost_note"
        case signupDeadline = "signup_deadline"
        case groupIds = "group_ids"
        case asGroupIds = "as_group_ids"
        case attendanceEnabled = "attendance_enabled"
        case mileageClaimable = "mileage_claimable"
        case areaId = "area_id"
    }
}

public struct EventCreateResp: Codable, Equatable, Sendable {
    public var id: Int64
    public var status: String

    public init(id: Int64, status: String = "published") {
        self.id = id
        self.status = status
    }
}

public struct EventDuplicateReq: Codable, Sendable {
    public var startsAt: String
    public var title: String?
    public var status: String?

    public init(startsAt: String, title: String? = nil, status: String? = nil) {
        self.startsAt = startsAt
        self.title = title
        self.status = status
    }

    enum CodingKeys: String, CodingKey {
        case startsAt = "starts_at"
        case title, status
    }
}

// MARK: - Staff Dashboard, Rides, Live & Event Transport Plans

public struct Unmatched24hGroupDto: Codable, Equatable, Sendable {
    public var groupId: Int64?
    public var groupName: String
    public var count: Int64
    public var earliestPickupAt: String?

    enum CodingKeys: String, CodingKey {
        case groupId = "group_id"
        case groupName = "group_name"
        case count
        case earliestPickupAt = "earliest_pickup_at"
    }
}

public struct Unmatched24hDto: Codable, Equatable, Sendable {
    public var total: Int64
    public var byGroup: [Unmatched24hGroupDto]

    public init(total: Int64 = 0, byGroup: [Unmatched24hGroupDto] = []) {
        self.total = total
        self.byGroup = byGroup
    }

    enum CodingKeys: String, CodingKey {
        case total
        case byGroup = "by_group"
    }
}

public struct AdminDashboardSummary: Codable, Equatable, Sendable {
    public var todayTotal: Int64
    public var todayConfirmed: Int64
    public var pendingApproval: Int64
    public var noDriver: Int64
    public var needsAttention: Int64
    public var liveDrivers: Int64
    public var unmatched24hTotal: Int64

    public init(
        todayTotal: Int64 = 0,
        todayConfirmed: Int64 = 0,
        pendingApproval: Int64 = 0,
        noDriver: Int64 = 0,
        needsAttention: Int64 = 0,
        liveDrivers: Int64 = 0,
        unmatched24hTotal: Int64 = 0
    ) {
        self.todayTotal = todayTotal
        self.todayConfirmed = todayConfirmed
        self.pendingApproval = pendingApproval
        self.noDriver = noDriver
        self.needsAttention = needsAttention
        self.liveDrivers = liveDrivers
        self.unmatched24hTotal = unmatched24hTotal
    }

    enum CodingKeys: String, CodingKey {
        case todayTotal = "today_total"
        case todayConfirmed = "today_confirmed"
        case pendingApproval = "pending_approval"
        case noDriver = "no_driver"
        case needsAttention = "needs_attention"
        case liveDrivers = "live_drivers"
        case unmatched24hTotal = "unmatched_24h_total"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        todayTotal = try c.decodeOrDefault(Int64.self, forKey: .todayTotal, default: 0)
        todayConfirmed = try c.decodeOrDefault(Int64.self, forKey: .todayConfirmed, default: 0)
        pendingApproval = try c.decodeOrDefault(Int64.self, forKey: .pendingApproval, default: 0)
        noDriver = try c.decodeOrDefault(Int64.self, forKey: .noDriver, default: 0)
        needsAttention = try c.decodeOrDefault(Int64.self, forKey: .needsAttention, default: 0)
        liveDrivers = try c.decodeOrDefault(Int64.self, forKey: .liveDrivers, default: 0)
        unmatched24hTotal = try c.decodeOrDefault(Int64.self, forKey: .unmatched24hTotal, default: 0)
    }
}

public struct AdminRidesPageDto: Codable, Equatable, Sendable {
    public var items: [Ride]
    public var total: Int64
    public var page: Int
    public var pageSize: Int

    public init(items: [Ride] = [], total: Int64 = 0, page: Int = 1, pageSize: Int = 50) {
        self.items = items
        self.total = total
        self.page = page
        self.pageSize = pageSize
    }

    enum CodingKeys: String, CodingKey {
        case items, total, page
        case pageSize = "page_size"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        items = try c.decodeOrDefault([Ride].self, forKey: .items, default: [])
        total = try c.decodeOrDefault(Int64.self, forKey: .total, default: 0)
        page = try c.decodeOrDefault(Int.self, forKey: .page, default: 1)
        pageSize = try c.decodeOrDefault(Int.self, forKey: .pageSize, default: 50)
    }
}

public struct AdminLiveDriverDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64 { driverId }
    public var driverId: Int64
    public var name: String
    public var lat: Double?
    public var lng: Double?
    public var updatedAt: String?

    enum CodingKeys: String, CodingKey {
        case driverId = "driver_id"
        case name, lat, lng
        case updatedAt = "updated_at"
    }
}

public struct AdminLiveDriversDto: Codable, Equatable, Sendable {
    public var max: Int64
    public var drivers: [AdminLiveDriverDto]

    public init(max: Int64 = 0, drivers: [AdminLiveDriverDto] = []) {
        self.max = max
        self.drivers = drivers
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        max = try c.decodeOrDefault(Int64.self, forKey: .max, default: 0)
        drivers = try c.decodeOrDefault([AdminLiveDriverDto].self, forKey: .drivers, default: [])
    }
}

public struct AdminDriverDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var name: String
    public var carpoolEnabled: Bool
    public var spareSeats: Int64

    enum CodingKeys: String, CodingKey {
        case id, name
        case carpoolEnabled = "carpool_enabled"
        case spareSeats = "spare_seats"
    }
}

public struct StaffReassignReq: Codable, Sendable {
    public var driverId: Int64
    public var reason: String?

    public init(driverId: Int64, reason: String? = nil) {
        self.driverId = driverId
        self.reason = reason
    }

    enum CodingKeys: String, CodingKey {
        case driverId = "driver_id"
        case reason
    }
}

public struct TrafficEventPlanItemDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var title: String
    public var startsAt: String
    public var location: String
    public var status: String
    public var rideCount: Int64
    public var unassignedCount: Int64
    public var visitorCount: Int64

    enum CodingKeys: String, CodingKey {
        case id, title, location, status
        case startsAt = "starts_at"
        case rideCount = "ride_count"
        case unassignedCount = "unassigned_count"
        case visitorCount = "visitor_count"
    }
}

public struct PlanEventDto: Codable, Equatable, Sendable {
    public var id: Int64
    public var title: String
    public var startsAt: String
    public var location: String
    public var status: String

    enum CodingKeys: String, CodingKey {
        case id, title, location, status
        case startsAt = "starts_at"
    }
}

public struct PlanRideDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var passenger: UserRefDto
    public var seats: Int64
    public var area: RideArea
    public var pickupAt: String
    public var status: String
    public var driverId: Int64?
    public var leg: String

    enum CodingKeys: String, CodingKey {
        case id, passenger, seats, area, status, leg
        case pickupAt = "pickup_at"
        case driverId = "driver_id"
    }
}

public struct PlanDriverDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var name: String
    public var cap: Int64

    public init(id: Int64, name: String, cap: Int64 = 4) {
        self.id = id
        self.name = name
        self.cap = cap
    }
}

public struct PlanVisitorDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var name: String
    public var area: RideArea?
    public var seats: Int64
    public var leg: String
    public var driverId: Int64?

    enum CodingKeys: String, CodingKey {
        case id, name, area, seats, leg
        case driverId = "driver_id"
    }
}

public struct AdminPlanData: Codable, Equatable, Sendable {
    public var event: PlanEventDto
    public var canApprove: Bool
    public var visitors: [PlanVisitorDto]
    public var rides: [PlanRideDto]
    public var drivers: [PlanDriverDto]

    enum CodingKeys: String, CodingKey {
        case event, visitors, rides, drivers
        case canApprove = "can_approve"
    }
}

public struct PlanChangeDto: Codable, Equatable, Sendable {
    public var rideId: Int64
    public var fromDriverId: Int64?
    public var driverId: Int64?

    public init(rideId: Int64, fromDriverId: Int64? = nil, driverId: Int64? = nil) {
        self.rideId = rideId
        self.fromDriverId = fromDriverId
        self.driverId = driverId
    }

    enum CodingKeys: String, CodingKey {
        case rideId = "ride_id"
        case fromDriverId = "from_driver_id"
        case driverId = "driver_id"
    }
}

public struct AdminPlanApplyReq: Codable, Sendable {
    public var changes: [PlanChangeDto]
    public var draftId: Int64?

    public init(changes: [PlanChangeDto], draftId: Int64? = nil) {
        self.changes = changes
        self.draftId = draftId
    }

    enum CodingKeys: String, CodingKey {
        case changes
        case draftId = "draft_id"
    }
}

public struct ArrangePlanReq: Codable, Sendable {
    public var assignments: [String: Int64?]

    public init(assignments: [String: Int64?] = [:]) {
        self.assignments = assignments
    }
}

public struct ArrangePlacedDto: Codable, Equatable, Sendable {
    public var rideId: Int64
    public var driverId: Int64

    enum CodingKeys: String, CodingKey {
        case rideId = "ride_id"
        case driverId = "driver_id"
    }
}

public struct AdminPlanArrangeResp: Codable, Equatable, Sendable {
    public var placed: [ArrangePlacedDto]
    public var unplaced: [Int64]

    public init(placed: [ArrangePlacedDto] = [], unplaced: [Int64] = []) {
        self.placed = placed
        self.unplaced = unplaced
    }
}

// MARK: - Open-Source Licenses

public struct LicensePackageDto: Codable, Equatable, Identifiable, Sendable {
    public var id: String { "\(name)-\(version)" }
    public var name: String
    public var version: String
    public var license: String
    public var url: String?

    public init(name: String, version: String = "", license: String = "", url: String? = nil) {
        self.name = name
        self.version = version
        self.license = license
        self.url = url
    }
}

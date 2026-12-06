import Foundation

// MARK: - Public Visit & CarePass Flows

public struct PublicEventBriefDto: Codable, Equatable, Sendable {
    public var title: String
    public var startsAt: String
    public var location: String

    public init(title: String = "", startsAt: String = "", location: String = "") {
        self.title = title
        self.startsAt = startsAt
        self.location = location
    }

    enum CodingKeys: String, CodingKey {
        case title
        case startsAt = "starts_at"
        case location
    }
}

public struct VisitPreviewDto: Codable, Equatable, Sendable {
    public var state: String
    public var closedReason: String?
    public var opensAt: String
    public var name: String
    public var host: String
    public var event: PublicEventBriefDto

    public init(
        state: String = "closed",
        closedReason: String? = nil,
        opensAt: String = "",
        name: String = "",
        host: String = "",
        event: PublicEventBriefDto = PublicEventBriefDto()
    ) {
        self.state = state
        self.closedReason = closedReason
        self.opensAt = opensAt
        self.name = name
        self.host = host
        self.event = event
    }

    enum CodingKeys: String, CodingKey {
        case state
        case closedReason = "closed_reason"
        case opensAt = "opens_at"
        case name, host, event
    }
}

public struct VisitClaimReq: Codable, Sendable {
    public var turnstileToken: String?

    public init(turnstileToken: String? = nil) {
        self.turnstileToken = turnstileToken
    }

    enum CodingKeys: String, CodingKey {
        case turnstileToken = "turnstile_token"
    }
}

public struct VisitHostDto: Codable, Equatable, Sendable {
    public var name: String
    public var phone: String

    public init(name: String = "", phone: String = "") {
        self.name = name
        self.phone = phone
    }
}

public struct VisitDriverVehicleDto: Codable, Equatable, Sendable {
    public var model: String?
    public var color: String?
    public var plate: String?

    public init(model: String? = nil, color: String? = nil, plate: String? = nil) {
        self.model = model
        self.color = color
        self.plate = plate
    }
}

public struct VisitDriverDto: Codable, Equatable, Sendable {
    public var name: String
    public var phone: String?
    public var vehicle: VisitDriverVehicleDto?

    public init(name: String = "", phone: String? = nil, vehicle: VisitDriverVehicleDto? = nil) {
        self.name = name
        self.phone = phone
        self.vehicle = vehicle
    }
}

public struct VisitRideDetailDto: Codable, Equatable, Sendable {
    public var status: String
    public var pickupAt: String
    public var pickupAddress: String
    public var area: String
    public var destination: String
    public var seats: Int
    public var readinessStatus: String
    public var delayMinutes: Int?
    public var arrivedAtGateAt: String?
    public var pickedUpAt: String?
    public var driver: VisitDriverDto?

    public init(
        status: String = "",
        pickupAt: String = "",
        pickupAddress: String = "",
        area: String = "",
        destination: String = "",
        seats: Int = 1,
        readinessStatus: String = "unconfirmed",
        delayMinutes: Int? = nil,
        arrivedAtGateAt: String? = nil,
        pickedUpAt: String? = nil,
        driver: VisitDriverDto? = nil
    ) {
        self.status = status
        self.pickupAt = pickupAt
        self.pickupAddress = pickupAddress
        self.area = area
        self.destination = destination
        self.seats = seats
        self.readinessStatus = readinessStatus
        self.delayMinutes = delayMinutes
        self.arrivedAtGateAt = arrivedAtGateAt
        self.pickedUpAt = pickedUpAt
        self.driver = driver
    }

    enum CodingKeys: String, CodingKey {
        case status
        case pickupAt = "pickup_at"
        case pickupAddress = "pickup_address"
        case area, destination, seats
        case readinessStatus = "readiness_status"
        case delayMinutes = "delay_minutes"
        case arrivedAtGateAt = "arrived_at_gate_at"
        case pickedUpAt = "picked_up_at"
        case driver
    }
}

public struct VisitRideDto: Codable, Equatable, Sendable {
    public var name: String
    public var host: VisitHostDto
    public var event: PublicEventBriefDto
    public var ride: VisitRideDetailDto

    public init(
        name: String = "",
        host: VisitHostDto = VisitHostDto(),
        event: PublicEventBriefDto = PublicEventBriefDto(),
        ride: VisitRideDetailDto = VisitRideDetailDto()
    ) {
        self.name = name
        self.host = host
        self.event = event
        self.ride = ride
    }
}

public struct CareLocationEtaDto: Codable, Equatable, Sendable {
    public var durationS: Double?
    public var distanceM: Double?
    public var eta: String?
    public var path: [[Double]]?

    enum CodingKeys: String, CodingKey {
        case durationS = "duration_s"
        case distanceM = "distance_m"
        case eta, path
    }
}

public struct CareLocationDto: Codable, Equatable, Sendable {
    public var sharing: Bool
    public var lat: Double?
    public var lng: Double?
    public var updatedAt: String?
    public var eta: CareLocationEtaDto?

    public init(sharing: Bool = false, lat: Double? = nil, lng: Double? = nil, updatedAt: String? = nil, eta: CareLocationEtaDto? = nil) {
        self.sharing = sharing
        self.lat = lat
        self.lng = lng
        self.updatedAt = updatedAt
        self.eta = eta
    }

    enum CodingKeys: String, CodingKey {
        case sharing, lat, lng, eta
        case updatedAt = "updated_at"
    }
}

public struct CareStatusDto: Codable, Equatable, Sendable {
    public var rideId: Int64
    public var label: String
    public var riderName: String
    public var bookerName: String
    public var status: String
    public var leg: String?
    public var pickupAt: String
    public var opensAt: String?
    public var area: Area
    public var destination: String
    public var readinessStatus: String
    public var delayMinutes: Int
    public var arrivedAtGateAt: String?
    public var startedAt: String?
    public var pickedUpAt: String?
    public var completedAt: String?
    public var driver: VisitDriverDto?
    public var location: CareLocationDto

    public init(
        rideId: Int64 = 0,
        label: String = "",
        riderName: String = "",
        bookerName: String = "",
        status: String = "",
        leg: String? = nil,
        pickupAt: String = "",
        opensAt: String? = nil,
        area: Area = Area(id: 0, name: ""),
        destination: String = "",
        readinessStatus: String = "unconfirmed",
        delayMinutes: Int = 0,
        arrivedAtGateAt: String? = nil,
        startedAt: String? = nil,
        pickedUpAt: String? = nil,
        completedAt: String? = nil,
        driver: VisitDriverDto? = nil,
        location: CareLocationDto = CareLocationDto()
    ) {
        self.rideId = rideId
        self.label = label
        self.riderName = riderName
        self.bookerName = bookerName
        self.status = status
        self.leg = leg
        self.pickupAt = pickupAt
        self.opensAt = opensAt
        self.area = area
        self.destination = destination
        self.readinessStatus = readinessStatus
        self.delayMinutes = delayMinutes
        self.arrivedAtGateAt = arrivedAtGateAt
        self.startedAt = startedAt
        self.pickedUpAt = pickedUpAt
        self.completedAt = completedAt
        self.driver = driver
        self.location = location
    }

    enum CodingKeys: String, CodingKey {
        case rideId = "ride_id"
        case label
        case riderName = "rider_name"
        case bookerName = "booker_name"
        case status, leg
        case pickupAt = "pickup_at"
        case opensAt = "opens_at"
        case area, destination
        case readinessStatus = "readiness_status"
        case delayMinutes = "delay_minutes"
        case arrivedAtGateAt = "arrived_at_gate_at"
        case startedAt = "started_at"
        case pickedUpAt = "picked_up_at"
        case completedAt = "completed_at"
        case driver, location
    }
}

// MARK: - Family Circle

public struct FamilyInfoDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var name: String
    public var ownerId: Int64

    enum CodingKeys: String, CodingKey {
        case id, name
        case ownerId = "owner_id"
    }
}

public struct FamilyMemberDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64 { userId }
    public var userId: Int64
    public var name: String
    public var status: String

    enum CodingKeys: String, CodingKey {
        case userId = "user_id"
        case name, status
    }
}

public struct FamilyRequestDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var userId: Int64
    public var name: String

    enum CodingKeys: String, CodingKey {
        case id, name
        case userId = "user_id"
    }
}

public struct FamilyInviteDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var phone: String
    public var expiresAt: String
    public var url: String

    enum CodingKeys: String, CodingKey {
        case id, phone, url
        case expiresAt = "expires_at"
    }
}

public struct FamilyIncomingDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var familyName: String
    public var ownerName: String

    enum CodingKeys: String, CodingKey {
        case id
        case familyName = "family_name"
        case ownerName = "owner_name"
    }
}

public struct FamilyStateDto: Codable, Equatable, Sendable {
    public var family: FamilyInfoDto?
    public var members: [FamilyMemberDto]
    public var requests: [FamilyRequestDto]
    public var invites: [FamilyInviteDto]
    public var incoming: FamilyIncomingDto?

    public init(
        family: FamilyInfoDto? = nil,
        members: [FamilyMemberDto] = [],
        requests: [FamilyRequestDto] = [],
        invites: [FamilyInviteDto] = [],
        incoming: FamilyIncomingDto? = nil
    ) {
        self.family = family
        self.members = members
        self.requests = requests
        self.invites = invites
        self.incoming = incoming
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        family = try c.decodeIfPresent(FamilyInfoDto.self, forKey: .family)
        members = try c.decodeOrDefault([FamilyMemberDto].self, forKey: .members, default: [])
        requests = try c.decodeOrDefault([FamilyRequestDto].self, forKey: .requests, default: [])
        invites = try c.decodeOrDefault([FamilyInviteDto].self, forKey: .invites, default: [])
        incoming = try c.decodeIfPresent(FamilyIncomingDto.self, forKey: .incoming)
    }

    enum CodingKeys: String, CodingKey {
        case family, members, requests, invites, incoming
    }
}

public struct FamilyNameReq: Codable, Sendable {
    public var name: String
    public init(name: String) { self.name = name }
}

public struct FamilyPhoneReq: Codable, Sendable {
    public var phone: String
    public init(phone: String) { self.phone = phone }
}

public struct FamilyCreateRespDto: Codable, Equatable, Sendable {
    public var id: Int64
    public var name: String
}

public struct FamilyAddPersonRespDto: Codable, Equatable, Sendable {
    public var kind: String
    public var id: Int64
    public var name: String?
    public var phone: String?
    public var expiresAt: String?
    public var url: String?

    enum CodingKeys: String, CodingKey {
        case kind, id, name, phone, url
        case expiresAt = "expires_at"
    }
}

// MARK: - Reimbursements & Settlements

public struct UserRefDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var name: String

    public init(id: Int64 = 0, name: String = "") {
        self.id = id
        self.name = name
    }
}

public struct IdRespDto: Codable, Equatable, Sendable {
    public var id: Int64
    public init(id: Int64 = 0) { self.id = id }
}

public struct ReimbursementDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var user: UserRefDto
    public var rideId: Int64?
    public var rideAt: String?
    public var kind: String
    public var rideRoute: String?
    public var eventId: Int64?
    public var eventTitle: String?
    public var eventStartsAt: String?
    public var amountCents: Int64
    public var description: String
    public var receiptFileId: Int64?
    public var payeeName: String?
    public var payeePhone: String?
    public var status: String
    public var reviewNote: String
    public var reviewer: String?
    public var payeeVerified: Bool
    public var paidRef: String?
    public var paidAt: String?
    public var createdAt: String
    public var visitor: UserRefDto?
    public var specialReason: String?
    public var highAmount: Bool
    public var requestedBy: UserRefDto?
    public var reviewerId: Int64?
    public var batchId: Int64?

    public func needsMakerCheckerBlock(me: Me?) -> Bool {
        guard let me else { return true }
        return user.id == me.id || requestedBy?.id == me.id || reviewerId == me.id
    }

    enum CodingKeys: String, CodingKey {
        case id, user, kind, description, status, reviewer, visitor
        case rideId = "ride_id"
        case rideAt = "ride_at"
        case rideRoute = "ride_route"
        case eventId = "event_id"
        case eventTitle = "event_title"
        case eventStartsAt = "event_starts_at"
        case amountCents = "amount_cents"
        case receiptFileId = "receipt_file_id"
        case payeeName = "payee_name"
        case payeePhone = "payee_phone"
        case reviewNote = "review_note"
        case payeeVerified = "payee_verified"
        case paidRef = "paid_ref"
        case paidAt = "paid_at"
        case createdAt = "created_at"
        case specialReason = "special_reason"
        case highAmount = "high_amount"
        case requestedBy = "requested_by"
        case reviewerId = "reviewer_id"
        case batchId = "batch_id"
    }
}

public struct ReimbursementsPageDto: Codable, Equatable, Sendable {
    public var items: [ReimbursementDto]
    public var total: Int64
    public var page: Int
    public var pageSize: Int
    public var totalPages: Int

    public init(items: [ReimbursementDto] = [], total: Int64 = 0, page: Int = 1, pageSize: Int = 25, totalPages: Int = 1) {
        self.items = items
        self.total = total
        self.page = page
        self.pageSize = pageSize
        self.totalPages = totalPages
    }

    enum CodingKeys: String, CodingKey {
        case items, total, page
        case pageSize = "page_size"
        case totalPages = "total_pages"
    }
}

public struct CreateReimbursementReq: Codable, Sendable {
    public var rideId: Int64?
    public var eventId: Int64?
    public var amountCents: Int64
    public var description: String
    public var receiptFileId: Int64?
    public var payeeName: String
    public var payeePhone: String
    public var kind: String?

    public init(
        rideId: Int64? = nil,
        eventId: Int64? = nil,
        amountCents: Int64,
        description: String,
        receiptFileId: Int64? = nil,
        payeeName: String,
        payeePhone: String,
        kind: String? = "grab"
    ) {
        self.rideId = rideId
        self.eventId = eventId
        self.amountCents = amountCents
        self.description = description
        self.receiptFileId = receiptFileId
        self.payeeName = payeeName
        self.payeePhone = payeePhone
        self.kind = kind
    }

    enum CodingKeys: String, CodingKey {
        case rideId = "ride_id"
        case eventId = "event_id"
        case amountCents = "amount_cents"
        case description
        case receiptFileId = "receipt_file_id"
        case payeeName = "payee_name"
        case payeePhone = "payee_phone"
        case kind
    }
}

public struct ReviewReimbursementReq: Codable, Sendable {
    public var action: String
    public var note: String?
    public init(action: String, note: String? = nil) { self.action = action; self.note = note }
}

public struct PayReimbursementReq: Codable, Sendable {
    public var payeeVerified: Bool
    public var paidRef: String
    public init(payeeVerified: Bool, paidRef: String) {
        self.payeeVerified = payeeVerified
        self.paidRef = paidRef
    }
    enum CodingKeys: String, CodingKey {
        case payeeVerified = "payee_verified"
        case paidRef = "paid_ref"
    }
}

public struct SettlementEventRefDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var title: String
    public var startsAt: String
    enum CodingKeys: String, CodingKey {
        case id, title
        case startsAt = "starts_at"
    }
}

public struct SettlementItemDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var label: String
    public var amountCents: Int64
    public var receiptFileId: Int64?
    enum CodingKeys: String, CodingKey {
        case id, label
        case amountCents = "amount_cents"
        case receiptFileId = "receipt_file_id"
    }
}

public struct SettlementShareDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var userId: Int64
    public var name: String
    public var amountCents: Int64
    public var status: String
    public var proofFileId: Int64?
    public var txnRef: String
    public var paidDate: String?
    public var note: String
    public var updatedAt: String
    enum CodingKeys: String, CodingKey {
        case id, name, status, note
        case userId = "user_id"
        case amountCents = "amount_cents"
        case proofFileId = "proof_file_id"
        case txnRef = "txn_ref"
        case paidDate = "paid_date"
        case updatedAt = "updated_at"
    }
}

public struct SettlementSummaryDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var title: String
    public var eventTitle: String
    public var status: String
    public var totalCents: Int64
    public var confirmed: Int64
    public var count: Int64
    enum CodingKeys: String, CodingKey {
        case id, title, status, confirmed, count
        case eventTitle = "event_title"
        case totalCents = "total_cents"
    }
}

public struct SettlementsPageDto: Codable, Equatable, Sendable {
    public var items: [SettlementSummaryDto]
    public var total: Int64
    public var page: Int
    public var pageSize: Int
    public var totalPages: Int
    enum CodingKeys: String, CodingKey {
        case items, total, page
        case pageSize = "page_size"
        case totalPages = "total_pages"
    }
}

public struct SettlementDetailDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var event: SettlementEventRefDto
    public var createdBy: UserRefDto
    public var title: String
    public var splitMode: String
    public var subsidyCents: Int64
    public var payeeName: String
    public var payeeAccount: String
    public var payeeQrFileId: Int64?
    public var dueDate: String?
    public var status: String
    public var version: Int
    public var createdAt: String
    public var grossCents: Int64
    public var totalCents: Int64
    public var items: [SettlementItemDto]
    public var shares: [SettlementShareDto]
    public var canManage: Bool
    public var canDelete: Bool

    enum CodingKeys: String, CodingKey {
        case id, event, title, status, version, items, shares
        case createdBy = "created_by"
        case splitMode = "split_mode"
        case subsidyCents = "subsidy_cents"
        case payeeName = "payee_name"
        case payeeAccount = "payee_account"
        case payeeQrFileId = "payee_qr_file_id"
        case dueDate = "due_date"
        case createdAt = "created_at"
        case grossCents = "gross_cents"
        case totalCents = "total_cents"
        case canManage = "can_manage"
        case canDelete = "can_delete"
    }
}

public struct SettlementItemInReq: Codable, Sendable {
    public var label: String
    public var amountCents: Int64
    public var receiptFileId: Int64?
    public init(label: String, amountCents: Int64, receiptFileId: Int64? = nil) {
        self.label = label; self.amountCents = amountCents; self.receiptFileId = receiptFileId
    }
    enum CodingKeys: String, CodingKey {
        case label
        case amountCents = "amount_cents"
        case receiptFileId = "receipt_file_id"
    }
}

public struct SettlementParticipantInReq: Codable, Sendable {
    public var userId: Int64
    public var amountCents: Int64?
    public init(userId: Int64, amountCents: Int64? = nil) {
        self.userId = userId; self.amountCents = amountCents
    }
    enum CodingKeys: String, CodingKey {
        case userId = "user_id"
        case amountCents = "amount_cents"
    }
}

public struct SettlementInReq: Codable, Sendable {
    public var title: String
    public var items: [SettlementItemInReq]
    public var subsidyCents: Int64?
    public var splitMode: String
    public var participants: [SettlementParticipantInReq]
    public var payeeName: String
    public var payeeAccount: String
    public var payeeQrFileId: Int64?
    public var dueDate: String?
    public var reason: String?

    public init(
        title: String,
        items: [SettlementItemInReq],
        subsidyCents: Int64? = nil,
        splitMode: String = "equal",
        participants: [SettlementParticipantInReq],
        payeeName: String,
        payeeAccount: String,
        payeeQrFileId: Int64? = nil,
        dueDate: String? = nil,
        reason: String? = nil
    ) {
        self.title = title; self.items = items; self.subsidyCents = subsidyCents
        self.splitMode = splitMode; self.participants = participants; self.payeeName = payeeName
        self.payeeAccount = payeeAccount; self.payeeQrFileId = payeeQrFileId
        self.dueDate = dueDate; self.reason = reason
    }

    enum CodingKeys: String, CodingKey {
        case title, items, participants, reason
        case subsidyCents = "subsidy_cents"
        case splitMode = "split_mode"
        case payeeName = "payee_name"
        case payeeAccount = "payee_account"
        case payeeQrFileId = "payee_qr_file_id"
        case dueDate = "due_date"
    }
}

public struct VerifyShareReq: Codable, Sendable {
    public var action: String
    public var note: String?
    public init(action: String, note: String? = nil) { self.action = action; self.note = note }
}

// MARK: - Help, Guides, Reports & Passkey Recovery

public struct GuideStepDto: Codable, Equatable, Sendable {
    public var id: String?
    public var titleEn: String
    public var titleZh: String
    public var bodyEn: String
    public var bodyZh: String
    public var link: String
    public var imageFileId: Int64?
    public var noteKind: String?
    public var noteEn: String?
    public var noteZh: String?

    enum CodingKeys: String, CodingKey {
        case id, link
        case titleEn = "title_en"
        case titleZh = "title_zh"
        case bodyEn = "body_en"
        case bodyZh = "body_zh"
        case imageFileId = "image_file_id"
        case noteKind = "note_kind"
        case noteEn = "note_en"
        case noteZh = "note_zh"
    }
}

public struct GuideSummaryDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var slug: String
    public var titleEn: String
    public var titleZh: String
    public var summaryEn: String
    public var summaryZh: String
    public var published: Bool
    public var audience: String
    public var stepCount: Int

    enum CodingKeys: String, CodingKey {
        case id, slug, published, audience
        case titleEn = "title_en"
        case titleZh = "title_zh"
        case summaryEn = "summary_en"
        case summaryZh = "summary_zh"
        case stepCount = "step_count"
    }
}

public struct GuideDetailDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var slug: String
    public var titleEn: String
    public var titleZh: String
    public var summaryEn: String
    public var summaryZh: String
    public var published: Bool
    public var audience: String
    public var steps: [GuideStepDto]
    public var helpfulCount: Int64?
    public var notHelpfulCount: Int64?
    public var myFeedback: Bool?

    enum CodingKeys: String, CodingKey {
        case id, slug, published, audience, steps
        case titleEn = "title_en"
        case titleZh = "title_zh"
        case summaryEn = "summary_en"
        case summaryZh = "summary_zh"
        case helpfulCount = "helpful_count"
        case notHelpfulCount = "not_helpful_count"
        case myFeedback = "my_feedback"
    }
}

public struct GuideFeedbackReq: Codable, Sendable {
    public var helpful: Bool
    public init(helpful: Bool) { self.helpful = helpful }
}

public struct GuideFeedbackResp: Codable, Equatable, Sendable {
    public var ok: Bool
    public var helpful: Bool?
}

public struct TicketSummaryDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var subject: String
    public var userId: Int64
    public var userName: String
    public var status: String
    public var rideId: Int64?
    public var createdAt: String
    public var updatedAt: String
    public var lastBody: String?
    public var lastStaff: Bool?
    public var lastAt: String?

    enum CodingKeys: String, CodingKey {
        case id, subject, status
        case userId = "user_id"
        case userName = "user_name"
        case rideId = "ride_id"
        case createdAt = "created_at"
        case updatedAt = "updated_at"
        case lastBody = "last_body"
        case lastStaff = "last_staff"
        case lastAt = "last_at"
    }
}

public struct TicketReplyDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var userId: Int64
    public var name: String
    public var body: String
    public var createdAt: String
    public var staff: Bool
    public var fileId: Int64?

    enum CodingKeys: String, CodingKey {
        case id, name, body, staff
        case userId = "user_id"
        case createdAt = "created_at"
        case fileId = "file_id"
    }
}

public struct TicketDetailDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var subject: String
    public var status: String
    public var rideId: Int64?
    public var userId: Int64
    public var replies: [TicketReplyDto]

    enum CodingKeys: String, CodingKey {
        case id, subject, status, replies
        case rideId = "ride_id"
        case userId = "user_id"
    }
}

public struct CreateTicketReq: Codable, Sendable {
    public var subject: String
    public var body: String
    public var rideId: Int64?
    public var fileId: Int64?

    public init(subject: String, body: String, rideId: Int64? = nil, fileId: Int64? = nil) {
        self.subject = subject; self.body = body; self.rideId = rideId; self.fileId = fileId
    }

    enum CodingKeys: String, CodingKey {
        case subject, body
        case rideId = "ride_id"
        case fileId = "file_id"
    }
}

public struct TicketReplyReq: Codable, Sendable {
    public var body: String
    public var fileId: Int64?
    public init(body: String, fileId: Int64? = nil) { self.body = body; self.fileId = fileId }
    enum CodingKeys: String, CodingKey { case body; case fileId = "file_id" }
}

public struct MonthReportVisibleSectionsDto: Codable, Equatable, Sendable {
    public var events: Bool
    public var driving: Bool
    public var passengerRides: Bool
    public var costsPaid: Bool
    public var reimbursements: Bool
    public var organised: Bool
    public var badges: Bool

    enum CodingKeys: String, CodingKey {
        case events, driving, reimbursements, organised, badges
        case passengerRides = "passenger_rides"
        case costsPaid = "costs_paid"
    }
}

public struct MonthReportReimbSummaryDto: Codable, Equatable, Sendable {
    public var claimCount: Int64
    public var pendingCount: Int64?
    public var pendingCents: Int64?
    public var approvedCount: Int64
    public var approvedCents: Int64
    public var paidCount: Int64
    public var paidCents: Int64

    enum CodingKeys: String, CodingKey {
        case claimCount = "claim_count"
        case pendingCount = "pending_count"
        case pendingCents = "pending_cents"
        case approvedCount = "approved_count"
        case approvedCents = "approved_cents"
        case paidCount = "paid_count"
        case paidCents = "paid_cents"
    }
}

public struct MonthReportEventRowDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var title: String
    public var kind: String
    public var startsAt: String

    enum CodingKeys: String, CodingKey {
        case id, title, kind
        case startsAt = "starts_at"
    }
}

public struct MonthReportDto: Codable, Equatable, Sendable {
    public var user: UserRefDto
    public var month: String
    public var range: String
    public var periodStart: String
    public var periodEnd: String
    public var periodEndInclusive: String?
    public var ridesDriven: Int64?
    public var ridesReceived: Int64?
    public var distanceKm: Int64?
    public var reimbursementCents: Int64?
    public var eventsAttended: Int64?
    public var events: [MonthReportEventRowDto]
    public var costsPaidCents: Int64?
    public var visibleSections: MonthReportVisibleSectionsDto?
    public var reimbursementsSummary: MonthReportReimbSummaryDto?
    public var badges: [Badge]

    enum CodingKeys: String, CodingKey {
        case user, month, range, events, badges
        case periodStart = "period_start"
        case periodEnd = "period_end"
        case periodEndInclusive = "period_end_inclusive"
        case ridesDriven = "rides_driven"
        case ridesReceived = "rides_received"
        case distanceKm = "distance_km"
        case reimbursementCents = "reimbursement_cents"
        case eventsAttended = "events_attended"
        case costsPaidCents = "costs_paid_cents"
        case visibleSections = "visible_sections"
        case reimbursementsSummary = "reimbursements_summary"
    }
}

public struct RecoveryRequestDto: Codable, Equatable, Identifiable, Sendable {
    public var id: Int64
    public var email: String
    public var reason: String
    public var status: String
    public var createdAt: String
    public var name: String?

    enum CodingKeys: String, CodingKey {
        case id, email, reason, status, name
        case createdAt = "created_at"
    }
}

public struct ApproveRecoveryResDto: Codable, Equatable, Sendable {
    public var url: String?
    public var awaitingSecond: Bool

    enum CodingKeys: String, CodingKey {
        case url
        case awaitingSecond = "awaiting_second"
    }
}

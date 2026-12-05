import Foundation

public final class PublicFlowsRepository: @unchecked Sendable {
    private let apiProvider: ApiProvider
    private var api: any GraceRideAPIProtocol { apiProvider.get() }

    public init(apiProvider: ApiProvider) {
        self.apiProvider = apiProvider
    }

    public func visitPreview(token: String) async throws -> VisitPreviewDto {
        try await api.visitPreview(token: token)
    }
    public func visitClaim(token: String, turnstileToken: String? = nil) async throws -> OkResponse {
        try await api.visitClaim(token: token, VisitClaimReq(turnstileToken: turnstileToken))
    }
    public func visitMe() async throws -> VisitRideDto { try await api.visitMe() }
    public func visitLocation() async throws -> RideLocationDto { try await api.visitLocation() }
    public func visitReadiness(status: String, notes: String? = nil) async throws -> OkResponse {
        try await api.visitReadiness(ReadinessReq(status: status, notes: notes))
    }
    public func careStatus(token: String) async throws -> CareStatusDto {
        try await api.careStatus(token: token)
    }
    public func careReadiness(token: String, status: String, notes: String? = nil) async throws -> OkResponse {
        try await api.careReadiness(token: token, ReadinessReq(status: status, notes: notes))
    }
}

public final class FamilyRepository: @unchecked Sendable {
    private let apiProvider: ApiProvider
    private var api: any GraceRideAPIProtocol { apiProvider.get() }

    public init(apiProvider: ApiProvider) {
        self.apiProvider = apiProvider
    }

    public func fetch() async throws -> FamilyStateDto { try await api.family() }
    public func create(name: String) async throws -> FamilyCreateRespDto {
        try await api.createFamily(FamilyNameReq(name: name))
    }
    public func rename(name: String) async throws -> OkResponse {
        try await api.renameFamily(FamilyNameReq(name: name))
    }
    public func delete() async throws -> OkResponse { try await api.deleteFamily() }
    public func leave() async throws -> OkResponse { try await api.leaveFamily() }
    public func addPerson(phone: String) async throws -> FamilyAddPersonRespDto {
        try await api.addFamilyPerson(FamilyPhoneReq(phone: phone))
    }
    public func removeMember(userId: Int64) async throws -> OkResponse {
        try await api.removeFamilyMember(userId: userId)
    }
    public func cancelRequest(id: Int64) async throws -> OkResponse { try await api.cancelFamilyRequest(id: id) }
    public func acceptRequest(id: Int64) async throws -> OkResponse { try await api.acceptFamilyRequest(id: id) }
    public func declineRequest(id: Int64) async throws -> OkResponse { try await api.declineFamilyRequest(id: id) }
    public func revokeInvite(id: Int64) async throws -> OkResponse { try await api.revokeFamilyInvite(id: id) }
}

public final class FinanceRepository: @unchecked Sendable {
    private let apiProvider: ApiProvider
    private var api: any GraceRideAPIProtocol { apiProvider.get() }

    public init(apiProvider: ApiProvider) {
        self.apiProvider = apiProvider
    }

    public func reimbursements(scope: String = "mine", status: String? = nil, page: Int = 1, limit: Int = 25) async throws -> ReimbursementsPageDto {
        try await api.reimbursements(scope: scope, status: status, page: page, limit: limit)
    }
    public func reimbursementDetail(id: Int64) async throws -> ReimbursementDto {
        try await api.reimbursementDetail(id: id)
    }
    public func createReimbursement(_ req: CreateReimbursementReq) async throws -> IdRespDto {
        try await api.createReimbursement(req)
    }
    public func updateReimbursement(id: Int64, _ req: CreateReimbursementReq) async throws -> OkResponse {
        try await api.updateReimbursement(id: id, req)
    }
    public func reviewReimbursement(id: Int64, action: String, note: String? = nil) async throws -> OkResponse {
        try await api.reviewReimbursement(id: id, ReviewReimbursementReq(action: action, note: note))
    }
    public func payReimbursement(id: Int64, payeeVerified: Bool, paidRef: String) async throws -> OkResponse {
        try await api.payReimbursement(id: id, PayReimbursementReq(payeeVerified: payeeVerified, paidRef: paidRef))
    }
    public func settlements(page: Int = 1, limit: Int = 25) async throws -> SettlementsPageDto {
        try await api.settlements(page: page, limit: limit)
    }
    public func settlementDetail(id: Int64) async throws -> SettlementDetailDto {
        try await api.settlementDetail(id: id)
    }
    public func createSettlement(eventId: Int64, _ req: SettlementInReq) async throws -> IdRespDto {
        try await api.createSettlement(eventId: eventId, req)
    }
    public func updateSettlement(id: Int64, _ req: SettlementInReq) async throws -> OkResponse {
        try await api.updateSettlement(id: id, req)
    }
    public func deleteSettlement(id: Int64) async throws -> OkResponse {
        try await api.deleteSettlement(id: id)
    }
    public func publishSettlement(id: Int64) async throws -> OkResponse {
        try await api.publishSettlement(id: id)
    }
    public func closeSettlement(id: Int64) async throws -> OkResponse {
        try await api.closeSettlement(id: id)
    }
    public func verifyShare(shareId: Int64, action: String, note: String? = nil) async throws -> OkResponse {
        try await api.verifyShare(id: shareId, VerifyShareReq(action: action, note: note))
    }
}

public final class HelpAndReportsRepository: @unchecked Sendable {
    private let apiProvider: ApiProvider
    private var api: any GraceRideAPIProtocol { apiProvider.get() }

    public init(apiProvider: ApiProvider) {
        self.apiProvider = apiProvider
    }

    public func guides(includeDrafts: Bool? = nil) async throws -> [GuideSummaryDto] {
        try await api.helpGuides(includeDrafts: includeDrafts)
    }
    public func guideDetail(key: String) async throws -> GuideDetailDto {
        try await api.helpGuideDetail(key: key)
    }
    public func guideFeedback(id: Int64, helpful: Bool) async throws -> GuideFeedbackResp {
        try await api.helpGuideFeedback(id: id, GuideFeedbackReq(helpful: helpful))
    }
    public func tickets(all: Bool? = nil, status: String? = nil) async throws -> [TicketSummaryDto] {
        try await api.helpTickets(all: all, status: status)
    }
    public func ticketDetail(id: Int64) async throws -> TicketDetailDto {
        try await api.helpTicketDetail(id: id)
    }
    public func createTicket(subject: String, body: String, rideId: Int64? = nil, fileId: Int64? = nil) async throws -> IdRespDto {
        try await api.createHelpTicket(CreateTicketReq(subject: subject, body: body, rideId: rideId, fileId: fileId))
    }
    public func replyTicket(id: Int64, body: String, fileId: Int64? = nil) async throws -> OkResponse {
        try await api.replyHelpTicket(id: id, TicketReplyReq(body: body, fileId: fileId))
    }
    public func closeTicket(id: Int64) async throws -> OkResponse { try await api.closeHelpTicket(id: id) }
    public func reopenTicket(id: Int64) async throws -> OkResponse { try await api.reopenHelpTicket(id: id) }
    public func monthlyReport(month: String? = nil, range: String? = nil) async throws -> MonthReportDto {
        try await api.monthlyReport(month: month, range: range)
    }
}

public final class RecoveryRepository: @unchecked Sendable {
    private let apiProvider: ApiProvider
    private var api: any GraceRideAPIProtocol { apiProvider.get() }

    public init(apiProvider: ApiProvider) {
        self.apiProvider = apiProvider
    }

    public func list() async throws -> [RecoveryRequestDto] { try await api.adminRecovery() }
    public func approve(id: Int64) async throws -> ApproveRecoveryResDto { try await api.approveRecovery(id: id) }
    public func reject(id: Int64) async throws -> OkResponse { try await api.rejectRecovery(id: id) }
    public func issuePasskeyReset(userId: Int64) async throws -> ApproveRecoveryResDto {
        try await api.issuePasskeyReset(userId: userId)
    }
}

import Foundation

/// Typed REST API surface mirroring `android/.../ApiService.kt` against the shared Rust/Axum backend.
public protocol GraceRideAPIProtocol: Sendable {
    // Auth & Session
    func me() async throws -> Me
    func devUsers() async throws -> [DevUser]
    func devLogin(email: String) async throws -> OkResponse
    func logout(_ body: LogoutReq) async throws -> OkResponse
    func logoutAll() async throws -> OkResponse
    func lock() async throws -> OkResponse
    func unlock(_ body: UnlockReq) async throws -> OkResponse
    func acceptTerms(_ body: TermsReq) async throws -> OkResponse
    func turnstileConfig() async throws -> TurnstileConfigDto
    func googleConfig() async throws -> GoogleConfigDto
    func googleStart(_ body: GoogleStartReq) async throws -> GoogleStartResp
    func googleLinkStart(_ body: GoogleLinkStartReq) async throws -> GoogleStartResp
    func googleNativeExchange(_ body: GoogleNativeExchangeReq) async throws -> GoogleNativeExchangeResp
    func googleTotpComplete(_ body: GoogleTotpCompleteReq) async throws -> OkResponse
    func googleUnlink() async throws -> OkResponse
    func invitePreview(token: String) async throws -> InvitePreviewDto
    func inviteAccept(token: String, _ body: InviteAcceptReq) async throws -> OkResponse
    func passwordLogin(_ body: PasswordLoginReq) async throws -> OkResponse
    func passkeyLoginStart(_ body: PasskeyStartReq) async throws -> PasskeyStart
    func passkeyLoginFinish(_ body: PasskeyFinishReq) async throws -> OkResponse
    func passkeyReauthStart() async throws -> PasskeyStart
    func passkeyReauthFinish(_ body: PasskeyFinishReq) async throws -> OkResponse
    func passkeyRegisterStart() async throws -> PasskeyStart
    func passkeyRegisterFinish(_ body: PasskeyFinishReq) async throws -> OkResponse
    func passkeys() async throws -> [PasskeyInfo]
    func deletePasskey(id: Int64) async throws -> OkResponse
    func getTheme() async throws -> ThemeConfigDto

    // Profile & Community
    func updateProfile(_ body: ProfileUpdateReq) async throws -> OkResponse
    func exportMyData() async throws -> Data
    func announcements() async throws -> [Announcement]
    func notificationsPage(before: Int64?, limit: Int, unreadOnly: Bool?, category: String?, passive: Bool) async throws -> NotificationPageDto
    func readAllNotifications(_ body: ReadAllReq) async throws -> NotificationActionResp
    func readPath(_ body: ReadPathReq) async throws -> ReadPathResp
    func readNotification(id: Int64) async throws -> NotificationActionResp
    func unreadNotification(id: Int64) async throws -> NotificationActionResp
    func deleteNotification(id: Int64) async throws -> NotificationActionResp
    func notificationPrefs(passive: Bool) async throws -> NotificationPrefsDto
    func updateNotificationPrefs(_ body: UpdateNotificationPrefsReq) async throws -> OkResponse
    func registerMobileToken(_ body: MobilePushTokenReq) async throws -> OkResponse
    func unregisterMobileToken(_ body: MobilePushTokenDel) async throws -> OkResponse
    func myReportBadges() async throws -> MemberReportResp

    // Rides & Places & Drivers
    func areas() async throws -> [Area]
    func places(query: String) async throws -> [Place]
    func savedPlaces() async throws -> [SavedPlace]
    func createSavedPlace(_ body: SavedPlaceReq) async throws -> CreateSavedPlaceRes
    func updateSavedPlace(id: Int64, _ body: SavedPlaceReq) async throws -> OkResponse
    func deleteSavedPlace(id: Int64) async throws -> OkResponse
    func proxyRiders() async throws -> [ProxyRider]
    func createProxyRider(_ body: ProxyRiderReq) async throws -> CreateProxyRiderRes
    func updateProxyRider(id: Int64, _ body: ProxyRiderReq) async throws -> OkResponse
    func deleteProxyRider(id: Int64) async throws -> OkResponse
    func myRides(scope: String?, passive: Bool) async throws -> [Ride]
    func ride(id: Int64) async throws -> Ride
    func createRide(_ body: CreateRideReq) async throws -> CreateRideRes
    func cancelRide(id: Int64, _ body: CancelReq) async throws -> OkResponse
    func respondRide(id: Int64, _ body: RespondReq) async throws -> OkResponse
    func readiness(id: Int64, _ body: ReadinessReq) async throws -> OkResponse
    func confirmAssignment(id: Int64) async throws -> OkResponse
    func startRide(id: Int64) async throws -> OkResponse
    func arrivedGate(id: Int64) async throws -> OkResponse
    func pickupRide(id: Int64) async throws -> OkResponse
    func completeRide(id: Int64) async throws -> OkResponse
    func driverDelay(id: Int64, _ body: DriverDelayReq) async throws -> OkResponse
    func withdrawRide(id: Int64, _ body: WithdrawReq) async throws -> OkResponse
    func driverSchedule(from: String, to: String) async throws -> [Ride]
    func driverRequests(mineAreas: Bool?) async throws -> [Ride]
    func claimRide(id: Int64) async throws -> OkResponse
    func driverRoute() async throws -> DriverRouteResp
    func postDriverLocation(_ body: DriverLocationReq) async throws -> LocationShareResp
    func stopDriverLocation() async throws -> OkResponse
    func rideLocation(id: Int64) async throws -> RideLocationDto
    func postPassengerLocation(id: Int64, _ body: PassengerLocationReq) async throws -> LocationShareResp
    func stopPassengerLocation(id: Int64) async throws -> OkResponse
    func rideMessages(id: Int64, after: Int64?) async throws -> ChatThreadDto
    func postRideMessage(id: Int64, _ body: PostMessageReq) async throws -> PostMessageRes
    func markRideChatRead(id: Int64, _ body: MarkReadReq) async throws -> OkResponse
    func reactRideMessage(id: Int64, messageId: Int64, _ body: ReactReq) async throws -> ReactRes
    func driverProfile() async throws -> DriverProfile
    func updateDriverProfile(_ body: DriverProfileReq) async throws -> OkResponse
    func createDriverVehicle(_ body: DriverVehicleReq) async throws -> DriverVehicle
    func updateDriverVehicle(id: Int64, _ body: DriverVehicleReq) async throws -> DriverVehicle
    func deleteDriverVehicle(id: Int64) async throws -> OkResponse
    func selectDriverVehicle(id: Int64) async throws -> SelectVehicleRes

    // Events
    func events(scope: String?, hideDrafts: Bool?, passive: Bool) async throws -> [EventItem]
    func event(id: Int64) async throws -> EventItem
    func eventSignups(id: Int64) async throws -> [EventSignupDto]
    func signup(id: Int64, _ body: SignupReq) async throws -> OkResponse
    func withdraw(id: Int64) async throws -> OkResponse
    func publishEvent(id: Int64) async throws -> OkResponse
    func unpublishEvent(id: Int64) async throws -> OkResponse
    func eventCheckinInfo(id: Int64) async throws -> CheckinInfoDto
    func selfCheckin(id: Int64, _ body: CheckinReq) async throws -> CheckinResp
    func checkinByCode(_ body: CheckinByCodeReq) async throws -> CheckinResp
    func scanMemberPass(id: Int64, _ body: ScanMemberReq) async throws -> ScanMemberResp
    func markAttendance(id: Int64, _ body: MarkAttendanceReq) async throws -> OkResponse

    // Costs & Files
    func myShares() async throws -> [Share]
    func submitProof(id: Int64, _ body: ProofReq) async throws -> OkResponse
    func upload(data: Data, filename: String, mime: String) async throws -> FileRef

    // Public Visit & CarePass
    func visitPreview(token: String) async throws -> VisitPreviewDto
    func visitClaim(token: String, _ body: VisitClaimReq) async throws -> OkResponse
    func visitMe() async throws -> VisitRideDto
    func visitLocation() async throws -> RideLocationDto
    func visitReadiness(_ body: ReadinessReq) async throws -> OkResponse
    func careStatus(token: String) async throws -> CareStatusDto
    func careReadiness(token: String, _ body: ReadinessReq) async throws -> OkResponse

    // Family Circle
    func family() async throws -> FamilyStateDto
    func createFamily(_ body: FamilyNameReq) async throws -> FamilyCreateRespDto
    func renameFamily(_ body: FamilyNameReq) async throws -> OkResponse
    func deleteFamily() async throws -> OkResponse
    func leaveFamily() async throws -> OkResponse
    func addFamilyPerson(_ body: FamilyPhoneReq) async throws -> FamilyAddPersonRespDto
    func removeFamilyMember(userId: Int64) async throws -> OkResponse
    func cancelFamilyRequest(id: Int64) async throws -> OkResponse
    func acceptFamilyRequest(id: Int64) async throws -> OkResponse
    func declineFamilyRequest(id: Int64) async throws -> OkResponse
    func revokeFamilyInvite(id: Int64) async throws -> OkResponse

    // Reimbursements & Settlements
    func reimbursements(scope: String, status: String?, page: Int, limit: Int) async throws -> ReimbursementsPageDto
    func reimbursementDetail(id: Int64) async throws -> ReimbursementDto
    func createReimbursement(_ body: CreateReimbursementReq) async throws -> IdRespDto
    func updateReimbursement(id: Int64, _ body: CreateReimbursementReq) async throws -> OkResponse
    func reviewReimbursement(id: Int64, _ body: ReviewReimbursementReq) async throws -> OkResponse
    func payReimbursement(id: Int64, _ body: PayReimbursementReq) async throws -> OkResponse
    func settlements(page: Int, limit: Int) async throws -> SettlementsPageDto
    func settlementDetail(id: Int64) async throws -> SettlementDetailDto
    func createSettlement(eventId: Int64, _ body: SettlementInReq) async throws -> IdRespDto
    func updateSettlement(id: Int64, _ body: SettlementInReq) async throws -> OkResponse
    func deleteSettlement(id: Int64) async throws -> OkResponse
    func publishSettlement(id: Int64) async throws -> OkResponse
    func closeSettlement(id: Int64) async throws -> OkResponse
    func verifyShare(id: Int64, _ body: VerifyShareReq) async throws -> OkResponse

    // Help, Guides, Reports & Passkey Resets
    func helpGuides(includeDrafts: Bool?) async throws -> [GuideSummaryDto]
    func helpGuideDetail(key: String) async throws -> GuideDetailDto
    func helpGuideFeedback(id: Int64, _ body: GuideFeedbackReq) async throws -> GuideFeedbackResp
    func helpTickets(all: Bool?, status: String?) async throws -> [TicketSummaryDto]
    func helpTicketDetail(id: Int64) async throws -> TicketDetailDto
    func createHelpTicket(_ body: CreateTicketReq) async throws -> IdRespDto
    func replyHelpTicket(id: Int64, _ body: TicketReplyReq) async throws -> OkResponse
    func closeHelpTicket(id: Int64) async throws -> OkResponse
    func reopenHelpTicket(id: Int64) async throws -> OkResponse
    func monthlyReport(month: String?, range: String?) async throws -> MonthReportDto
    func adminRecovery() async throws -> [RecoveryRequestDto]
    func approveRecovery(id: Int64) async throws -> ApproveRecoveryResDto
    func rejectRecovery(id: Int64) async throws -> OkResponse
    func issuePasskeyReset(userId: Int64) async throws -> ApproveRecoveryResDto

    // Codes, Feature Flags, Apple Auth, TOTP/Password, Erasure, Push & Staff
    func codes() async throws -> PublicCodesResp
    func features() async throws -> PublicFeaturesResp
    func appleConfig() async throws -> AppleAuthConfig
    func appleNative(_ body: AppleNativeReq) async throws -> AppleNativeResp
    func totpSetup() async throws -> TotpSetupResp
    func totpEnable(_ body: TotpCodeReq) async throws -> TotpEnableResp
    func totpVerify(_ body: TotpCodeReq) async throws -> OkResponse
    func totpReauth(_ body: TotpCodeReq) async throws -> OkResponse
    func regenerateBackupCodes() async throws -> BackupCodesResp
    func setPassword(_ body: SetPasswordReq) async throws -> OkResponse
    func pushSubscriptions() async throws -> PushSubscriptionsResp
    func deleteMobilePushToken(id: Int64) async throws -> OkResponse
    func deletePushSubscription(id: Int64) async throws -> OkResponse
    func sendTestPush() async throws -> PushTestResp
    func requestErasure(_ body: ErasureRequestReq) async throws -> ErasureRequestResp
    func thirdPartyLicenses() async throws -> [LicensePackageDto]
    func eventVisitors(id: Int64) async throws -> [VisitorPassDto]
    func createEventVisitor(id: Int64, _ body: CreateVisitorPassReq) async throws -> CreateVisitorPassResp
    func reissueVisitorPass(id: Int64) async throws -> VisitorUrlResp
    func revokeVisitorPass(id: Int64) async throws -> OkResponse
    func createEvent(_ body: EventUpsertReq) async throws -> EventCreateResp
    func updateEvent(id: Int64, _ body: EventUpsertReq) async throws -> OkResponse
    func duplicateEvent(id: Int64, _ body: EventDuplicateReq) async throws -> EventCreateResp
    func adminDashboard() async throws -> AdminDashboardSummary
    func trafficUnmatched24h() async throws -> Unmatched24hDto
    func adminRides(status: String?, page: Int, limit: Int) async throws -> AdminRidesPageDto
    func adminLive() async throws -> AdminLiveDriversDto
    func adminDrivers() async throws -> [AdminDriverDto]
    func trafficPlans() async throws -> [TrafficEventPlanItemDto]
    func eventPlan(id: Int64) async throws -> AdminPlanData
    func arrangeEventPlan(id: Int64, _ body: ArrangePlanReq) async throws -> AdminPlanArrangeResp
    func applyEventPlan(id: Int64, _ body: AdminPlanApplyReq) async throws -> OkResponse
    func staffApproveRide(id: Int64) async throws -> OkResponse
    func staffReturnRide(id: Int64, _ body: CancelReq) async throws -> OkResponse
    func staffReassignRide(id: Int64, _ body: StaffReassignReq) async throws -> OkResponse
    func staffAltTransportRide(id: Int64, _ body: CancelReq) async throws -> OkResponse
}

public final class GraceRideAPI: GraceRideAPIProtocol, @unchecked Sendable {
    public let client: HTTPClient

    public init(client: HTTPClient) {
        self.client = client
    }

    // MARK: Auth & Session
    public func me() async throws -> Me { try await client.get("api/auth/me") }
    public func devUsers() async throws -> [DevUser] { try await client.get("api/auth/dev-users") }
    public func devLogin(email: String) async throws -> OkResponse {
        try await client.post("api/auth/dev-login", body: ["email": email])
    }
    public func logout(_ body: LogoutReq = LogoutReq()) async throws -> OkResponse {
        try await client.post("api/auth/logout", body: body)
    }
    public func logoutAll() async throws -> OkResponse { try await client.post("api/auth/logout-all") }
    public func lock() async throws -> OkResponse { try await client.post("api/auth/lock") }
    public func unlock(_ body: UnlockReq) async throws -> OkResponse { try await client.post("api/auth/unlock", body: body) }
    public func acceptTerms(_ body: TermsReq) async throws -> OkResponse { try await client.post("api/auth/terms", body: body) }
    public func turnstileConfig() async throws -> TurnstileConfigDto { try await client.get("api/auth/turnstile") }
    public func googleConfig() async throws -> GoogleConfigDto { try await client.get("api/auth/google/config") }
    public func googleStart(_ body: GoogleStartReq) async throws -> GoogleStartResp {
        try await client.post("api/auth/google/start", body: body)
    }
    public func googleLinkStart(_ body: GoogleLinkStartReq) async throws -> GoogleStartResp {
        try await client.post("api/auth/google/link/start", body: body)
    }
    public func googleNativeExchange(_ body: GoogleNativeExchangeReq) async throws -> GoogleNativeExchangeResp {
        try await client.post("api/auth/google/native/exchange", body: body)
    }
    public func googleTotpComplete(_ body: GoogleTotpCompleteReq) async throws -> OkResponse {
        try await client.post("api/auth/google/totp/complete", body: body)
    }
    public func googleUnlink() async throws -> OkResponse {
        try await client.delete("api/auth/google")
    }
    public func invitePreview(token: String) async throws -> InvitePreviewDto {
        try await client.get(Self.invitePath(token))
    }
    public func inviteAccept(token: String, _ body: InviteAcceptReq) async throws -> OkResponse {
        try await client.post(Self.invitePath(token) + "/accept", body: body)
    }

    private static func invitePath(_ token: String) -> String {
        let enc = token.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? token
        return "api/invites/\(enc)"
    }
    public func passwordLogin(_ body: PasswordLoginReq) async throws -> OkResponse {
        try await client.post("api/auth/login", body: body)
    }
    public func passkeyLoginStart(_ body: PasskeyStartReq) async throws -> PasskeyStart {
        try await client.post("api/auth/passkey/login/start", body: body)
    }
    public func passkeyLoginFinish(_ body: PasskeyFinishReq) async throws -> OkResponse {
        try await client.post("api/auth/passkey/login/finish", body: body)
    }
    public func passkeyReauthStart() async throws -> PasskeyStart {
        try await client.post("api/auth/passkey/reauth/start")
    }
    public func passkeyReauthFinish(_ body: PasskeyFinishReq) async throws -> OkResponse {
        try await client.post("api/auth/passkey/reauth/finish", body: body)
    }
    public func passkeyRegisterStart() async throws -> PasskeyStart {
        try await client.post("api/auth/passkey/register/start")
    }
    public func passkeyRegisterFinish(_ body: PasskeyFinishReq) async throws -> OkResponse {
        try await client.post("api/auth/passkey/register/finish", body: body)
    }
    public func passkeys() async throws -> [PasskeyInfo] { try await client.get("api/auth/passkeys") }
    public func deletePasskey(id: Int64) async throws -> OkResponse {
        try await client.delete("api/auth/passkeys/\(id)")
    }

    // MARK: Profile & Community
    public func updateProfile(_ body: ProfileUpdateReq) async throws -> OkResponse {
        try await client.put("api/me", body: body)
    }
    public func exportMyData() async throws -> Data {
        try await client.getRawData("api/me/export")
    }
    public func announcements() async throws -> [Announcement] { try await client.get("api/announcements") }
    public func notificationsPage(before: Int64? = nil, limit: Int = 30, unreadOnly: Bool? = nil, category: String? = nil, passive: Bool = false) async throws -> NotificationPageDto {
        var items = [URLQueryItem(name: "limit", value: String(limit))]
        if let before { items.append(URLQueryItem(name: "before", value: String(before))) }
        if let unreadOnly { items.append(URLQueryItem(name: "unread_only", value: unreadOnly ? "true" : "false")) }
        if let category, !category.isEmpty { items.append(URLQueryItem(name: "category", value: category)) }
        return try await client.get("api/notifications", query: items, headers: passive ? ["X-Passive-Poll": "1"] : [:])
    }
    public func readAllNotifications(_ body: ReadAllReq = ReadAllReq()) async throws -> NotificationActionResp {
        try await client.post("api/notifications/read-all", body: body)
    }
    public func readPath(_ body: ReadPathReq) async throws -> ReadPathResp {
        try await client.post("api/notifications/read-path", body: body)
    }
    public func readNotification(id: Int64) async throws -> NotificationActionResp {
        try await client.post("api/notifications/\(id)/read")
    }
    public func unreadNotification(id: Int64) async throws -> NotificationActionResp {
        try await client.post("api/notifications/\(id)/unread")
    }
    public func deleteNotification(id: Int64) async throws -> NotificationActionResp {
        try await client.delete("api/notifications/\(id)")
    }
    public func notificationPrefs(passive: Bool = false) async throws -> NotificationPrefsDto {
        try await client.get("api/notifications/preferences", headers: passive ? ["X-Passive-Poll": "1"] : [:])
    }
    public func updateNotificationPrefs(_ body: UpdateNotificationPrefsReq) async throws -> OkResponse {
        try await client.put("api/notifications/preferences", body: body)
    }
    public func registerMobileToken(_ body: MobilePushTokenReq) async throws -> OkResponse {
        try await client.post("api/push/mobile-token", body: body)
    }
    public func unregisterMobileToken(_ body: MobilePushTokenDel) async throws -> OkResponse {
        try await client.delete("api/push/mobile-token", body: body)
    }
    public func myReportBadges() async throws -> MemberReportResp {
        try await client.get("api/reports/my")
    }

    // MARK: Rides & Places & Drivers
    public func areas() async throws -> [Area] { try await client.get("api/areas") }
    public func places(query: String) async throws -> [Place] {
        try await client.get("api/places", query: [URLQueryItem(name: "q", value: query)])
    }
    public func savedPlaces() async throws -> [SavedPlace] { try await client.get("api/saved-places") }
    public func createSavedPlace(_ body: SavedPlaceReq) async throws -> CreateSavedPlaceRes {
        try await client.post("api/saved-places", body: body)
    }
    public func updateSavedPlace(id: Int64, _ body: SavedPlaceReq) async throws -> OkResponse {
        try await client.put("api/saved-places/\(id)", body: body)
    }
    public func deleteSavedPlace(id: Int64) async throws -> OkResponse {
        try await client.delete("api/saved-places/\(id)")
    }
    public func proxyRiders() async throws -> [ProxyRider] { try await client.get("api/proxy-riders") }
    public func createProxyRider(_ body: ProxyRiderReq) async throws -> CreateProxyRiderRes {
        try await client.post("api/proxy-riders", body: body)
    }
    public func updateProxyRider(id: Int64, _ body: ProxyRiderReq) async throws -> OkResponse {
        try await client.put("api/proxy-riders/\(id)", body: body)
    }
    public func deleteProxyRider(id: Int64) async throws -> OkResponse {
        try await client.delete("api/proxy-riders/\(id)")
    }
    public func myRides(scope: String? = nil, passive: Bool = false) async throws -> [Ride] {
        var q: [URLQueryItem] = []
        if let scope { q.append(URLQueryItem(name: "scope", value: scope)) }
        return try await client.get("api/rides", query: q, headers: passive ? ["X-Passive-Poll": "1"] : [:])
    }
    public func ride(id: Int64) async throws -> Ride { try await client.get("api/rides/\(id)") }
    public func createRide(_ body: CreateRideReq) async throws -> CreateRideRes {
        try await client.post("api/rides", body: body)
    }
    public func cancelRide(id: Int64, _ body: CancelReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/cancel", body: body)
    }
    public func respondRide(id: Int64, _ body: RespondReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/respond", body: body)
    }
    public func readiness(id: Int64, _ body: ReadinessReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/readiness", body: body)
    }
    public func confirmAssignment(id: Int64) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/confirm-assignment")
    }
    public func startRide(id: Int64) async throws -> OkResponse { try await client.post("api/rides/\(id)/start") }
    public func arrivedGate(id: Int64) async throws -> OkResponse { try await client.post("api/rides/\(id)/arrived-gate") }
    public func pickupRide(id: Int64) async throws -> OkResponse { try await client.post("api/rides/\(id)/pickup") }
    public func completeRide(id: Int64) async throws -> OkResponse { try await client.post("api/rides/\(id)/complete") }
    public func driverDelay(id: Int64, _ body: DriverDelayReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/driver-delay", body: body)
    }
    public func withdrawRide(id: Int64, _ body: WithdrawReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/withdraw", body: body)
    }
    public func driverSchedule(from: String, to: String) async throws -> [Ride] {
        try await client.get("api/driver/schedule", query: [
            URLQueryItem(name: "from", value: from),
            URLQueryItem(name: "to", value: to),
        ])
    }
    public func driverRequests(mineAreas: Bool? = nil) async throws -> [Ride] {
        var q: [URLQueryItem] = []
        if let mineAreas { q.append(URLQueryItem(name: "mine_areas", value: mineAreas ? "true" : "false")) }
        return try await client.get("api/driver/requests", query: q)
    }
    public func claimRide(id: Int64) async throws -> OkResponse { try await client.post("api/rides/\(id)/claim") }
    public func driverRoute() async throws -> DriverRouteResp { try await client.get("api/driver/route") }
    public func postDriverLocation(_ body: DriverLocationReq) async throws -> LocationShareResp {
        try await client.post("api/driver/location", body: body)
    }
    public func stopDriverLocation() async throws -> OkResponse { try await client.delete("api/driver/location") }
    public func rideLocation(id: Int64) async throws -> RideLocationDto { try await client.get("api/rides/\(id)/location") }
    public func postPassengerLocation(id: Int64, _ body: PassengerLocationReq) async throws -> LocationShareResp {
        try await client.post("api/rides/\(id)/passenger-location", body: body)
    }
    public func stopPassengerLocation(id: Int64) async throws -> OkResponse {
        try await client.delete("api/rides/\(id)/passenger-location")
    }
    public func rideMessages(id: Int64, after: Int64? = nil) async throws -> ChatThreadDto {
        var q: [URLQueryItem] = []
        if let after { q.append(URLQueryItem(name: "after", value: String(after))) }
        return try await client.get("api/rides/\(id)/messages", query: q)
    }
    public func postRideMessage(id: Int64, _ body: PostMessageReq) async throws -> PostMessageRes {
        try await client.post("api/rides/\(id)/messages", body: body)
    }
    public func markRideChatRead(id: Int64, _ body: MarkReadReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/messages/read", body: body)
    }
    public func reactRideMessage(id: Int64, messageId: Int64, _ body: ReactReq) async throws -> ReactRes {
        try await client.post("api/rides/\(id)/messages/\(messageId)/reactions", body: body)
    }
    public func driverProfile() async throws -> DriverProfile { try await client.get("api/driver/profile") }
    public func updateDriverProfile(_ body: DriverProfileReq) async throws -> OkResponse {
        try await client.put("api/driver/profile", body: body)
    }
    public func createDriverVehicle(_ body: DriverVehicleReq) async throws -> DriverVehicle {
        try await client.post("api/driver/vehicles", body: body)
    }
    public func updateDriverVehicle(id: Int64, _ body: DriverVehicleReq) async throws -> DriverVehicle {
        try await client.put("api/driver/vehicles/\(id)", body: body)
    }
    public func deleteDriverVehicle(id: Int64) async throws -> OkResponse {
        try await client.delete("api/driver/vehicles/\(id)")
    }
    public func selectDriverVehicle(id: Int64) async throws -> SelectVehicleRes {
        try await client.post("api/driver/vehicles/\(id)/select")
    }

    // MARK: Events
    public func events(scope: String? = nil, hideDrafts: Bool? = nil, passive: Bool = false) async throws -> [EventItem] {
        var q: [URLQueryItem] = []
        if let scope { q.append(URLQueryItem(name: "scope", value: scope)) }
        if let hideDrafts { q.append(URLQueryItem(name: "hide_drafts", value: hideDrafts ? "true" : "false")) }
        return try await client.get("api/events", query: q, headers: passive ? ["X-Passive-Poll": "1"] : [:])
    }
    public func event(id: Int64) async throws -> EventItem { try await client.get("api/events/\(id)") }
    public func eventSignups(id: Int64) async throws -> [EventSignupDto] {
        try await client.get("api/events/\(id)/signups")
    }
    public func signup(id: Int64, _ body: SignupReq) async throws -> OkResponse {
        try await client.post("api/events/\(id)/signup", body: body)
    }
    public func withdraw(id: Int64) async throws -> OkResponse { try await client.post("api/events/\(id)/withdraw") }
    public func publishEvent(id: Int64) async throws -> OkResponse { try await client.post("api/events/\(id)/publish") }
    public func unpublishEvent(id: Int64) async throws -> OkResponse { try await client.post("api/events/\(id)/unpublish") }
    public func eventCheckinInfo(id: Int64) async throws -> CheckinInfoDto {
        try await client.get("api/events/\(id)/checkin")
    }
    public func selfCheckin(id: Int64, _ body: CheckinReq) async throws -> CheckinResp {
        try await client.post("api/events/\(id)/checkin", body: body)
    }
    public func checkinByCode(_ body: CheckinByCodeReq) async throws -> CheckinResp {
        try await client.post("api/events/checkin", body: body)
    }
    public func scanMemberPass(id: Int64, _ body: ScanMemberReq) async throws -> ScanMemberResp {
        try await client.post("api/events/\(id)/checkin/scan-member", body: body)
    }
    public func markAttendance(id: Int64, _ body: MarkAttendanceReq) async throws -> OkResponse {
        try await client.post("api/events/\(id)/attendance", body: body)
    }

    // MARK: Costs & Files
    public func myShares() async throws -> [Share] { try await client.get("api/me/shares") }
    public func submitProof(id: Int64, _ body: ProofReq) async throws -> OkResponse {
        try await client.post("api/shares/\(id)/proof", body: body)
    }
    public func upload(data: Data, filename: String, mime: String) async throws -> FileRef {
        try await client.uploadMultipart("api/files", filename: filename, mime: mime, fileData: data)
    }
    public func getTheme() async throws -> ThemeConfigDto {
        try await client.get("api/theme")
    }

    // MARK: Public Visit & CarePass
    private static func safeTokenPath(_ token: String) -> String {
        token.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? token
    }

    public func visitPreview(token: String) async throws -> VisitPreviewDto {
        try await client.get("api/visit/\(Self.safeTokenPath(token))")
    }
    public func visitClaim(token: String, _ body: VisitClaimReq) async throws -> OkResponse {
        try await client.post("api/visit/\(Self.safeTokenPath(token))/claim", body: body)
    }
    public func visitMe() async throws -> VisitRideDto { try await client.get("api/visit/me") }
    public func visitLocation() async throws -> RideLocationDto { try await client.get("api/visit/me/location") }
    public func visitReadiness(_ body: ReadinessReq) async throws -> OkResponse {
        try await client.post("api/visit/me/readiness", body: body)
    }
    public func careStatus(token: String) async throws -> CareStatusDto {
        try await client.get("api/care/\(Self.safeTokenPath(token))")
    }
    public func careReadiness(token: String, _ body: ReadinessReq) async throws -> OkResponse {
        try await client.post("api/care/\(Self.safeTokenPath(token))/readiness", body: body)
    }

    // MARK: Family Circle
    public func family() async throws -> FamilyStateDto { try await client.get("api/me/family") }
    public func createFamily(_ body: FamilyNameReq) async throws -> FamilyCreateRespDto {
        try await client.post("api/me/family", body: body)
    }
    public func renameFamily(_ body: FamilyNameReq) async throws -> OkResponse {
        try await client.patch("api/me/family", body: body)
    }
    public func deleteFamily() async throws -> OkResponse { try await client.delete("api/me/family") }
    public func leaveFamily() async throws -> OkResponse { try await client.post("api/me/family/leave") }
    public func addFamilyPerson(_ body: FamilyPhoneReq) async throws -> FamilyAddPersonRespDto {
        try await client.post("api/me/family/people", body: body)
    }
    public func removeFamilyMember(userId: Int64) async throws -> OkResponse {
        try await client.delete("api/me/family/members/\(userId)")
    }
    public func cancelFamilyRequest(id: Int64) async throws -> OkResponse {
        try await client.delete("api/me/family/requests/\(id)")
    }
    public func acceptFamilyRequest(id: Int64) async throws -> OkResponse {
        try await client.post("api/me/family/requests/\(id)/accept")
    }
    public func declineFamilyRequest(id: Int64) async throws -> OkResponse {
        try await client.post("api/me/family/requests/\(id)/decline")
    }
    public func revokeFamilyInvite(id: Int64) async throws -> OkResponse {
        try await client.delete("api/me/family/invites/\(id)")
    }

    // MARK: Reimbursements & Settlements
    public func reimbursements(scope: String = "mine", status: String? = nil, page: Int = 1, limit: Int = 25) async throws -> ReimbursementsPageDto {
        var q = [
            URLQueryItem(name: "scope", value: scope),
            URLQueryItem(name: "page", value: String(page)),
            URLQueryItem(name: "limit", value: String(limit)),
        ]
        if let status, !status.isEmpty { q.append(URLQueryItem(name: "status", value: status)) }
        return try await client.get("api/reimbursements", query: q)
    }
    public func reimbursementDetail(id: Int64) async throws -> ReimbursementDto {
        try await client.get("api/reimbursements/\(id)")
    }
    public func createReimbursement(_ body: CreateReimbursementReq) async throws -> IdRespDto {
        try await client.post("api/reimbursements", body: body)
    }
    public func updateReimbursement(id: Int64, _ body: CreateReimbursementReq) async throws -> OkResponse {
        try await client.put("api/reimbursements/\(id)", body: body)
    }
    public func reviewReimbursement(id: Int64, _ body: ReviewReimbursementReq) async throws -> OkResponse {
        try await client.post("api/reimbursements/\(id)/review", body: body)
    }
    public func payReimbursement(id: Int64, _ body: PayReimbursementReq) async throws -> OkResponse {
        try await client.post("api/reimbursements/\(id)/pay", body: body)
    }
    public func settlements(page: Int = 1, limit: Int = 25) async throws -> SettlementsPageDto {
        let q = [URLQueryItem(name: "page", value: String(page)), URLQueryItem(name: "limit", value: String(limit))]
        return try await client.get("api/settlements", query: q)
    }
    public func settlementDetail(id: Int64) async throws -> SettlementDetailDto {
        try await client.get("api/settlements/\(id)")
    }
    public func createSettlement(eventId: Int64, _ body: SettlementInReq) async throws -> IdRespDto {
        try await client.post("api/events/\(eventId)/settlements", body: body)
    }
    public func updateSettlement(id: Int64, _ body: SettlementInReq) async throws -> OkResponse {
        try await client.put("api/settlements/\(id)", body: body)
    }
    public func deleteSettlement(id: Int64) async throws -> OkResponse {
        try await client.delete("api/settlements/\(id)")
    }
    public func publishSettlement(id: Int64) async throws -> OkResponse {
        try await client.post("api/settlements/\(id)/publish")
    }
    public func closeSettlement(id: Int64) async throws -> OkResponse {
        try await client.post("api/settlements/\(id)/close")
    }
    public func verifyShare(id: Int64, _ body: VerifyShareReq) async throws -> OkResponse {
        try await client.post("api/shares/\(id)/verify", body: body)
    }

    // MARK: Help, Guides, Reports & Passkey Resets
    public func helpGuides(includeDrafts: Bool? = nil) async throws -> [GuideSummaryDto] {
        var q: [URLQueryItem] = []
        if let includeDrafts { q.append(URLQueryItem(name: "include_drafts", value: includeDrafts ? "true" : "false")) }
        return try await client.get("api/help/guides", query: q)
    }
    public func helpGuideDetail(key: String) async throws -> GuideDetailDto {
        let enc = key.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? key
        return try await client.get("api/help/guides/\(enc)")
    }
    public func helpGuideFeedback(id: Int64, _ body: GuideFeedbackReq) async throws -> GuideFeedbackResp {
        try await client.post("api/help/guides/\(id)/feedback", body: body)
    }
    public func helpTickets(all: Bool? = nil, status: String? = nil) async throws -> [TicketSummaryDto] {
        var q: [URLQueryItem] = []
        if let all { q.append(URLQueryItem(name: "all", value: all ? "true" : "false")) }
        if let status, !status.isEmpty { q.append(URLQueryItem(name: "status", value: status)) }
        return try await client.get("api/help", query: q)
    }
    public func helpTicketDetail(id: Int64) async throws -> TicketDetailDto {
        try await client.get("api/help/\(id)")
    }
    public func createHelpTicket(_ body: CreateTicketReq) async throws -> IdRespDto {
        try await client.post("api/help", body: body)
    }
    public func replyHelpTicket(id: Int64, _ body: TicketReplyReq) async throws -> OkResponse {
        try await client.post("api/help/\(id)/replies", body: body)
    }
    public func closeHelpTicket(id: Int64) async throws -> OkResponse {
        try await client.post("api/help/\(id)/close")
    }
    public func reopenHelpTicket(id: Int64) async throws -> OkResponse {
        try await client.post("api/help/\(id)/reopen")
    }
    public func monthlyReport(month: String? = nil, range: String? = nil) async throws -> MonthReportDto {
        var q: [URLQueryItem] = []
        if let month, !month.isEmpty { q.append(URLQueryItem(name: "month", value: month)) }
        if let range, !range.isEmpty { q.append(URLQueryItem(name: "range", value: range)) }
        return try await client.get("api/reports/monthly", query: q)
    }
    public func adminRecovery() async throws -> [RecoveryRequestDto] {
        try await client.get("api/admin/recovery")
    }
    public func approveRecovery(id: Int64) async throws -> ApproveRecoveryResDto {
        try await client.post("api/admin/recovery/\(id)/approve")
    }
    public func rejectRecovery(id: Int64) async throws -> OkResponse {
        try await client.post("api/admin/recovery/\(id)/reject")
    }
    public func issuePasskeyReset(userId: Int64) async throws -> ApproveRecoveryResDto {
        try await client.post("api/admin/users/\(userId)/passkey-reset")
    }

    // MARK: Codes, Feature Flags, Apple Auth, TOTP/Password, Erasure, Push & Staff
    public func codes() async throws -> PublicCodesResp {
        try await client.get("api/codes")
    }
    public func features() async throws -> PublicFeaturesResp {
        try await client.get("api/features")
    }
    public func appleConfig() async throws -> AppleAuthConfig {
        try await client.get("api/auth/apple/config")
    }
    public func appleNative(_ body: AppleNativeReq) async throws -> AppleNativeResp {
        try await client.post("api/auth/apple/native", body: body)
    }
    public func totpSetup() async throws -> TotpSetupResp {
        try await client.post("api/auth/totp/setup")
    }
    public func totpEnable(_ body: TotpCodeReq) async throws -> TotpEnableResp {
        try await client.post("api/auth/totp/enable", body: body)
    }
    public func totpVerify(_ body: TotpCodeReq) async throws -> OkResponse {
        try await client.post("api/auth/totp/verify", body: body)
    }
    public func totpReauth(_ body: TotpCodeReq) async throws -> OkResponse {
        try await client.post("api/auth/totp/reauth", body: body)
    }
    public func regenerateBackupCodes() async throws -> BackupCodesResp {
        try await client.post("api/auth/totp/backup-codes/regenerate")
    }
    public func setPassword(_ body: SetPasswordReq) async throws -> OkResponse {
        try await client.post("api/auth/password", body: body)
    }
    public func pushSubscriptions() async throws -> PushSubscriptionsResp {
        try await client.get("api/push/subscriptions")
    }
    public func deleteMobilePushToken(id: Int64) async throws -> OkResponse {
        try await client.delete("api/push/mobile-tokens/\(id)")
    }
    public func deletePushSubscription(id: Int64) async throws -> OkResponse {
        try await client.delete("api/push/subscriptions/\(id)")
    }
    public func sendTestPush() async throws -> PushTestResp {
        try await client.post("api/push/test")
    }
    public func requestErasure(_ body: ErasureRequestReq) async throws -> ErasureRequestResp {
        try await client.post("api/me/erasure-request", body: body)
    }
    public func thirdPartyLicenses() async throws -> [LicensePackageDto] {
        try await client.get("third-party-licenses.json")
    }
    public func eventVisitors(id: Int64) async throws -> [VisitorPassDto] {
        try await client.get("api/events/\(id)/visitors")
    }
    public func createEventVisitor(id: Int64, _ body: CreateVisitorPassReq) async throws -> CreateVisitorPassResp {
        try await client.post("api/events/\(id)/visitors", body: body)
    }
    public func reissueVisitorPass(id: Int64) async throws -> VisitorUrlResp {
        try await client.post("api/visitor-passes/\(id)/reissue")
    }
    public func revokeVisitorPass(id: Int64) async throws -> OkResponse {
        try await client.post("api/visitor-passes/\(id)/revoke")
    }
    public func createEvent(_ body: EventUpsertReq) async throws -> EventCreateResp {
        try await client.post("api/events", body: body)
    }
    public func updateEvent(id: Int64, _ body: EventUpsertReq) async throws -> OkResponse {
        try await client.put("api/events/\(id)", body: body)
    }
    public func duplicateEvent(id: Int64, _ body: EventDuplicateReq) async throws -> EventCreateResp {
        try await client.post("api/events/\(id)/duplicate", body: body)
    }
    public func adminDashboard() async throws -> AdminDashboardSummary {
        try await client.get("api/admin/dashboard")
    }
    public func trafficUnmatched24h() async throws -> Unmatched24hDto {
        try await client.get("api/admin/traffic/unmatched-24h")
    }
    public func adminRides(status: String?, page: Int, limit: Int) async throws -> AdminRidesPageDto {
        var q: [URLQueryItem] = [
            URLQueryItem(name: "page", value: String(page)),
            URLQueryItem(name: "limit", value: String(limit)),
        ]
        if let status, !status.isEmpty {
            q.append(URLQueryItem(name: "status", value: status))
        }
        return try await client.get("api/admin/rides", query: q)
    }
    public func adminLive() async throws -> AdminLiveDriversDto {
        try await client.get("api/admin/live")
    }
    public func adminDrivers() async throws -> [AdminDriverDto] {
        try await client.get("api/admin/drivers")
    }
    public func trafficPlans() async throws -> [TrafficEventPlanItemDto] {
        try await client.get("api/admin/traffic/plans")
    }
    public func eventPlan(id: Int64) async throws -> AdminPlanData {
        try await client.get("api/admin/events/\(id)/plan")
    }
    public func arrangeEventPlan(id: Int64, _ body: ArrangePlanReq) async throws -> AdminPlanArrangeResp {
        try await client.post("api/admin/events/\(id)/plan/arrange", body: body)
    }
    public func applyEventPlan(id: Int64, _ body: AdminPlanApplyReq) async throws -> OkResponse {
        try await client.post("api/admin/events/\(id)/plan/approve", body: body)
    }
    public func staffApproveRide(id: Int64) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/approve")
    }
    public func staffReturnRide(id: Int64, _ body: CancelReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/return", body: body)
    }
    public func staffReassignRide(id: Int64, _ body: StaffReassignReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/reassign", body: body)
    }
    public func staffAltTransportRide(id: Int64, _ body: CancelReq) async throws -> OkResponse {
        try await client.post("api/rides/\(id)/alt-transport", body: body)
    }
}

public extension GraceRideAPIProtocol {
    func getTheme() async throws -> ThemeConfigDto {
        ThemeConfigDto(seasonalTheme: "normal", available: nil)
    }
    func eventSignups(id: Int64) async throws -> [EventSignupDto] { [] }
    func codes() async throws -> PublicCodesResp { PublicCodesResp() }
    func features() async throws -> PublicFeaturesResp { PublicFeaturesResp() }
    func appleConfig() async throws -> AppleAuthConfig { AppleAuthConfig() }
    func appleNative(_ body: AppleNativeReq) async throws -> AppleNativeResp { AppleNativeResp() }
    func totpSetup() async throws -> TotpSetupResp { TotpSetupResp() }
    func totpEnable(_ body: TotpCodeReq) async throws -> TotpEnableResp { TotpEnableResp() }
    func totpVerify(_ body: TotpCodeReq) async throws -> OkResponse { OkResponse(ok: true) }
    func totpReauth(_ body: TotpCodeReq) async throws -> OkResponse { OkResponse(ok: true) }
    func regenerateBackupCodes() async throws -> BackupCodesResp { BackupCodesResp() }
    func setPassword(_ body: SetPasswordReq) async throws -> OkResponse { OkResponse(ok: true) }
    func pushSubscriptions() async throws -> PushSubscriptionsResp { PushSubscriptionsResp() }
    func deleteMobilePushToken(id: Int64) async throws -> OkResponse { OkResponse(ok: true) }
    func deletePushSubscription(id: Int64) async throws -> OkResponse { OkResponse(ok: true) }
    func sendTestPush() async throws -> PushTestResp { PushTestResp() }
    func requestErasure(_ body: ErasureRequestReq) async throws -> ErasureRequestResp { ErasureRequestResp() }
    func thirdPartyLicenses() async throws -> [LicensePackageDto] { [] }
    func eventVisitors(id: Int64) async throws -> [VisitorPassDto] { [] }
    func createEventVisitor(id: Int64, _ body: CreateVisitorPassReq) async throws -> CreateVisitorPassResp {
        CreateVisitorPassResp(id: 0, url: "", rideId: 0, validFrom: "", validUntil: "")
    }
    func reissueVisitorPass(id: Int64) async throws -> VisitorUrlResp { VisitorUrlResp(url: "") }
    func revokeVisitorPass(id: Int64) async throws -> OkResponse { OkResponse(ok: true) }
    func createEvent(_ body: EventUpsertReq) async throws -> EventCreateResp { EventCreateResp(id: 0) }
    func updateEvent(id: Int64, _ body: EventUpsertReq) async throws -> OkResponse { OkResponse(ok: true) }
    func duplicateEvent(id: Int64, _ body: EventDuplicateReq) async throws -> EventCreateResp { EventCreateResp(id: 0) }
    func adminDashboard() async throws -> AdminDashboardSummary { AdminDashboardSummary() }
    func trafficUnmatched24h() async throws -> Unmatched24hDto { Unmatched24hDto() }
    func adminRides(status: String?, page: Int, limit: Int) async throws -> AdminRidesPageDto { AdminRidesPageDto() }
    func adminLive() async throws -> AdminLiveDriversDto { AdminLiveDriversDto() }
    func adminDrivers() async throws -> [AdminDriverDto] { [] }
    func trafficPlans() async throws -> [TrafficEventPlanItemDto] { [] }
    func eventPlan(id: Int64) async throws -> AdminPlanData {
        AdminPlanData(
            event: PlanEventDto(id: id, title: "", startsAt: "", location: "", status: "published"),
            canApprove: false,
            visitors: [],
            rides: [],
            drivers: []
        )
    }
    func arrangeEventPlan(id: Int64, _ body: ArrangePlanReq) async throws -> AdminPlanArrangeResp { AdminPlanArrangeResp() }
    func applyEventPlan(id: Int64, _ body: AdminPlanApplyReq) async throws -> OkResponse { OkResponse(ok: true) }
    func staffApproveRide(id: Int64) async throws -> OkResponse { OkResponse(ok: true) }
    func staffReturnRide(id: Int64, _ body: CancelReq) async throws -> OkResponse { OkResponse(ok: true) }
    func staffReassignRide(id: Int64, _ body: StaffReassignReq) async throws -> OkResponse { OkResponse(ok: true) }
    func staffAltTransportRide(id: Int64, _ body: CancelReq) async throws -> OkResponse { OkResponse(ok: true) }
}

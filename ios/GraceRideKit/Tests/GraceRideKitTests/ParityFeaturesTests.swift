import XCTest
@testable import GraceRideKit

final class ParityFeaturesTests: XCTestCase {

    func testParityDtoDecodingDefaultsAndNestedFields() throws {
        let visitJSON = Data(#"{"state":"open","opens_at":"2026-12-06T08:00:00Z","name":"Alex","host":"Grace","event":{"title":"Sunday Service","starts_at":"2026-12-06T09:00:00Z","location":"Main Sanctuary"}}"#.utf8)
        let visit = try JSONDecoder().decode(VisitPreviewDto.self, from: visitJSON)
        XCTAssertEqual(visit.state, "open")
        XCTAssertEqual(visit.event.title, "Sunday Service")

        let careJSON = Data(#"{"ride_id":88,"label":"Morning pickup","rider_name":"Auntie May","booker_name":"David","status":"in_progress","pickup_at":"2026-12-06T08:30:00Z","area":{"id":1,"name":"SS2"},"destination":"Church","readiness_status":"ready","delay_minutes":0,"driver":{"name":"Uncle Tan","phone":"012-1112222"},"location":{"sharing":true,"lat":3.12,"lng":101.62,"eta":{"duration_s":420,"distance_m":3200,"eta":"08:37"}}}"#.utf8)
        let care = try JSONDecoder().decode(CareStatusDto.self, from: careJSON)
        XCTAssertEqual(care.driver?.name, "Uncle Tan")
        XCTAssertEqual(care.location.eta?.eta, "08:37")
        XCTAssertEqual(care.location.eta?.distanceM, 3200)

        let familyJSON = Data(#"{"family":{"id":9,"name":"Lim Family","owner_id":1},"members":[{"user_id":1,"name":"David","status":"active"}],"requests":[{"id":2,"user_id":2,"name":"Sarah"}],"invites":[],"incoming":{"id":4,"family_name":"Wong Home","owner_name":"Peter"}}"#.utf8)
        let fam = try JSONDecoder().decode(FamilyStateDto.self, from: familyJSON)
        XCTAssertEqual(fam.family?.name, "Lim Family")
        XCTAssertEqual(fam.members.count, 1)
        XCTAssertEqual(fam.incoming?.familyName, "Wong Home")

        let googleJSON = Data(#"{"url":"https://accounts.google.com/o/oauth2/v2/auth?state=abc","native_verifier":"v-secret-123"}"#.utf8)
        let g = try JSONDecoder().decode(GoogleStartResp.self, from: googleJSON)
        XCTAssertEqual(g.nativeVerifier, "v-secret-123")
    }

    func testRoutesFromLegacyRouteAndPermissions() {
        XCTAssertEqual(Routes.fromLegacyRoute("family"), .family)
        XCTAssertEqual(Routes.fromLegacyRoute("reimbursements"), .reimbursements)
        XCTAssertEqual(Routes.fromLegacyRoute("reimbursement/42"), .reimbursementDetail(id: 42))
        XCTAssertEqual(Routes.fromLegacyRoute("reimbursement-new?edit=7"), .reimbursementNew(editId: 7))
        XCTAssertEqual(Routes.fromLegacyRoute("settlements"), .settlements)
        XCTAssertEqual(Routes.fromLegacyRoute("settlement/9"), .settlementDetail(id: 9))
        XCTAssertEqual(Routes.fromLegacyRoute("settlement-new?event=15"), .settlementNew(eventId: 15))
        XCTAssertEqual(Routes.fromLegacyRoute("help"), .helpCenter)
        XCTAssertEqual(Routes.fromLegacyRoute("guide/first-ride"), .guideDetail(key: "first-ride"))
        XCTAssertEqual(Routes.fromLegacyRoute("ticket/19"), .ticketDetail(id: 19))
        XCTAssertEqual(Routes.fromLegacyRoute("report"), .report)
        XCTAssertEqual(Routes.fromLegacyRoute("passkey-resets"), .passkeyResets)

        let basic = Me(id: 1, name: "M", email: "m@example.org", permissions: ["rides.view", "reimbursements.view"])
        XCTAssertTrue(Routes.isPermitted(.family, me: basic))
        XCTAssertTrue(Routes.isPermitted(.reimbursements, me: basic))
        XCTAssertFalse(Routes.isPermitted(.settlements, me: basic))
        XCTAssertFalse(Routes.isPermitted(.passkeyResets, me: basic))
        XCTAssertFalse(Routes.isPermitted(.reimbursementNew(editId: nil), me: basic))

        let treasurer = Me(id: 2, name: "T", email: "t@example.org", permissions: ["settlements.create", "admin_recovery.update"])
        XCTAssertTrue(Routes.isPermitted(.settlements, me: treasurer))
        XCTAssertTrue(Routes.isPermitted(.settlementNew(eventId: nil), me: treasurer))
        XCTAssertTrue(Routes.isPermitted(.passkeyResets, me: treasurer))
        XCTAssertFalse(Routes.isPermitted(.trafficHub, me: basic))
        XCTAssertTrue(Routes.isPermitted(.licenses, me: basic))

        let trafficAdmin = Me(id: 3, name: "A", email: "a@example.org", permissions: ["admin_rides.view", "events.create"])
        XCTAssertTrue(Routes.isPermitted(.trafficHub, me: trafficAdmin))
        XCTAssertTrue(Routes.isPermitted(.eventForm(editId: nil, duplicateFromId: nil), me: trafficAdmin))
        XCTAssertEqual(Routes.fromLegacyRoute("traffic-hub"), .trafficHub)
        XCTAssertEqual(Routes.fromLegacyRoute("event-new"), .eventForm(editId: nil, duplicateFromId: nil))
        XCTAssertEqual(Routes.fromLegacyRoute("licenses"), .licenses)
    }

    @MainActor
    func testCodesFeaturesAndPhase2Dtos() throws {
        let codesJSON = Data(#"{"version":3,"etag":"v3","groups":[{"group_key":"event_kind","name_en":"Event Kind","name_zh":"活动类型"}],"items":{"event_kind":[{"group_key":"event_kind","code":"fellowship","label_en":"Fellowship","label_zh":"团契","sort_order":2,"is_active":true},{"group_key":"event_kind","code":"service","label_en":"Service","label_zh":"崇拜","sort_order":1,"is_active":true},{"group_key":"event_kind","code":"legacy","label_en":"Legacy","label_zh":"旧","sort_order":3,"is_active":false}]}}"#.utf8)
        let decodedCodes = try JSONDecoder().decode(PublicCodesResp.self, from: codesJSON)
        XCTAssertEqual(decodedCodes.version, 3)

        let featuresJSON = Data(#"{"features":{"feature.proxy_riders":false,"feature.live_gps":true},"etag":"f1"}"#.utf8)
        let decodedFeatures = try JSONDecoder().decode(PublicFeaturesResp.self, from: featuresJSON)
        XCTAssertEqual(decodedFeatures.features["feature.proxy_riders"], false)

        let container = AppContainer(secureStore: InMemorySecureStore(), uiDefaults: nil, widgetUserDefaults: nil)
        XCTAssertTrue(container.isFeatureEnabled("feature.proxy_riders"))
        container.codes = decodedCodes
        container.features = decodedFeatures.features
        XCTAssertFalse(container.isFeatureEnabled("feature.proxy_riders"))
        XCTAssertTrue(container.isFeatureEnabled("feature.live_gps"))
        let activeKinds = container.activeCodeItems("event_kind")
        XCTAssertEqual(activeKinds.map(\.code), ["service", "fellowship"])
        XCTAssertEqual(activeKinds.first?.localizedLabel(lang: "zh"), "崇拜")

        let erasure = try JSONDecoder().decode(ErasureRequestResp.self, from: Data(#"{"ok":true,"deactivated":true}"#.utf8))
        XCTAssertTrue(erasure.ok)
        XCTAssertTrue(erasure.deactivated)

        let appleCfg = try JSONDecoder().decode(AppleAuthConfig.self, from: Data(#"{"enabled":true,"client_id":"org.pjstatecm.graceride"}"#.utf8))
        XCTAssertTrue(appleCfg.enabled)
        XCTAssertEqual(appleCfg.clientId, "org.pjstatecm.graceride")
    }
}

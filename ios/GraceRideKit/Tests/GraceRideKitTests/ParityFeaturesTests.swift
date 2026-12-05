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
    }
}

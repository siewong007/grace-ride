import XCTest
@testable import GraceRideKit

final class NotifLinkRouterTests: XCTestCase {

    func testExtractsUniversalLinksAndCustomSchemeAndRejectsUntrustedHosts() {
        XCTAssertEqual(
            NotifLinkRouter.extractPathFromIntentUri("https://graceride.saliminn.my/rides/42"),
            "/rides/42"
        )
        XCTAssertEqual(
            NotifLinkRouter.extractPathFromIntentUri("graceride://open/drive"),
            "/drive"
        )
        XCTAssertEqual(
            NotifLinkRouter.extractPathFromIntentUri("https://graceride.saliminn.my/events/5/checkin?code=ABC"),
            "/events/5/checkin?code=ABC"
        )
        XCTAssertNil(NotifLinkRouter.extractPathFromIntentUri("https://evil.example.org/rides/42"))
        XCTAssertNil(NotifLinkRouter.extractPathFromIntentUri("http://graceride.saliminn.my/rides/42"))
    }

    func testInviteTokenFromEmailLinks() {
        let token = "Abcd1234EFGH5678ijkl9012MNOP3456"
        XCTAssertEqual(
            NotifLinkRouter.inviteToken(from: "https://graceride.saliminn.my/invite/\(token)"),
            token
        )
        XCTAssertEqual(
            NotifLinkRouter.inviteToken(from: "graceride://open/invite/\(token)"),
            token
        )
        XCTAssertEqual(NotifLinkRouter.inviteToken(from: "/invite/\(token)?web=1"), token)
        XCTAssertNil(NotifLinkRouter.inviteToken(from: "https://evil.example.org/invite/\(token)"))
        XCTAssertNil(NotifLinkRouter.inviteToken(from: "https://graceride.saliminn.my/invite/short"))
        XCTAssertNil(NotifLinkRouter.inviteToken(from: "https://graceride.saliminn.my/invite/abc;package=evil"))
        XCTAssertNil(NotifLinkRouter.inviteToken(from: "/rides/12"))
    }

    func testInviteAcceptOmitsUnusedFields() throws {
        let data = try JSONEncoder().encode(InviteAcceptReq(terms: true))
        let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        XCTAssertEqual(obj?["terms"] as? Bool, true)
        XCTAssertNil(obj?["name"])
        XCTAssertNil(obj?["email"])
        XCTAssertNil(obj?["phone"])
        XCTAssertNil(obj?["turnstile_token"])

        let member = try JSONEncoder().encode(InviteAcceptReq(
            name: "新人",
            email: "first-login@example.org",
            phone: "012-345 6789",
            terms: true
        ))
        let body = try JSONSerialization.jsonObject(with: member) as? [String: Any]
        XCTAssertEqual(body?["email"] as? String, "first-login@example.org")
        XCTAssertEqual(body?["terms"] as? Bool, true)
    }

    func testResolveAndResolveForEnforceRolePermissions() {
        let member = Me(
            id: 1,
            name: "Member",
            email: "member@example.org",
            permissions: ["rides.view", "rides.create", "events.view", "costs.view", "settlements.view", "reimbursements.view", "help.view", "report.view"]
        )
        let staff = Me(
            id: 2,
            name: "Staff",
            email: "staff@example.org",
            permissions: ["rides.view", "events.view", "admin_plan.view", "admin_rides.view", "settlements.update", "admin_recovery.update"]
        )

        XCTAssertEqual(NotifLinkRouter.resolveFor("/rides/12", me: member), .native(route: "ride/12"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/events/8/checkin?code=XYZ", me: member), .native(route: "event/8?code=XYZ"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/settlements/5", me: member), .native(route: "costs"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/me/family", me: member), .native(route: "family"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/reimbursements", me: member), .native(route: "reimbursements"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/reimbursements/12", me: member), .native(route: "reimbursement/12"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/help", me: member), .native(route: "help"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/help/4", me: member), .native(route: "ticket/4"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/report", me: member), .native(route: "report"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/admin/recovery", me: member), .none)
        XCTAssertEqual(NotifLinkRouter.resolveFor("/drive", me: member), .none)
        XCTAssertEqual(NotifLinkRouter.resolveFor("/admin/traffic", me: member), .none)

        XCTAssertEqual(NotifLinkRouter.resolveFor("/settlements/5", me: staff), .native(route: "settlement/5"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/admin/recovery", me: staff), .native(route: "passkey-resets"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/admin/traffic", me: staff), .web(path: "/admin/traffic"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("https://external.example/path", me: staff), .none)
        XCTAssertEqual(NotifLinkRouter.resolveFor("/api/rides/1", me: staff), .none)

        let tok = "Abcd1234EFGH5678ijkl9012"
        XCTAssertEqual(NotifLinkRouter.visitToken(from: "https://graceride.saliminn.my/visit/\(tok)"), tok)
        XCTAssertEqual(NotifLinkRouter.careToken(from: "/care/\(tok)"), tok)
        XCTAssertEqual(NotifLinkRouter.resolveFor("/visit/\(tok)", me: member), .native(route: "visit/\(tok)"))
        XCTAssertEqual(NotifLinkRouter.resolveFor("/care/\(tok)", me: member), .native(route: "care/\(tok)"))
    }

    func testNotificationQuietHoursAndPriorityFiltering() {
        let prefs = NotificationPrefsDto(
            pushOptIn: true,
            mutedCategories: ["announcement"],
            quietHoursStart: "22:00",
            quietHoursEnd: "07:00"
        )
        let urgentRide = NotificationItem(id: 1, title: "Pickup now", category: "ride", priority: "urgent")
        let normalRide = NotificationItem(id: 2, title: "Matched", category: "ride", priority: "normal")
        let mutedAnn = NotificationItem(id: 3, title: "News", category: "announcement", priority: "normal")

        XCTAssertTrue(RealtimeStreamClient.shouldSurfaceNotification(urgentRide, prefs: prefs, nowHm: "23:30"))
        XCTAssertFalse(RealtimeStreamClient.shouldSurfaceNotification(normalRide, prefs: prefs, nowHm: "23:30"))
        XCTAssertTrue(RealtimeStreamClient.shouldSurfaceNotification(normalRide, prefs: prefs, nowHm: "10:00"))
        XCTAssertFalse(RealtimeStreamClient.shouldSurfaceNotification(mutedAnn, prefs: prefs, nowHm: "10:00"))
    }
}

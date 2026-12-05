import Foundation

public enum NotifDestination: Equatable, Sendable {
    case native(route: String)
    case web(path: String)
    case none
}

public enum NotifLinkRouter {
    private static let trustedHosts: Set<String> = ["graceride.saliminn.my"]

    public static func extractRideId(_ link: String?) -> Int64? {
        guard let raw = link?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
            return nil
        }
        let clean = raw.components(separatedBy: "?").first?.components(separatedBy: "#").first ?? raw
        guard clean.hasPrefix("/rides/") else { return nil }
        let suffix = String(clean.dropFirst("/rides/".count))
        guard !suffix.isEmpty, suffix.allSatisfy(\.isNumber) else { return nil }
        return Int64(suffix)
    }

    /// Converts verified HTTPS Universal Links (`https://graceride.saliminn.my/rides/12`) and
    /// internal shortcut URIs (`graceride://open/drive`) into a normalized internal path
    /// suitable for `resolve`, rejecting untrusted external hosts.
    public static func extractPathFromIntentUri(_ uriString: String?, extraTrustedHosts: Set<String> = []) -> String? {
        guard let raw = uriString?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty,
              let url = URL(string: raw),
              let scheme = url.scheme?.lowercased(),
              let host = url.host?.lowercased() else {
            return nil
        }
        let path = url.path.isEmpty ? "/" : url.path
        let query = url.query.map { $0.isEmpty ? "" : "?\($0)" } ?? ""
        let candidate = path + query
        guard Routes.sanitizeCleanPath(candidate) != nil else {
            return nil
        }
        if scheme == "graceride" && host == "open" {
            return candidate
        }
        if scheme == "https" && (trustedHosts.contains(host) || extraTrustedHosts.contains(host)) {
            return candidate
        }
        return nil
    }

    /// Invite token from an internal path or a trusted https / custom-scheme URL.
    /// The token is not consumed until the person accepts.
    public static func inviteToken(from link: String?) -> String? {
        guard let raw = link?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
            return nil
        }
        let path: String
        if raw.hasPrefix("/") {
            guard let clean = Routes.sanitizeCleanPath(raw) else { return nil }
            path = clean
        } else if let extracted = extractPathFromIntentUri(raw),
                  let clean = Routes.sanitizeCleanPath(extracted) {
            path = clean
        } else {
            return nil
        }
        let prefix = "/invite/"
        guard path.hasPrefix(prefix) else { return nil }
        let token = String(path.dropFirst(prefix.count))
        guard (16...128).contains(token.count), isInviteToken(token) else { return nil }
        return token
    }

    private static func isInviteToken(_ token: String) -> Bool {
        token.unicodeScalars.allSatisfy { scalar in
            (scalar >= "0" && scalar <= "9")
                || (scalar >= "A" && scalar <= "Z")
                || (scalar >= "a" && scalar <= "z")
        }
    }

    public static func visitToken(from link: String?) -> String? {
        tokenFromPrefix("/visit/", link: link)
    }

    public static func careToken(from link: String?) -> String? {
        tokenFromPrefix("/care/", link: link)
    }

    private static func tokenFromPrefix(_ prefix: String, link: String?) -> String? {
        guard let raw = link?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
            return nil
        }
        let path: String
        if raw.hasPrefix("/") {
            guard let clean = Routes.sanitizeCleanPath(raw) else { return nil }
            path = clean
        } else if let extracted = extractPathFromIntentUri(raw),
                  let clean = Routes.sanitizeCleanPath(extracted) {
            path = clean
        } else {
            return nil
        }
        guard path.hasPrefix(prefix) else { return nil }
        let token = String(path.dropFirst(prefix.count))
        guard !token.isEmpty, !token.contains("/"), token.count <= 128 else { return nil }
        return token
    }

    public static func resolve(_ link: String?) -> NotifDestination {
        guard let raw = link?.trimmingCharacters(in: .whitespacesAndNewlines),
              let clean = Routes.sanitizeCleanPath(raw) else {
            return .none
        }

        let queryAndFrag = raw.contains("?") ? String(raw.split(separator: "?", maxSplits: 1)[1]) : ""
        let query = queryAndFrag.components(separatedBy: "#").first ?? ""
        let params = Routes.parseQuery(query)

        if let rideId = extractRideId(clean) {
            return .native(route: Routes.rideDetail(id: rideId))
        }

        if let checkinId = matchSingleId(clean, pattern: #"^/events/(\d+)/checkin$"#) {
            let code = params["code"]?.trimmingCharacters(in: .whitespacesAndNewlines)
            return .native(route: Routes.eventDetail(id: checkinId, checkinCode: (code?.isEmpty == false) ? code : nil))
        }

        if let eventId = matchSingleId(clean, pattern: #"^/events/(\d+)$"#) {
            return .native(route: Routes.eventDetail(id: eventId))
        }
        if let token = visitToken(from: clean) {
            return .native(route: "visit/\(token)")
        }
        if let token = careToken(from: clean) {
            return .native(route: "care/\(token)")
        }
        if let sid = matchSingleId(clean, pattern: #"^/settlements/(\d+)$"#) {
            return .native(route: "settlement/\(sid)")
        }
        if let eid = matchSingleId(clean, pattern: #"^/events/(\d+)/settle$"#) {
            return .native(route: "settlement-new?event=\(eid)")
        }
        if let rid = matchSingleId(clean, pattern: #"^/reimbursements/(\d+)$"#) {
            return .native(route: "reimbursement/\(rid)")
        }
        if let tid = matchSingleId(clean, pattern: #"^/help/(\d+)$"#) {
            return .native(route: "ticket/\(tid)")
        }
        if let gKey = matchFirstCapture(clean, pattern: #"^/help/guides/([^/]+)$"#), gKey != "new" {
            return .native(route: "guide/\(gKey)")
        }

        switch clean {
        case "/": return .native(route: "home")
        case "/rides": return .native(route: "rides")
        case "/ride-new", "/rides/new":
            return .native(route: Routes.rideNew(
                eventId: params["event"].flatMap(Int64.init),
                proxy: params["proxy"] == "1" || params["proxy"]?.lowercased() == "true"
            ))
        case "/events": return .native(route: "events")
        case "/costs": return .native(route: "costs")
        case "/history": return .native(route: "history")
        case "/me", "/profile": return .native(route: "profile")
        case "/me/family", "/family": return .native(route: "family")
        case "/reimbursements": return .native(route: "reimbursements")
        case "/reimbursements/new":
            return .native(route: params["edit"].flatMap(Int64.init).map { "reimbursement-new?edit=\($0)" } ?? "reimbursement-new")
        case "/settlements": return .native(route: "settlements")
        case "/help": return .native(route: "help")
        case "/report": return .native(route: "report")
        case "/admin/recovery", "/admin/passkey-resets": return .native(route: "passkey-resets")
        case "/notifications": return .native(route: "notifications")
        case "/drive": return .native(route: "drive-hub")
        case "/driver": return .native(route: "driver-settings")
        default: return .web(path: raw)
        }
    }

    public static func resolveFor(_ link: String?, me: Me) -> NotifDestination {
        switch resolve(link) {
        case .native(let route):
            if route == "settlements" || route.hasPrefix("settlement/"),
               !Routes.canManageSettlements(me), me.can("costs") {
                return .native(route: "costs")
            }
            return Routes.isLegacyRoutePermitted(route, me: me) ? .native(route: route) : .none
        case .web(let path):
            return Routes.isWebPathPermitted(path, me: me) ? .web(path: path) : .none
        case .none:
            return .none
        }
    }

    private static func matchSingleId(_ text: String, pattern: String) -> Int64? {
        matchFirstCapture(text, pattern: pattern).flatMap(Int64.init)
    }

    private static func matchFirstCapture(_ text: String, pattern: String) -> String? {
        guard let regex = try? NSRegularExpression(pattern: pattern),
              let match = regex.firstMatch(in: text, range: NSRange(text.startIndex..<text.endIndex, in: text)),
              match.numberOfRanges >= 2,
              let range = Range(match.range(at: 1), in: text) else {
            return nil
        }
        return String(text[range])
    }
}

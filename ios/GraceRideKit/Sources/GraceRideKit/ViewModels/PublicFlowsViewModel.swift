import Foundation
import Observation

@MainActor
@Observable
public final class VisitViewModel {
    private let container: AppContainer
    public let token: String

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var preview: VisitPreviewDto?
    public private(set) var claimedRide: VisitRideDto?
    public private(set) var location: RideLocationDto?
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer, token: String) {
        self.container = container
        self.token = token
    }

    public func load() async {
        loading = preview == nil && claimedRide == nil
        error = nil
        defer { loading = false }
        do {
            let p = try await container.publicFlows.visitPreview(token: token)
            preview = p
            if p.state == "claimed" || p.state == "mine" {
                await refreshClaimed()
            }
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func claim(turnstileToken: String? = nil) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            _ = try await container.publicFlows.visitClaim(token: token, turnstileToken: turnstileToken)
            await refreshClaimed()
            await load()
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func refreshClaimed() async {
        do {
            let me = try await container.publicFlows.visitMe()
            claimedRide = me
            location = try? await container.publicFlows.visitLocation()
        } catch {
            // Visitor may not yet have claimed a pass in this cookie session.
        }
    }

    public func setReadiness(status: String, notes: String? = nil) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            _ = try await container.publicFlows.visitReadiness(status: status, notes: notes)
            await refreshClaimed()
            message = "visit_readiness_updated"
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func clearBanner() {
        error = nil
        message = nil
    }
}

@MainActor
@Observable
public final class CarePassViewModel {
    private let container: AppContainer
    public let token: String

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var status: CareStatusDto?
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer, token: String) {
        self.container = container
        self.token = token
    }

    public func load() async {
        loading = status == nil
        error = nil
        defer { loading = false }
        do {
            status = try await container.publicFlows.careStatus(token: token)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func setReadiness(status nextStatus: String, notes: String? = nil) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            _ = try await container.publicFlows.careReadiness(token: token, status: nextStatus, notes: notes)
            await load()
            message = "care_readiness_updated"
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func clearBanner() {
        error = nil
        message = nil
    }
}

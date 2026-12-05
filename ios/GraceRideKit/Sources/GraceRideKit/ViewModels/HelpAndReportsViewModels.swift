import Foundation
import Observation

@MainActor
@Observable
public final class HelpCenterViewModel {
    private let container: AppContainer

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var guides: [GuideSummaryDto] = []
    public private(set) var tickets: [TicketSummaryDto] = []
    public private(set) var selectedGuide: GuideDetailDto?
    public private(set) var selectedTicket: TicketDetailDto?
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer) {
        self.container = container
    }

    public func loadAll(staffAll: Bool = false) async {
        loading = guides.isEmpty && tickets.isEmpty
        error = nil
        defer { loading = false }
        do {
            async let g = container.helpAndReports.guides()
            async let t = container.helpAndReports.tickets(all: staffAll ? true : nil)
            (guides, tickets) = try await (g, t)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func loadGuide(key: String) async {
        loading = selectedGuide?.slug != key
        error = nil
        defer { loading = false }
        do {
            selectedGuide = try await container.helpAndReports.guideDetail(key: key)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func sendGuideFeedback(id: Int64, helpful: Bool, key: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        do {
            _ = try await container.helpAndReports.guideFeedback(id: id, helpful: helpful)
            await loadGuide(key: key)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func loadTicket(id: Int64) async {
        loading = selectedTicket?.id != id
        error = nil
        defer { loading = false }
        do {
            selectedTicket = try await container.helpAndReports.ticketDetail(id: id)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func createTicket(subject: String, body: String, rideId: Int64? = nil) async -> Int64? {
        guard !busy else { return nil }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            let res = try await container.helpAndReports.createTicket(
                subject: subject.trimmingCharacters(in: .whitespacesAndNewlines),
                body: body.trimmingCharacters(in: .whitespacesAndNewlines),
                rideId: rideId
            )
            tickets = (try? await container.helpAndReports.tickets()) ?? tickets
            message = "help_ticket_created"
            return res.id
        } catch let e as ApiException {
            error = e.message
            return nil
        } catch {
            self.error = error.localizedDescription
            return nil
        }
    }

    public func replyTicket(id: Int64, body: String) async -> Bool {
        let clean = body.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, !busy else { return false }
        busy = true
        error = nil
        defer { busy = false }
        do {
            _ = try await container.helpAndReports.replyTicket(id: id, body: clean)
            await loadTicket(id: id)
            return true
        } catch let e as ApiException {
            error = e.message
            return false
        } catch {
            self.error = error.localizedDescription
            return false
        }
    }

    public func setTicketClosed(id: Int64, closed: Bool) async {
        guard !busy else { return }
        busy = true
        error = nil
        defer { busy = false }
        do {
            _ = closed
                ? try await container.helpAndReports.closeTicket(id: id)
                : try await container.helpAndReports.reopenTicket(id: id)
            await loadTicket(id: id)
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
public final class MonthlyReportViewModel {
    private let container: AppContainer

    public private(set) var loading: Bool = true
    public private(set) var report: MonthReportDto?
    public var month: String?
    public var range: String = "monthly"
    public private(set) var error: String?

    public init(container: AppContainer) {
        self.container = container
    }

    public func load() async {
        loading = report == nil
        error = nil
        defer { loading = false }
        do {
            report = try await container.helpAndReports.monthlyReport(month: month, range: range)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }
}

@MainActor
@Observable
public final class PasskeyResetsViewModel {
    private let container: AppContainer

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var requests: [RecoveryRequestDto] = []
    public private(set) var issuedLinkURL: String?
    public private(set) var awaitingSecond: Bool = false
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer) {
        self.container = container
    }

    public func load() async {
        loading = requests.isEmpty
        error = nil
        defer { loading = false }
        do {
            requests = try await container.recovery.list()
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func approve(id: Int64) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            let res = try await container.recovery.approve(id: id)
            issuedLinkURL = res.url
            awaitingSecond = res.awaitingSecond
            requests = try await container.recovery.list()
            message = res.awaitingSecond ? "recovery_awaiting_second" : "recovery_approved"
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func reject(id: Int64) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            _ = try await container.recovery.reject(id: id)
            requests = try await container.recovery.list()
            message = "recovery_rejected"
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

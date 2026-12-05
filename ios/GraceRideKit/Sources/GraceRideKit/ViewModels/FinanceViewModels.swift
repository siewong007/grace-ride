import Foundation
import Observation

@MainActor
@Observable
public final class ReimbursementsViewModel {
    private let container: AppContainer

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var page: ReimbursementsPageDto = ReimbursementsPageDto()
    public private(set) var detail: ReimbursementDto?
    public var scope: String = "mine"
    public var statusFilter: String?
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer) {
        self.container = container
    }

    public func loadList() async {
        loading = page.items.isEmpty
        error = nil
        defer { loading = false }
        do {
            page = try await container.finance.reimbursements(scope: scope, status: statusFilter)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func loadDetail(id: Int64) async {
        loading = detail?.id != id
        error = nil
        defer { loading = false }
        do {
            detail = try await container.finance.reimbursementDetail(id: id)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func submit(
        rideId: Int64?,
        eventId: Int64?,
        amountCents: Int64,
        description: String,
        receiptFileId: Int64?,
        payeeName: String,
        payeePhone: String,
        kind: String = "grab",
        editId: Int64? = nil
    ) async -> Int64? {
        guard !busy else { return nil }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        let req = CreateReimbursementReq(
            rideId: rideId,
            eventId: eventId,
            amountCents: amountCents,
            description: description.trimmingCharacters(in: .whitespacesAndNewlines),
            receiptFileId: receiptFileId,
            payeeName: payeeName.trimmingCharacters(in: .whitespacesAndNewlines),
            payeePhone: payeePhone.trimmingCharacters(in: .whitespacesAndNewlines),
            kind: kind
        )
        do {
            if let editId {
                _ = try await container.finance.updateReimbursement(id: editId, req)
                message = "reimb_updated"
                return editId
            } else {
                let res = try await container.finance.createReimbursement(req)
                message = "reimb_submitted"
                return res.id
            }
        } catch let e as ApiException {
            error = e.message
            return nil
        } catch {
            self.error = error.localizedDescription
            return nil
        }
    }

    public func uploadReceipt(data: Data, filename: String, mime: String) async -> Int64? {
        guard !busy else { return nil }
        busy = true
        error = nil
        defer { busy = false }
        do {
            let ref = try await container.shares.upload(data: data, filename: filename, mime: mime)
            return ref.id
        } catch let e as ApiException {
            error = e.message
            return nil
        } catch {
            self.error = error.localizedDescription
            return nil
        }
    }

    public func review(id: Int64, action: String, note: String?) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            _ = try await container.finance.reviewReimbursement(id: id, action: action, note: note)
            await loadDetail(id: id)
            message = "reimb_reviewed"
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func markPaid(id: Int64, payeeVerified: Bool, paidRef: String) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            _ = try await container.finance.payReimbursement(
                id: id,
                payeeVerified: payeeVerified,
                paidRef: paidRef.trimmingCharacters(in: .whitespacesAndNewlines)
            )
            await loadDetail(id: id)
            message = "reimb_paid_msg"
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
public final class SettlementsViewModel {
    private let container: AppContainer

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var items: [SettlementSummaryDto] = []
    public private(set) var detail: SettlementDetailDto?
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer) {
        self.container = container
    }

    public func loadList() async {
        loading = items.isEmpty
        error = nil
        defer { loading = false }
        do {
            items = try await container.finance.settlements().items
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func loadDetail(id: Int64) async {
        loading = detail?.id != id
        error = nil
        defer { loading = false }
        do {
            detail = try await container.finance.settlementDetail(id: id)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func publish(id: Int64) async {
        await runDetailAction(id: id, messageKey: "settlement_published") {
            _ = try await container.finance.publishSettlement(id: id)
        }
    }

    public func close(id: Int64) async {
        await runDetailAction(id: id, messageKey: "settlement_closed") {
            _ = try await container.finance.closeSettlement(id: id)
        }
    }

    public func verifyShare(settlementId: Int64, shareId: Int64, action: String, note: String? = nil) async {
        await runDetailAction(id: settlementId, messageKey: "settlement_share_updated") {
            _ = try await container.finance.verifyShare(shareId: shareId, action: action, note: note)
        }
    }

    public func createSettlement(
        eventId: Int64,
        title: String,
        items: [SettlementItemInReq],
        subsidyCents: Int64?,
        splitMode: String,
        participants: [SettlementParticipantInReq],
        payeeName: String,
        payeeAccount: String
    ) async -> Int64? {
        guard !busy else { return nil }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            let res = try await container.finance.createSettlement(
                eventId: eventId,
                SettlementInReq(
                    title: title,
                    items: items,
                    subsidyCents: subsidyCents,
                    splitMode: splitMode,
                    participants: participants,
                    payeeName: payeeName,
                    payeeAccount: payeeAccount
                )
            )
            message = "settlement_created"
            return res.id
        } catch let e as ApiException {
            error = e.message
            return nil
        } catch {
            self.error = error.localizedDescription
            return nil
        }
    }

    private func runDetailAction(id: Int64, messageKey: String, _ block: () async throws -> Void) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            try await block()
            await loadDetail(id: id)
            message = messageKey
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

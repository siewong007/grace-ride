import Foundation
import Observation

@MainActor
@Observable
public final class FamilyViewModel {
    private let container: AppContainer

    public private(set) var loading: Bool = true
    public private(set) var busy: Bool = false
    public private(set) var state: FamilyStateDto = FamilyStateDto()
    public private(set) var lastInviteURL: String?
    public private(set) var error: String?
    public private(set) var message: String?

    public init(container: AppContainer) {
        self.container = container
    }

    public func load() async {
        loading = state.family == nil && state.incoming == nil
        error = nil
        defer { loading = false }
        do {
            state = try await container.family.fetch()
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func runMutation(_ key: String, _ work: () async throws -> Void) async {
        guard !busy else { return }
        busy = true
        error = nil
        message = nil
        defer { busy = false }
        do {
            try await work()
            state = try await container.family.fetch()
            message = key
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func createFamily(name: String) async {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        await runMutation("family_created") {
            _ = try await container.family.create(name: clean)
        }
    }

    public func renameFamily(name: String) async {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        await runMutation("family_renamed") {
            _ = try await container.family.rename(name: clean)
        }
    }

    public func addPerson(phone: String) async {
        let clean = phone.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        await runMutation("family_person_added") {
            let res = try await container.family.addPerson(phone: clean)
            lastInviteURL = res.url
        }
    }

    public func removeMember(userId: Int64) async {
        await runMutation("family_member_removed") {
            _ = try await container.family.removeMember(userId: userId)
        }
    }

    public func cancelRequest(id: Int64) async {
        await runMutation("family_request_cancelled") {
            _ = try await container.family.cancelRequest(id: id)
        }
    }

    public func acceptIncoming(id: Int64) async {
        await runMutation("family_joined") {
            _ = try await container.family.acceptRequest(id: id)
        }
    }

    public func declineIncoming(id: Int64) async {
        await runMutation("family_declined") {
            _ = try await container.family.declineRequest(id: id)
        }
    }

    public func revokeInvite(id: Int64) async {
        await runMutation("family_invite_revoked") {
            _ = try await container.family.revokeInvite(id: id)
        }
    }

    public func leaveFamily() async {
        await runMutation("family_left") {
            _ = try await container.family.leave()
        }
    }

    public func deleteFamily() async {
        await runMutation("family_deleted") {
            _ = try await container.family.delete()
        }
    }

    public func clearBanner() {
        error = nil
        message = nil
    }
}

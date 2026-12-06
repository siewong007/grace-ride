import Foundation
import Observation

@MainActor
@Observable
public final class TripChatViewModel {
    private let container: AppContainer
    public let rideId: Int64
    private let realtimeTask = ManagedTask()
    private var sheetVisible: Bool = false

    public private(set) var loading: Bool = true
    public private(set) var sending: Bool = false
    public private(set) var open: Bool = true
    public private(set) var canPost: Bool = true
    public private(set) var members: [String] = []
    public private(set) var reactionsAllowed: [String] = ["👍", "❤️", "😂", "😮", "😢", "🙏"]
    public private(set) var messages: [ChatMessageDto] = []
    public private(set) var unreadCount: Int = 0
    public private(set) var error: String?

    private var readCursorKey: String { "chat_last_read_\(rideId)" }

    public init(container: AppContainer, rideId: Int64, startObservers: Bool = true) {
        self.container = container
        self.rideId = rideId
        if startObservers {
            realtimeTask.replace(Task { [weak self] in
                let stream = container.realtimeStream.events()
                for await ev in stream {
                    guard let self else { break }
                    if ev == .chat || ev == .resume {
                        await self.load(silent: true)
                    }
                }
            })
        }
    }

    public func setSheetVisible(_ visible: Bool) async {
        let becameVisible = !sheetVisible && visible
        sheetVisible = visible
        if becameVisible {
            await load(silent: !messages.isEmpty)
            if let maxId = messages.last?.id, maxId > 0 {
                markUpToRead(maxId)
                _ = try? await container.rides.markChatRead(id: rideId, upTo: maxId)
            }
        }
    }

    private func currentReadCursor() -> Int64 {
        guard let raw = container.secureStore.getString(readCursorKey) else { return 0 }
        return Int64(raw) ?? 0
    }

    private func markUpToRead(_ maxId: Int64) {
        let prev = currentReadCursor()
        if maxId > prev {
            container.secureStore.putString(readCursorKey, String(maxId))
        }
        unreadCount = 0
    }

    public func load(silent: Bool = false) async {
        if !silent && messages.isEmpty {
            loading = true
            error = nil
        }
        do {
            let thread = try await container.rides.rideMessages(id: rideId)
            loading = false
            open = thread.open
            canPost = thread.canPost
            members = thread.members
            if !thread.reactionsAllowed.isEmpty {
                reactionsAllowed = thread.reactionsAllowed
            }
            messages = thread.messages
            error = nil
            if sheetVisible {
                if let maxId = thread.messages.last?.id, maxId > 0 {
                    markUpToRead(maxId)
                    _ = try? await container.rides.markChatRead(id: rideId, upTo: maxId)
                } else {
                    unreadCount = 0
                }
            } else {
                let cursor = currentReadCursor()
                unreadCount = thread.messages.filter { !$0.mine && $0.id > cursor }.count
            }
        } catch let e as ApiException {
            loading = false
            error = e.message
        } catch {
            loading = false
            self.error = error.localizedDescription
        }
    }

    public func send(_ body: String) async -> Bool {
        let clean = body.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, !sending else { return false }
        sending = true
        error = nil
        defer { sending = false }
        do {
            _ = try await container.rides.postMessage(id: rideId, body: String(clean.prefix(1000)))
            await load(silent: true)
            return true
        } catch let e as ApiException {
            error = e.message
            return false
        } catch {
            self.error = error.localizedDescription
            return false
        }
    }

    public func react(messageId: Int64, emoji: String) async {
        do {
            _ = try await container.rides.reactMessage(id: rideId, messageId: messageId, emoji: emoji)
            await load(silent: true)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }
}

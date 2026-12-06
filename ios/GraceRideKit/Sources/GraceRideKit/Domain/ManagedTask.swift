import Foundation

/// Thread-safe handle for a cancellable `Task<Void, Never>` owned by a `@MainActor`
/// observable store, cancelling cleanly in `deinit` without `nonisolated(unsafe)`.
public final class ManagedTask: @unchecked Sendable {
    private let lock = NSLock()
    private var task: Task<Void, Never>?

    public init() {}

    public func replace(_ next: Task<Void, Never>?) {
        let prev = lock.withLock { () -> Task<Void, Never>? in
            let old = task
            task = next
            return old
        }
        prev?.cancel()
    }

    public func cancel() {
        replace(nil)
    }

    deinit {
        cancel()
    }
}

#if os(iOS)
import AuthenticationServices
import GraceRideKit
import UIKit

public struct GoogleNativeCallbackResult: Equatable, Sendable {
    public let exchange: String?
    public let error: String?

    public init(exchange: String?, error: String?) {
        self.exchange = exchange
        self.error = error
    }
}

@MainActor
public final class GoogleAuthManager: NSObject, ASWebAuthenticationPresentationContextProviding {
    private var activeSession: ASWebAuthenticationSession?

    public func authenticate(urlString: String) async throws -> GoogleNativeCallbackResult {
        guard let url = URL(string: urlString),
              let scheme = url.scheme?.lowercased(),
              scheme == "https" || scheme == "http" else {
            throw PasskeyFlowError.failed("Invalid Google sign-in URL")
        }

        return try await withCheckedThrowingContinuation { continuation in
            let session = ASWebAuthenticationSession(
                url: url,
                callbackURLScheme: "graceride"
            ) { [weak self] callbackURL, error in
                Task { @MainActor in
                    self?.activeSession = nil
                    if let error {
                        if let authErr = error as? ASWebAuthenticationSessionError,
                           authErr.code == .canceledLogin {
                            continuation.resume(throwing: PasskeyFlowError.cancelled)
                        } else {
                            continuation.resume(throwing: PasskeyFlowError.failed(error.localizedDescription))
                        }
                        return
                    }
                    guard let callbackURL,
                          let comps = URLComponents(url: callbackURL, resolvingAgainstBaseURL: false) else {
                        continuation.resume(throwing: PasskeyFlowError.failed("Missing Google callback"))
                        return
                    }
                    let items = comps.queryItems ?? []
                    let exchange = items.first(where: { $0.name == "exchange" })?.value?
                        .trimmingCharacters(in: .whitespacesAndNewlines)
                    let googleError = items.first(where: { $0.name == "google_error" })?.value?
                        .trimmingCharacters(in: .whitespacesAndNewlines)
                    continuation.resume(returning: GoogleNativeCallbackResult(
                        exchange: exchange?.isEmpty == false ? exchange : nil,
                        error: googleError?.isEmpty == false ? googleError : nil
                    ))
                }
            }
            session.presentationContextProvider = self
            session.prefersEphemeralWebBrowserSession = false
            self.activeSession = session
            if !session.start() {
                self.activeSession = nil
                continuation.resume(throwing: PasskeyFlowError.failed("Unable to start browser session"))
            }
        }
    }

    public func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        if let keyWindow = scenes.flatMap(\.windows).first(where: \.isKeyWindow) {
            return keyWindow
        }
        if let firstWindow = scenes.flatMap(\.windows).first {
            return firstWindow
        }
        return ASPresentationAnchor()
    }
}
#endif

import Foundation
import Observation

@MainActor
@Observable
public final class LoginViewModel {
    private let container: AppContainer

    public var email: String = ""
    public var passwordMode: Bool = false
    public var password: String = ""
    public var totpCode: String = ""
    public var needsTotp: Bool = false
    public var signingIn: Bool = false
    public var error: String?
    public var errorKey: String?
    public var noPasskeyHint: Bool = false
    public var devUsers: [DevUser] = []
    public var serverUrl: String
    public let devAvailable: Bool
    public var turnstileEnabled: Bool = false
    public var turnstileSiteKey: String?
    public var turnstilePrompted: Bool = false
    public var turnstileAction: String = "passkey_login"

    public init(container: AppContainer, devAvailable: Bool? = nil) {
        self.container = container
        self.serverUrl = container.baseURLString
        self.devAvailable = devAvailable ?? container.debugMode
        if let savedEmail = container.secureStore.getString("last_email"), !savedEmail.isEmpty {
            self.email = savedEmail
        }
        if self.devAvailable {
            Task { await loadDevUsers() }
        }
    }

    public func loadTurnstileConfig() async {
        do {
            let cfg = try await container.auth.turnstileConfig()
            let validKey = cfg.siteKey.flatMap { key -> String? in
                key.range(of: #"^[A-Za-z0-9_-]+$"#, options: .regularExpression) != nil ? key : nil
            }
            turnstileEnabled = cfg.enabled && validKey != nil
            turnstileSiteKey = validKey
            turnstilePrompted = false
        } catch {
            turnstileEnabled = false
            turnstileSiteKey = nil
            turnstilePrompted = false
        }
    }

    public func setEmail(_ value: String) {
        email = value
        error = nil
        errorKey = nil
    }

    public func setPassword(_ value: String) {
        password = value
        error = nil
        errorKey = nil
    }

    public func setTotpCode(_ value: String) {
        totpCode = value
        error = nil
        errorKey = nil
    }

    public func showPasswordForm() {
        passwordMode = true
        error = nil
        errorKey = nil
        noPasskeyHint = false
    }

    public func showPasskeyForm() {
        passwordMode = false
        password = ""
        totpCode = ""
        needsTotp = false
        error = nil
        errorKey = nil
        noPasskeyHint = false
    }

    public func loadDevUsers() async {
        do {
            devUsers = try await container.auth.devUsers()
            error = nil
            errorKey = nil
        } catch {
            devUsers = []
        }
    }

    public func applyServer(_ url: String) async {
        do {
            try container.setBaseUrl(url)
            serverUrl = container.baseURLString
            error = nil
            errorKey = nil
            await loadTurnstileConfig()
            await loadDevUsers()
        } catch {
            self.error = nil
            self.errorKey = "login_invalid_server"
        }
    }

    public func clearError() {
        error = nil
        errorKey = nil
        noPasskeyHint = false
    }

    public func dismissTurnstile() {
        turnstilePrompted = false
    }

    public func validateAndStartPasskey(
        turnstileToken: String? = nil,
        performPasskeyAssertion: (_ start: PasskeyStart) async throws -> JSONValue
    ) async {
        if signingIn { return }
        let cleanEmail = email.trimmingCharacters(in: .whitespacesAndNewlines)
        if cleanEmail.isEmpty || !cleanEmail.contains("@") {
            error = nil
            errorKey = "login_email_required"
            noPasskeyHint = false
            return
        }
        if turnstileEnabled && (turnstileToken?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true) {
            error = nil
            errorKey = nil
            noPasskeyHint = false
            turnstileAction = "passkey_login"
            turnstilePrompted = true
            return
        }
        signingIn = true
        error = nil
        errorKey = nil
        noPasskeyHint = false
        turnstilePrompted = false

        defer { signingIn = false }
        do {
            let start = try await container.auth.passkeyLoginStart(email: cleanEmail, turnstileToken: turnstileToken)
            let credential = try await performPasskeyAssertion(start)
            try await container.auth.passkeyLoginFinish(challengeId: start.challengeId, credential: credential)
            container.secureStore.putString("last_email", cleanEmail)
            container.realtimeStream.onAuthChanged()
        } catch let e as PasskeyFlowError {
            switch e {
            case .noCredential:
                noPasskeyHint = true
            case .cancelled:
                break
            case .failed(let msg):
                error = msg
            }
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func signInWithPassword(turnstileToken: String? = nil) async {
        if signingIn { return }
        let cleanEmail = email.trimmingCharacters(in: .whitespacesAndNewlines)
        if cleanEmail.isEmpty || !cleanEmail.contains("@") {
            error = nil
            errorKey = "login_email_required"
            return
        }
        if password.isEmpty {
            error = nil
            errorKey = "login_password_required"
            return
        }
        let cleanCode = totpCode.trimmingCharacters(in: .whitespacesAndNewlines)
        if needsTotp && cleanCode.isEmpty {
            error = nil
            errorKey = "login_totp_required"
            return
        }
        if turnstileEnabled && (turnstileToken?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true) {
            error = nil
            errorKey = nil
            turnstileAction = "password_login"
            turnstilePrompted = true
            return
        }
        signingIn = true
        error = nil
        errorKey = nil
        turnstilePrompted = false
        defer { signingIn = false }
        do {
            try await container.auth.passwordLogin(
                email: cleanEmail,
                password: password,
                code: cleanCode.isEmpty ? nil : cleanCode,
                turnstileToken: turnstileToken
            )
            container.secureStore.putString("last_email", cleanEmail)
            password = ""
            totpCode = ""
            container.realtimeStream.onAuthChanged()
        } catch let e as ApiException {
            if e.code == "TOTP_REQUIRED" {
                needsTotp = true
                error = e.message
            } else if e.code == "TURNSTILE_REQUIRED" {
                await loadTurnstileConfig()
                if turnstileEnabled {
                    turnstileAction = "password_login"
                    turnstilePrompted = true
                } else {
                    error = e.message
                }
            } else {
                error = e.message
            }
        } catch {
            self.error = error.localizedDescription
        }
    }

    public func devLogin(email: String) async {
        if signingIn { return }
        signingIn = true
        error = nil
        errorKey = nil
        defer { signingIn = false }
        do {
            try await container.auth.devLogin(email: email)
            container.secureStore.putString("last_email", email.trimmingCharacters(in: .whitespacesAndNewlines))
            container.realtimeStream.onAuthChanged()
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }
}

public enum PasskeyFlowError: Error, Equatable, Sendable {
    case cancelled
    case noCredential
    case failed(String)
}

import AuthenticationServices
import GraceRideKit
import SwiftUI
import UIKit

public struct LoginScreen: View {
    @Bindable public var container: AppContainer
    @State private var vm: LoginViewModel
    @State private var passkeyManager = PasskeyAuthManager()
    @State private var googleAuthManager = GoogleAuthManager()
    @State private var showServerConfig = false
    @State private var serverInput: String = ""
    @State private var showPassword = false

    public init(container: AppContainer) {
        self.container = container
        self._vm = State(initialValue: LoginViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        NavigationStack {
            ScrollView {
                VStack(spacing: 20) {
                    HStack {
                        Spacer()
                        Picker("", selection: $container.lang) {
                            Text("EN").tag("en")
                            Text("中文").tag("zh")
                        }
                        .pickerStyle(.segmented)
                        .frame(width: 120)
                    }

                    VStack(spacing: 12) {
                        GraceRideBrandMark(size: 76, animated: true)
                        GraceRideWordmark(lang: lang, subtitle: L10n.tr("login_subtitle", lang: lang))
                    }
                    .padding(.top, 8)

                    VStack(alignment: .leading, spacing: 14) {
                        Text(L10n.tr("login_title", lang: lang))
                            .font(GrTypography.titleMedium)
                            .foregroundStyle(GrColors.text)

                        VStack(alignment: .leading, spacing: 6) {
                            Text(L10n.tr("login_email", lang: lang))
                                .font(GrTypography.label)
                                .foregroundStyle(GrColors.text)
                            TextField("name@church.org", text: Binding(
                                get: { vm.email },
                                set: { vm.setEmail($0) }
                            ))
                            .accessibilityIdentifier("login_email_field")
                            .keyboardType(.emailAddress)
                            .textContentType(.username)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .padding(12)
                            .background(GrColors.surface2)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .stroke(GrColors.border, lineWidth: 1)
                            )
                        }

                        if let errMsg = vm.error ?? vm.errorKey.map({ L10n.tr($0, lang: lang) }) {
                            ErrorBannerView(message: errMsg) {
                                vm.clearError()
                            }
                        }

                        if vm.noPasskeyHint && !vm.passwordMode {
                            CalloutBanner(
                                tone: .warning,
                                icon: "person.badge.key.fill",
                                text: L10n.tr("login_no_passkey", lang: lang)
                            )
                        }

                        if vm.passwordMode {
                            VStack(alignment: .leading, spacing: 6) {
                                Text(L10n.tr("login_password_label", lang: lang))
                                    .font(GrTypography.label)
                                    .foregroundStyle(GrColors.text)
                                HStack(spacing: 8) {
                                    Group {
                                        if showPassword {
                                            TextField(L10n.tr("login_password_label", lang: lang), text: Binding(
                                                get: { vm.password },
                                                set: { vm.setPassword($0) }
                                            ))
                                        } else {
                                            SecureField(L10n.tr("login_password_label", lang: lang), text: Binding(
                                                get: { vm.password },
                                                set: { vm.setPassword($0) }
                                            ))
                                        }
                                    }
                                    .textContentType(.password)
                                    .textInputAutocapitalization(.never)
                                    .autocorrectionDisabled()
                                    Button {
                                        showPassword.toggle()
                                    } label: {
                                        Image(systemName: showPassword ? "eye.slash" : "eye")
                                            .foregroundStyle(GrColors.muted)
                                            .frame(minWidth: 32, minHeight: 32)
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel(L10n.tr(showPassword ? "a11y_hide_password" : "a11y_show_password", lang: lang))
                                }
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .stroke(GrColors.border, lineWidth: 1)
                                )
                            }
                            if vm.needsTotp {
                                VStack(alignment: .leading, spacing: 6) {
                                    Text(L10n.tr("login_totp_label", lang: lang))
                                        .font(GrTypography.label)
                                        .foregroundStyle(GrColors.text)
                                    TextField(L10n.tr("login_totp_hint", lang: lang), text: Binding(
                                        get: { vm.totpCode },
                                        set: { vm.setTotpCode($0) }
                                    ))
                                    .textContentType(.oneTimeCode)
                                    .textInputAutocapitalization(.never)
                                    .autocorrectionDisabled()
                                    .padding(12)
                                    .background(GrColors.surface2)
                                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                    .overlay(
                                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                                            .stroke(GrColors.border, lineWidth: 1)
                                    )
                                }
                            }
                        }

                        Button {
                            Task {
                                if vm.passwordMode {
                                    await vm.signInWithPassword()
                                } else {
                                    await triggerPasskeyLogin(turnstileToken: nil)
                                }
                            }
                        } label: {
                            HStack(spacing: 8) {
                                if vm.signingIn {
                                    ProgressView().tint(.white)
                                } else if !vm.passwordMode {
                                    Image(systemName: "person.badge.key.fill")
                                }
                                Text(L10n.tr(vm.passwordMode ? "login_submit" : "login_passkey", lang: lang))
                            }
                            .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(GrPrimaryButtonStyle())
                        .disabled(vm.signingIn)

                        if vm.googleEnabled && !vm.googleTotpRequired {
                            Button {
                                Task {
                                    await vm.signInWithGoogle { authURL in
                                        let cb = try await googleAuthManager.authenticate(urlString: authURL)
                                        return (exchange: cb.exchange, error: cb.error)
                                    }
                                }
                            } label: {
                                HStack(spacing: 8) {
                                    Image(systemName: "globe")
                                    Text(L10n.tr("login_google_btn", lang: lang))
                                }
                                .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(GrOutlineButtonStyle())
                            .disabled(vm.signingIn)
                        }

                        if vm.appleEnabled && !vm.googleTotpRequired {
                            SignInWithAppleButton(.signIn) { request in
                                request.requestedScopes = [.fullName, .email]
                            } onCompletion: { result in
                                Task {
                                    guard case .success(let auth) = result,
                                          let cred = auth.credential as? ASAuthorizationAppleIDCredential,
                                          let tokenData = cred.identityToken,
                                          let idToken = String(data: tokenData, encoding: .utf8) else {
                                        return
                                    }
                                    let formatter = PersonNameComponentsFormatter()
                                    let fullName = cred.fullName.flatMap {
                                        let s = formatter.string(from: $0).trimmingCharacters(in: .whitespacesAndNewlines)
                                        return s.isEmpty ? nil : s
                                    }
                                    await vm.signInWithApple(idToken: idToken, fullName: fullName)
                                }
                            }
                            .signInWithAppleButtonStyle(.black)
                            .frame(height: 46)
                            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                            .disabled(vm.signingIn)
                        }
                    }
                    .grCard()

                    Button {
                        if vm.passwordMode {
                            vm.showPasskeyForm()
                        } else {
                            vm.showPasswordForm()
                        }
                    } label: {
                        Text(L10n.tr(vm.passwordMode ? "login_use_passkey" : "login_redirect_continue", lang: lang))
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.muted)
                            .multilineTextAlignment(.center)
                    }
                    .buttonStyle(.plain)
                    .disabled(vm.signingIn)

                    if vm.devAvailable {
                        VStack(alignment: .leading, spacing: 12) {
                            HStack {
                                Text(L10n.tr("login_dev_title", lang: lang))
                                    .font(GrTypography.label)
                                    .foregroundStyle(GrColors.text)
                                Spacer()
                                Button(L10n.tr("login_server_url", lang: lang)) {
                                    serverInput = vm.serverUrl
                                    showServerConfig.toggle()
                                }
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.primary)
                            }

                            if showServerConfig {
                                VStack(spacing: 8) {
                                    TextField("http://127.0.0.1:8080/", text: $serverInput)
                                        .keyboardType(.URL)
                                        .textInputAutocapitalization(.never)
                                        .autocorrectionDisabled()
                                        .padding(10)
                                        .background(GrColors.surface2)
                                        .clipShape(RoundedRectangle(cornerRadius: 8))
                                    Button(L10n.tr("login_apply_server", lang: lang)) {
                                        Task { await vm.applyServer(serverInput) }
                                    }
                                    .buttonStyle(GrOutlineButtonStyle())
                                }
                            }

                            if !vm.devUsers.isEmpty {
                                ForEach(vm.devUsers) { user in
                                    Button {
                                        Task { await vm.devLogin(email: user.email) }
                                    } label: {
                                        HStack(spacing: 10) {
                                            AvatarView(name: user.name, size: 34, container: container, animated: false)
                                            VStack(alignment: .leading, spacing: 2) {
                                                Text(user.name)
                                                    .font(GrTypography.bodyMedium)
                                                    .foregroundStyle(GrColors.text)
                                                Text("\(user.email) · \(user.roles)")
                                                    .font(GrTypography.caption)
                                                    .foregroundStyle(GrColors.muted)
                                            }
                                            Spacer()
                                            Image(systemName: "arrow.right.circle.fill")
                                                .foregroundStyle(GrColors.primary)
                                        }
                                        .padding(10)
                                        .background(GrColors.surface2)
                                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                    }
                                    .buttonStyle(.plain)
                                    .disabled(vm.signingIn)
                                }
                            }
                        }
                        .grCard()
                    }
                }
                .padding()
            }
            .seasonalCanvasBackground(season: container.effectiveSeasonalTheme, burstDate: container.seasonalBurstDate)
            .task {
                await vm.loadTurnstileConfig()
            }
            .sheet(isPresented: Binding(
                get: { vm.turnstilePrompted },
                set: { if !$0 { vm.dismissTurnstile() } }
            )) {
                if let siteKey = vm.turnstileSiteKey {
                    TurnstileWebSheet(
                        baseURL: container.baseURL,
                        siteKey: siteKey,
                        lang: lang,
                        onToken: { token in
                            Task {
                                if vm.turnstileAction == "password_login" {
                                    await vm.signInWithPassword(turnstileToken: token)
                                } else {
                                    await triggerPasskeyLogin(turnstileToken: token)
                                }
                            }
                        },
                        onCancel: {
                            vm.dismissTurnstile()
                        }
                    )
                }
            }
            .sheet(isPresented: Binding(
                get: { vm.googleTotpRequired },
                set: { if !$0 { vm.cancelGoogleTotp() } }
            )) {
                NavigationStack {
                    VStack(alignment: .leading, spacing: 14) {
                        Text(L10n.tr("login_google_totp_desc", lang: lang))
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.muted)
                        TextField(L10n.tr("login_totp_label", lang: lang), text: $vm.totpCode)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .keyboardType(.asciiCapable)
                            .padding(12)
                            .background(GrColors.surface2)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        if let err = vm.error ?? vm.errorKey.map({ L10n.tr($0, lang: lang) }) {
                            ErrorBannerView(message: err, onDismiss: { vm.clearError() })
                        }
                        Button {
                            Task { await vm.completeGoogleTotp() }
                        } label: {
                            Text(L10n.tr("login_google_totp_submit", lang: lang))
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(GrPrimaryButtonStyle())
                        .disabled(vm.signingIn)
                        Spacer()
                    }
                    .padding()
                    .navigationTitle(L10n.tr("login_google_totp_title", lang: lang))
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button(L10n.tr("common_cancel", lang: lang)) {
                                vm.cancelGoogleTotp()
                            }
                        }
                    }
                }
            }
        }
    }

    private func triggerPasskeyLogin(turnstileToken: String?) async {
        await vm.validateAndStartPasskey(turnstileToken: turnstileToken) { start in
            try await passkeyManager.signIn(start: start, fallbackRpId: container.baseURL.host)
        }
    }
}

public struct TermsScreen: View {
    public let container: AppContainer
    public let me: Me

    @State private var checkedOptIn = false
    @State private var busy = false
    @State private var error: String?

    private static let sections: [(String, String)] = [
        ("terms_service_title", "terms_service_body"),
        ("terms_controller_title", "terms_controller_body"),
        ("terms_info_title", "terms_info_body"),
        ("terms_sensitive_title", "terms_sensitive_body"),
        ("terms_location_title", "terms_location_body"),
        ("terms_purpose_title", "terms_purpose_body"),
        ("terms_who_title", "terms_who_body"),
        ("terms_see_title", "terms_see_body"),
        ("terms_third_title", "terms_third_body"),
        ("terms_external_title", "terms_external_body"),
        ("terms_security_title", "terms_security_body"),
        ("terms_retention_title", "terms_retention_body"),
        ("terms_rights_title", "terms_rights_body"),
        ("terms_conduct_title", "terms_conduct_body"),
        ("terms_drivers_title", "terms_drivers_body"),
        ("terms_ownership_title", "terms_ownership_body"),
        ("terms_changes_title", "terms_changes_body"),
        ("terms_accept_title", "terms_accept_body"),
    ]

    public init(container: AppContainer, me: Me) {
        self.container = container
        self.me = me
    }

    public var body: some View {
        let lang = container.lang
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(L10n.tr("terms_title", lang: lang))
                            .font(GrTypography.titleLarge)
                            .foregroundStyle(GrColors.text)
                        Text(L10n.tr("terms_updated", lang: lang))
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.primary)
                        Text(L10n.tr("terms_intro", lang: lang))
                            .font(GrTypography.body)
                            .foregroundStyle(GrColors.text)
                    }
                    .grCard()

                    ForEach(Array(Self.sections.enumerated()), id: \.offset) { _, pair in
                        VStack(alignment: .leading, spacing: 6) {
                            Text(L10n.tr(pair.0, lang: lang))
                                .font(GrTypography.titleSmall)
                                .foregroundStyle(GrColors.text)
                            Text(L10n.tr(pair.1, lang: lang))
                                .font(GrTypography.subheadline)
                                .foregroundStyle(GrColors.muted)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .grCard()
                    }

                    Toggle(isOn: $checkedOptIn) {
                        Text(L10n.tr("terms_opt_in", lang: lang))
                            .font(GrTypography.subheadline)
                            .foregroundStyle(GrColors.text)
                    }
                    .toggleStyle(.switch)
                    .tint(GrColors.primary)
                    .grCard()

                    if let error {
                        ErrorBannerView(message: error)
                    }

                    Button {
                        Task {
                            busy = true
                            error = nil
                            do {
                                try await container.auth.acceptTerms()
                                Haptics.success()
                            } catch {
                                self.error = error.localizedDescription
                            }
                            busy = false
                        }
                    } label: {
                        HStack {
                            if busy { ProgressView().tint(.white) }
                            Text(L10n.tr("terms_agree", lang: lang))
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(GrPrimaryButtonStyle())
                    .disabled(!checkedOptIn || busy)

                    Button(L10n.tr("terms_logout", lang: lang)) {
                        Task { await container.auth.logout() }
                    }
                    .buttonStyle(GrOutlineButtonStyle(tint: GrColors.muted))
                    .frame(maxWidth: .infinity)
                }
                .padding()
            }
            .background(GrColors.bg.ignoresSafeArea())
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

public struct UnlockScreen: View {
    public let container: AppContainer
    public let me: Me?

    @State private var code: String = ""
    @State private var useBackupCode = false
    @State private var busy = false
    @State private var error: String?
    @State private var passkeyManager = PasskeyAuthManager()

    public init(container: AppContainer, me: Me?) {
        self.container = container
        self.me = me
    }

    public var body: some View {
        let lang = container.lang
        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    GraceRideBrandMark(size: 64, animated: false)
                        .padding(.top, 12)
                    Text(L10n.tr("unlock_title", lang: lang))
                        .font(GrTypography.titleLarge)
                        .foregroundStyle(GrColors.text)
                    Text(L10n.tr("unlock_subtitle", lang: lang))
                        .font(GrTypography.subheadline)
                        .foregroundStyle(GrColors.muted)
                        .multilineTextAlignment(.center)

                    if let me {
                        HStack(spacing: 12) {
                            AvatarView(
                                name: me.name,
                                photoFileId: me.photoFileId,
                                avatarColor: me.avatarColor,
                                avatarIcon: me.avatarIcon,
                                size: 42,
                                container: container,
                                animated: false
                            )
                            VStack(alignment: .leading) {
                                Text(me.name).font(GrTypography.bodyMedium)
                                Text(me.email).font(GrTypography.caption).foregroundStyle(GrColors.muted)
                            }
                            Spacer()
                        }
                        .grCard()
                    }

                    VStack(spacing: 12) {
                        Button {
                            Task { await unlockWithPasskey() }
                        } label: {
                            Label(L10n.tr("unlock_passkey", lang: lang), systemImage: "person.badge.key.fill")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(GrPrimaryButtonStyle())
                        .disabled(busy)

                        Divider().padding(.vertical, 4)

                        Group {
                            if useBackupCode {
                                SecureField(
                                    L10n.tr("unlock_backup", lang: lang),
                                    text: $code
                                )
                                .keyboardType(.asciiCapable)
                            } else {
                                TextField(
                                    L10n.tr("unlock_code", lang: lang),
                                    text: $code
                                )
                                .keyboardType(.numberPad)
                            }
                        }
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .padding(12)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 10))

                        Toggle(L10n.tr("unlock_backup", lang: lang), isOn: $useBackupCode)
                            .font(GrTypography.subheadline)

                        if let error {
                            ErrorBannerView(message: error)
                        }

                        Button(L10n.tr("unlock_submit", lang: lang)) {
                            Task { await unlockWithCode() }
                        }
                        .buttonStyle(GrOutlineButtonStyle())
                        .disabled(busy || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                        if container.debugMode {
                            Button(L10n.tr("unlock_dev_btn", lang: lang)) {
                                Task {
                                    busy = true
                                    do { try await container.auth.devUnlock() } catch { self.error = error.localizedDescription }
                                    busy = false
                                }
                            }
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.primary)
                        }
                    }
                    .grCard()

                    Button(L10n.tr("terms_logout", lang: lang)) {
                        Task { await container.auth.logout() }
                    }
                    .font(GrTypography.label)
                    .foregroundStyle(GrColors.danger)
                }
                .padding()
            }
            .background(GrColors.bg.ignoresSafeArea())
        }
    }

    private func unlockWithCode() async {
        busy = true
        error = nil
        do {
            try await container.auth.unlock(
                code: code.trimmingCharacters(in: .whitespacesAndNewlines),
                isBackupCode: useBackupCode
            )
            Haptics.success()
        } catch {
            self.error = error.localizedDescription
        }
        busy = false
    }

    private func unlockWithPasskey() async {
        busy = true
        error = nil
        do {
            let start = try await container.auth.passkeyReauthStart()
            let credential = try await passkeyManager.signIn(start: start, fallbackRpId: container.baseURL.host)
            try await container.auth.passkeyReauthFinish(challengeId: start.challengeId, credential: credential)
            Haptics.success()
        } catch PasskeyFlowError.cancelled {
            // Cancelled by user
        } catch {
            self.error = error.localizedDescription
        }
        busy = false
    }
}

public struct PendingScreen: View {
    public let container: AppContainer
    public let me: Me

    @State private var busy = false

    public init(container: AppContainer, me: Me) {
        self.container = container
        self.me = me
    }

    public var body: some View {
        let lang = container.lang
        NavigationStack {
            VStack(spacing: 20) {
                Spacer()
                GraceRideBrandMark(size: 76, animated: true)
                Text(L10n.tr("pending_title", lang: lang))
                    .font(GrTypography.titleLarge)
                    .foregroundStyle(GrColors.text)
                Text(L10n.tr("pending_body", lang: lang))
                    .font(GrTypography.body)
                    .foregroundStyle(GrColors.muted)
                    .multilineTextAlignment(.center)
                VStack(spacing: 12) {
                    Button {
                        Task {
                            busy = true
                            try? await container.auth.refresh(throwOnError: false)
                            busy = false
                        }
                    } label: {
                        HStack {
                            if busy { ProgressView() }
                            Text(L10n.tr("common_refresh", lang: lang))
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(GrPrimaryButtonStyle())

                    Button(L10n.tr("terms_logout", lang: lang)) {
                        Task { await container.auth.logout() }
                    }
                    .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                }
                .padding(.top, 8)
                Spacer()
            }
            .padding()
            .background(GrColors.bg.ignoresSafeArea())
        }
    }
}

/// First sign-in from an email invite. Stays up after accept, including when the
/// account becomes pending, until a passkey is saved or the person skips it.
public struct InviteJoinScreen: View {
    public let container: AppContainer
    public let token: String
    public let onFinished: () -> Void

    @State private var preview: InvitePreviewDto?
    @State private var loading = true
    @State private var loadError: String?
    @State private var step = 1
    @State private var name = ""
    @State private var email = ""
    @State private var phone = ""
    @State private var termsAccepted = false
    @State private var busy = false
    @State private var error: String?
    @State private var confirmSkip = false
    @State private var passkeyManager = PasskeyAuthManager()

    private static let termSections: [(String, String)] = [
        ("terms_service_title", "terms_service_body"),
        ("terms_controller_title", "terms_controller_body"),
        ("terms_info_title", "terms_info_body"),
        ("terms_sensitive_title", "terms_sensitive_body"),
        ("terms_location_title", "terms_location_body"),
        ("terms_purpose_title", "terms_purpose_body"),
        ("terms_who_title", "terms_who_body"),
        ("terms_see_title", "terms_see_body"),
        ("terms_third_title", "terms_third_body"),
        ("terms_external_title", "terms_external_body"),
        ("terms_security_title", "terms_security_body"),
        ("terms_retention_title", "terms_retention_body"),
        ("terms_rights_title", "terms_rights_body"),
        ("terms_conduct_title", "terms_conduct_body"),
        ("terms_drivers_title", "terms_drivers_body"),
        ("terms_ownership_title", "terms_ownership_body"),
        ("terms_changes_title", "terms_changes_body"),
        ("terms_accept_title", "terms_accept_body"),
    ]

    public init(container: AppContainer, token: String, onFinished: @escaping () -> Void) {
        self.container = container
        self.token = token
        self.onFinished = onFinished
    }

    public var body: some View {
        let lang = container.lang
        let recovery = preview?.kind == "recovery"
        let total = recovery ? 2 : 3
        let shown = recovery ? max(step - 1, 1) : step
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if loading {
                        ProgressView()
                            .frame(maxWidth: .infinity)
                            .padding(.top, 40)
                    } else if let loadError {
                        ErrorBannerView(message: loadError)
                        Button(inviteCopy("close", lang: lang)) { onFinished() }
                            .buttonStyle(GrOutlineButtonStyle(tint: GrColors.muted))
                    } else if let preview {
                        Text(inviteCopy("step", lang: lang)
                            .replacingOccurrences(of: "{current}", with: String(shown))
                            .replacingOccurrences(of: "{total}", with: String(total)))
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.muted)
                        if step == 1 {
                            detailsForm(preview: preview, lang: lang)
                        } else if step == 2 {
                            termsForm(lang: lang, recovery: recovery)
                        } else {
                            passkeyForm(lang: lang)
                        }
                    }
                }
                .padding()
            }
            .background(GrColors.bg.ignoresSafeArea())
            .navigationTitle(recovery ? inviteCopy("recover", lang: lang) : inviteCopy("join", lang: lang))
            .navigationBarTitleDisplayMode(.inline)
        }
        .task(id: token) { await load() }
        .confirmationDialog(inviteCopy("skipTitle", lang: lang), isPresented: $confirmSkip, titleVisibility: .visible) {
            Button(inviteCopy("skipConfirm", lang: lang), role: .destructive) { onFinished() }
            Button(inviteCopy("skipCancel", lang: lang), role: .cancel) {}
        } message: {
            Text(inviteCopy("skipBody", lang: lang))
        }
    }

    @ViewBuilder
    private func detailsForm(preview: InvitePreviewDto, lang: String) -> some View {
        Text(inviteCopy("join", lang: lang))
            .font(GrTypography.titleMedium)
            .foregroundStyle(GrColors.text)
        if preview.kind == "family", !preview.familyName.isEmpty {
            Text(preview.familyName)
                .font(GrTypography.body)
                .foregroundStyle(GrColors.muted)
        }
        inviteField(L10n.tr("profile_name", lang: lang), text: $name)
        inviteField(L10n.tr("login_email", lang: lang), text: $email, keyboard: .emailAddress)
        if preview.kind == "family" {
            VStack(alignment: .leading, spacing: 6) {
                Text(L10n.tr("profile_phone", lang: lang))
                    .font(GrTypography.label)
                    .foregroundStyle(GrColors.text)
                Text(phone.isEmpty ? preview.phone : phone)
                    .font(GrTypography.body)
                    .foregroundStyle(GrColors.text)
            }
        } else {
            inviteField(L10n.tr("profile_phone", lang: lang), text: $phone, keyboard: .phonePad)
        }
        if let error { ErrorBannerView(message: error) }
        Button(inviteCopy("continue", lang: lang)) { continueFromDetails(preview: preview, lang: lang) }
            .buttonStyle(GrPrimaryButtonStyle())
        Button(inviteCopy("close", lang: lang)) { onFinished() }
            .buttonStyle(GrOutlineButtonStyle(tint: GrColors.muted))
    }

    @ViewBuilder
    private func termsForm(lang: String, recovery: Bool) -> some View {
        ForEach(Array(Self.termSections.enumerated()), id: \.offset) { _, pair in
            VStack(alignment: .leading, spacing: 6) {
                Text(L10n.tr(pair.0, lang: lang))
                    .font(GrTypography.titleSmall)
                    .foregroundStyle(GrColors.text)
                Text(L10n.tr(pair.1, lang: lang))
                    .font(GrTypography.subheadline)
                    .foregroundStyle(GrColors.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .grCard()
        }
        Toggle(isOn: $termsAccepted) {
            Text(L10n.tr("terms_opt_in", lang: lang))
                .font(GrTypography.subheadline)
                .foregroundStyle(GrColors.text)
        }
        .toggleStyle(.switch)
        .tint(GrColors.primary)
        if let error { ErrorBannerView(message: error) }
        Button {
            Task { await accept(lang: lang) }
        } label: {
            HStack {
                if busy { ProgressView().tint(.white) }
                Text(L10n.tr("terms_agree", lang: lang))
            }
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(GrPrimaryButtonStyle())
        .disabled(!termsAccepted || busy)
        if !recovery {
            Button(inviteCopy("back", lang: lang)) {
                error = nil
                step = 1
            }
            .buttonStyle(GrOutlineButtonStyle(tint: GrColors.muted))
        }
    }

    @ViewBuilder
    private func passkeyForm(lang: String) -> some View {
        Text(inviteCopy("passkeyTitle", lang: lang))
            .font(GrTypography.titleMedium)
            .foregroundStyle(GrColors.text)
        Text(inviteCopy("passkeyBody", lang: lang))
            .font(GrTypography.body)
            .foregroundStyle(GrColors.muted)
        if let error { ErrorBannerView(message: error) }
        Button {
            Task { await registerPasskey(lang: lang) }
        } label: {
            HStack {
                if busy { ProgressView().tint(.white) }
                Text(inviteCopy("passkeyButton", lang: lang))
            }
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(GrPrimaryButtonStyle())
        .disabled(busy)
        Button(inviteCopy("skip", lang: lang)) { confirmSkip = true }
            .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
            .disabled(busy)
    }

    private func inviteField(_ label: String, text: Binding<String>, keyboard: UIKeyboardType = .default) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label)
                .font(GrTypography.label)
                .foregroundStyle(GrColors.text)
            TextField(label, text: text)
                .keyboardType(keyboard)
                .textInputAutocapitalization(keyboard == .emailAddress ? .never : .words)
                .autocorrectionDisabled(keyboard == .emailAddress)
                .padding(12)
                .background(GrColors.surface2)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(GrColors.border, lineWidth: 1)
                )
        }
    }

    private func load() async {
        loading = true
        loadError = nil
        do {
            let next = try await container.api.invitePreview(token: token)
            preview = next
            if next.kind != "recovery" {
                if name.isEmpty { name = next.name }
                if email.isEmpty { email = next.email }
                if next.kind == "family" { phone = next.phone }
            }
            if next.kind == "recovery" { step = 2 }
            loading = false
        } catch {
            loadError = (error as? ApiException)?.message ?? error.localizedDescription
            loading = false
        }
    }

    private func continueFromDetails(preview: InvitePreviewDto, lang: String) {
        let trimmedName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedEmail = email.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedPhone = phone.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmedName.isEmpty || trimmedName.count > 60 {
            error = inviteCopy("nameInvalid", lang: lang)
            return
        }
        if !trimmedEmail.contains("@") || trimmedEmail.hasPrefix("@") || trimmedEmail.hasSuffix("@") {
            error = inviteCopy("emailInvalid", lang: lang)
            return
        }
        if preview.kind != "family" {
            let digits = trimmedPhone.filter(\.isNumber).count
            if trimmedPhone.count < 10 || trimmedPhone.count > 20 || digits < 8 {
                error = inviteCopy("phoneInvalid", lang: lang)
                return
            }
        }
        error = nil
        step = 2
    }

    private func accept(lang: String) async {
        guard termsAccepted, !busy else { return }
        busy = true
        error = nil
        let recovery = preview?.kind == "recovery"
        let family = preview?.kind == "family"
        let body = InviteAcceptReq(
            name: recovery ? nil : name.trimmingCharacters(in: .whitespacesAndNewlines),
            email: recovery ? nil : email.trimmingCharacters(in: .whitespacesAndNewlines),
            phone: (recovery || family) ? nil : phone.trimmingCharacters(in: .whitespacesAndNewlines),
            terms: true
        )
        do {
            _ = try await container.api.inviteAccept(token: token, body)
            try? await container.auth.refresh(throwOnError: false)
            step = 3
        } catch {
            self.error = (error as? ApiException)?.message ?? error.localizedDescription
        }
        busy = false
    }

    private func registerPasskey(lang: String) async {
        guard !busy else { return }
        busy = true
        error = nil
        do {
            let start = try await container.api.passkeyRegisterStart()
            let credential = try await passkeyManager.register(start: start, fallbackRpId: container.baseURL.host)
            _ = try await container.api.passkeyRegisterFinish(
                PasskeyFinishReq(challengeId: start.challengeId, credential: credential, label: inviteCopy("myPhone", lang: lang))
            )
            try? await container.auth.refresh(throwOnError: false)
            Haptics.success()
            onFinished()
        } catch PasskeyFlowError.cancelled {
            error = nil
        } catch {
            self.error = (error as? ApiException)?.message ?? error.localizedDescription
        }
        busy = false
    }
}

private func inviteCopy(_ key: String, lang: String) -> String {
    let zh = lang == "zh"
    switch key {
    case "join": return zh ? "加入 Grace Ride" : "Join Grace Ride"
    case "recover": return zh ? "恢复账号" : "Recover account"
    case "continue": return zh ? "继续" : "Continue"
    case "back": return zh ? "返回" : "Back"
    case "close": return zh ? "关闭" : "Close"
    case "step": return zh ? "第 {current} 步，共 {total} 步" : "Step {current} of {total}"
    case "nameInvalid": return zh ? "请填写姓名（最多 60 个字）" : "Enter a name, up to 60 characters"
    case "emailInvalid": return zh ? "请填写有效的邮箱" : "Enter a valid email"
    case "phoneInvalid": return zh ? "请填写有效的电话号码" : "Enter a valid phone number"
    case "passkeyTitle": return zh ? "设置通行密钥" : "Set up a passkey"
    case "passkeyBody": return zh ? "这是你的登录方式。没有通行密钥，退出后就无法再进入。" : "This is how you sign in. Without a passkey there is no way back in after you sign out."
    case "passkeyButton": return zh ? "在这台设备上设置" : "Set up on this device"
    case "myPhone": return zh ? "我的手机" : "My phone"
    case "skip": return zh ? "暂时跳过" : "Skip for now"
    case "skipTitle": return zh ? "不设置通行密钥？" : "Skip the passkey?"
    case "skipBody": return zh ? "跳过后，退出登录就无法再进入这个账号。" : "If you skip this, signing out leaves you with no way back in."
    case "skipConfirm": return zh ? "仍然跳过" : "Skip anyway"
    case "skipCancel": return zh ? "返回设置" : "Keep setting up"
    default: return key
    }
}

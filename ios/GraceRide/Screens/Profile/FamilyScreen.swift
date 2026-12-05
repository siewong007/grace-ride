import GraceRideKit
import SwiftUI

public struct FamilyScreen: View {
    public let container: AppContainer

    @State private var vm: FamilyViewModel
    @State private var familyNameInput = ""
    @State private var phoneInput = ""
    @State private var confirmLeaveOrDelete = false

    public init(container: AppContainer) {
        self.container = container
        self._vm = State(initialValue: FamilyViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        let meId = container.auth.me?.id
        let isOwner = vm.state.family?.ownerId == meId

        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let msg = vm.message {
                    CalloutBanner(tone: .success, icon: "checkmark.circle.fill", text: L10n.tr(msg, lang: lang)) {
                        vm.clearBanner()
                    }
                }
                if let err = vm.error {
                    ErrorBannerView(message: err, onDismiss: { vm.clearBanner() })
                }

                if vm.loading && vm.state.family == nil && vm.state.incoming == nil {
                    LoadingSkeletonView(rows: 3)
                } else {
                    if let incoming = vm.state.incoming {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(L10n.tr("family_incoming_title", lang: lang))
                                .font(GrTypography.label)
                                .foregroundStyle(GrColors.primary)
                            Text("\(incoming.ownerName) → \(incoming.familyName)")
                                .font(GrTypography.bodyMedium)
                            HStack(spacing: 10) {
                                Button(L10n.tr("common_accept", lang: lang)) {
                                    Task { await vm.acceptIncoming(id: incoming.id) }
                                }
                                .buttonStyle(GrPrimaryButtonStyle())
                                .disabled(vm.busy)

                                Button(L10n.tr("common_decline", lang: lang)) {
                                    Task { await vm.declineIncoming(id: incoming.id) }
                                }
                                .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                                .disabled(vm.busy)
                            }
                        }
                        .grCard()
                    }

                    if let fam = vm.state.family {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(fam.name)
                                .font(GrTypography.titleMedium)
                            if isOwner {
                                HStack(spacing: 8) {
                                    TextField(L10n.tr("family_name_placeholder", lang: lang), text: $familyNameInput)
                                        .padding(10)
                                        .background(GrColors.surface2)
                                        .clipShape(RoundedRectangle(cornerRadius: 8))
                                    Button(L10n.tr("common_save", lang: lang)) {
                                        let next = familyNameInput
                                        Task { await vm.renameFamily(name: next) }
                                    }
                                    .buttonStyle(GrOutlineButtonStyle())
                                    .disabled(vm.busy || familyNameInput.trimmingCharacters(in: .whitespaces).isEmpty)
                                }
                            }
                        }
                        .grCard()

                        VStack(alignment: .leading, spacing: 10) {
                            Text(L10n.tr("family_members_title", lang: lang))
                                .font(GrTypography.label)
                                .foregroundStyle(GrColors.muted)
                            ForEach(vm.state.members) { member in
                                HStack {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(member.name).font(GrTypography.bodyMedium)
                                        Text(member.userId == fam.ownerId ? L10n.tr("family_owner_badge", lang: lang) : member.status)
                                            .font(GrTypography.caption)
                                            .foregroundStyle(GrColors.muted)
                                    }
                                    Spacer()
                                    if isOwner && member.userId != meId {
                                        Button(role: .destructive) {
                                            Task { await vm.removeMember(userId: member.userId) }
                                        } label: {
                                            Image(systemName: "person.badge.minus")
                                        }
                                        .disabled(vm.busy)
                                    }
                                }
                            }
                        }
                        .grCard()

                        if isOwner {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(L10n.tr("family_add_person", lang: lang))
                                    .font(GrTypography.label)
                                    .foregroundStyle(GrColors.muted)
                                TextField(L10n.tr("family_phone_placeholder", lang: lang), text: $phoneInput)
                                    .keyboardType(.phonePad)
                                    .padding(10)
                                    .background(GrColors.surface2)
                                    .clipShape(RoundedRectangle(cornerRadius: 8))
                                Button(L10n.tr("family_send_invite", lang: lang)) {
                                    let p = phoneInput
                                    phoneInput = ""
                                    Task { await vm.addPerson(phone: p) }
                                }
                                .buttonStyle(GrPrimaryButtonStyle())
                                .disabled(vm.busy || phoneInput.trimmingCharacters(in: .whitespaces).isEmpty)

                                if let inviteURL = vm.lastInviteURL, let url = URL(string: inviteURL) {
                                    ShareLink(item: url) {
                                        Label(L10n.tr("family_share_invite", lang: lang), systemImage: "square.and.arrow.up")
                                    }
                                    .buttonStyle(GrOutlineButtonStyle())
                                }

                                ForEach(vm.state.requests) { req in
                                    HStack {
                                        Text(req.name).font(GrTypography.subheadline)
                                        Spacer()
                                        Button(L10n.tr("common_cancel", lang: lang)) {
                                            Task { await vm.cancelRequest(id: req.id) }
                                        }
                                        .font(GrTypography.caption)
                                    }
                                }

                                ForEach(vm.state.invites) { inv in
                                    HStack {
                                        Text(inv.phone).font(GrTypography.subheadline)
                                        Spacer()
                                        Button(L10n.tr("common_revoke", lang: lang)) {
                                            Task { await vm.revokeInvite(id: inv.id) }
                                        }
                                        .font(GrTypography.caption)
                                        .foregroundStyle(GrColors.danger)
                                    }
                                }
                            }
                            .grCard()
                        }

                        Button(L10n.tr(isOwner ? "family_delete_btn" : "family_leave_btn", lang: lang)) {
                            confirmLeaveOrDelete = true
                        }
                        .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                        .disabled(vm.busy)
                    } else {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(L10n.tr("family_create_title", lang: lang))
                                .font(GrTypography.titleSmall)
                            Text(L10n.tr("family_create_desc", lang: lang))
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                            TextField(L10n.tr("family_name_placeholder", lang: lang), text: $familyNameInput)
                                .padding(10)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 8))
                            Button(L10n.tr("family_create_btn", lang: lang)) {
                                let n = familyNameInput
                                familyNameInput = ""
                                Task { await vm.createFamily(name: n) }
                            }
                            .buttonStyle(GrPrimaryButtonStyle())
                            .disabled(vm.busy || familyNameInput.trimmingCharacters(in: .whitespaces).isEmpty)
                        }
                        .grCard()
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("family_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await vm.load() }
        .task { await vm.load() }
        .alert(L10n.tr(isOwner ? "family_delete_btn" : "family_leave_btn", lang: lang), isPresented: $confirmLeaveOrDelete) {
            Button(L10n.tr("common_cancel", lang: lang), role: .cancel) {}
            Button(L10n.tr("common_confirm", lang: lang), role: .destructive) {
                Task {
                    if isOwner { await vm.deleteFamily() } else { await vm.leaveFamily() }
                }
            }
        } message: {
            Text(L10n.tr(isOwner ? "family_delete_confirm" : "family_leave_confirm", lang: lang))
        }
    }
}

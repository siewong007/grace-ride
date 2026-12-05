import GraceRideKit
import SwiftUI

public struct ReimbursementsScreen: View {
    public let container: AppContainer
    public let onNavigate: (AppRoute) -> Void

    @State private var vm: ReimbursementsViewModel

    public init(container: AppContainer, onNavigate: @escaping (AppRoute) -> Void) {
        self.container = container
        self.onNavigate = onNavigate
        self._vm = State(initialValue: ReimbursementsViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        let me = container.auth.me
        let canReviewOrPay = me?.can("admin_reimb_review") == true || me?.can("admin_reimb_pay") == true

        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if canReviewOrPay {
                    Picker("", selection: $vm.scope) {
                        Text(L10n.tr("reimb_scope_mine", lang: lang)).tag("mine")
                        Text(L10n.tr("reimb_scope_review", lang: lang)).tag("all")
                    }
                    .pickerStyle(.segmented)
                    .onChange(of: vm.scope) { _, _ in
                        Task { await vm.loadList() }
                    }
                }

                if let err = vm.error {
                    ErrorBannerView(message: err, onDismiss: { vm.clearBanner() })
                }

                if vm.loading && vm.page.items.isEmpty {
                    LoadingSkeletonView(rows: 4)
                } else if vm.page.items.isEmpty {
                    EmptyStateCard(
                        systemImage: "doc.plaintext",
                        title: L10n.tr("reimb_empty", lang: lang)
                    )
                } else {
                    ForEach(vm.page.items) { item in
                        Button {
                            onNavigate(.reimbursementDetail(id: item.id))
                        } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(item.description.isEmpty ? item.kind.capitalized : item.description)
                                        .font(GrTypography.bodyMedium)
                                        .foregroundStyle(GrColors.text)
                                    Text("\(item.user.name) · \(KlTime.display(item.createdAt, lang: lang))")
                                        .font(GrTypography.caption)
                                        .foregroundStyle(GrColors.muted)
                                }
                                Spacer()
                                VStack(alignment: .trailing, spacing: 4) {
                                    Text(Money.rm(item.amountCents))
                                        .font(GrTypography.label)
                                        .foregroundStyle(GrColors.primary)
                                    Text(item.status)
                                        .font(GrTypography.badge)
                                        .foregroundStyle(GrColors.muted)
                                }
                            }
                            .grCard()
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("reimb_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if me?.can("reimbursements", act: "create") == true {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        onNavigate(.reimbursementNew(editId: nil))
                    } label: {
                        Image(systemName: "plus")
                    }
                }
            }
        }
        .refreshable { await vm.loadList() }
        .task { await vm.loadList() }
    }
}

public struct ReimbursementDetailScreen: View {
    public let container: AppContainer
    public let reimbursementId: Int64

    @State private var vm: ReimbursementsViewModel
    @State private var reviewNote = ""
    @State private var paidRef = ""

    public init(container: AppContainer, reimbursementId: Int64) {
        self.container = container
        self.reimbursementId = reimbursementId
        self._vm = State(initialValue: ReimbursementsViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        let me = container.auth.me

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

                if vm.loading && vm.detail == nil {
                    LoadingSkeletonView(rows: 4)
                } else if let item = vm.detail {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(Money.rm(item.amountCents)).font(GrTypography.titleLarge).foregroundStyle(GrColors.primary)
                        Text(item.description).font(GrTypography.body)
                        Divider()
                        row(L10n.tr("ride_status_label", lang: lang), item.status)
                        row(L10n.tr("reimb_payee_name", lang: lang), item.payeeName ?? item.user.name)
                        if let phone = item.payeePhone, !phone.isEmpty {
                            row(L10n.tr("profile_phone", lang: lang), phone)
                        }
                        if let ref = item.paidRef, !ref.isEmpty {
                            row(L10n.tr("reimb_paid_ref", lang: lang), ref)
                        }
                    }
                    .grCard()

                    let blocked = item.needsMakerCheckerBlock(me: me)
                    if item.status == "pending" && me?.can("admin_reimb_review", act: "update") == true && !blocked {
                        VStack(alignment: .leading, spacing: 10) {
                            TextField(L10n.tr("reimb_review_note", lang: lang), text: $reviewNote)
                                .padding(10)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 8))
                            HStack(spacing: 10) {
                                Button(L10n.tr("common_approve", lang: lang)) {
                                    Task { await vm.review(id: item.id, action: "approve", note: reviewNote.isEmpty ? nil : reviewNote) }
                                }
                                .buttonStyle(GrPrimaryButtonStyle())
                                .disabled(vm.busy)

                                Button(L10n.tr("common_reject", lang: lang)) {
                                    Task { await vm.review(id: item.id, action: "reject", note: reviewNote.isEmpty ? nil : reviewNote) }
                                }
                                .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                                .disabled(vm.busy)
                            }
                        }
                        .grCard()
                    } else if item.status == "approved" && me?.can("admin_reimb_pay", act: "update") == true && !blocked {
                        VStack(alignment: .leading, spacing: 10) {
                            TextField(L10n.tr("reimb_paid_ref", lang: lang), text: $paidRef)
                                .padding(10)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 8))
                            Button(L10n.tr("reimb_mark_paid", lang: lang)) {
                                Task { await vm.markPaid(id: item.id, payeeVerified: true, paidRef: paidRef) }
                            }
                            .buttonStyle(GrPrimaryButtonStyle())
                            .disabled(vm.busy || paidRef.trimmingCharacters(in: .whitespaces).isEmpty)
                        }
                        .grCard()
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("reimb_detail_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .task { await vm.loadDetail(id: reimbursementId) }
    }

    private func row(_ k: String, _ v: String) -> some View {
        HStack {
            Text(k).font(GrTypography.caption).foregroundStyle(GrColors.muted)
            Spacer()
            Text(v).font(GrTypography.bodyMedium)
        }
    }
}

public struct ReimbursementFormScreen: View {
    public let container: AppContainer
    public let editId: Int64?
    public let onSaved: () -> Void

    @State private var vm: ReimbursementsViewModel
    @State private var amountText = ""
    @State private var descText = ""
    @State private var payeeName = ""
    @State private var payeePhone = ""

    public init(container: AppContainer, editId: Int64? = nil, onSaved: @escaping () -> Void) {
        self.container = container
        self.editId = editId
        self.onSaved = onSaved
        self._vm = State(initialValue: ReimbursementsViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        let me = container.auth.me

        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if let err = vm.error {
                    ErrorBannerView(message: err, onDismiss: { vm.clearBanner() })
                }
                VStack(alignment: .leading, spacing: 10) {
                    TextField(L10n.tr("reimb_amount_hint", lang: lang), text: $amountText)
                        .keyboardType(.decimalPad)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    TextField(L10n.tr("reimb_desc_hint", lang: lang), text: $descText)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    TextField(L10n.tr("reimb_payee_name", lang: lang), text: $payeeName)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    TextField(L10n.tr("profile_phone", lang: lang), text: $payeePhone)
                        .keyboardType(.phonePad)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    Button {
                        let cleanAmt = amountText.trimmingCharacters(in: .whitespacesAndNewlines)
                        let cents = Int64(((Double(cleanAmt) ?? 0) * 100.0).rounded())
                        guard cents > 0 else { return }
                        Task {
                            if await vm.submit(
                                rideId: nil,
                                eventId: nil,
                                amountCents: cents,
                                description: descText,
                                receiptFileId: nil,
                                payeeName: payeeName,
                                payeePhone: payeePhone,
                                editId: editId
                            ) != nil {
                                onSaved()
                            }
                        }
                    } label: {
                        Text(L10n.tr("common_submit", lang: lang)).frame(maxWidth: .infinity)
                    }
                    .buttonStyle(GrPrimaryButtonStyle())
                    .disabled(vm.busy)
                }
                .grCard()
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("reimb_new_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            if payeeName.isEmpty, let me {
                payeeName = me.name
                payeePhone = me.phone
            }
        }
    }
}

public struct SettlementsScreen: View {
    public let container: AppContainer
    public let onNavigate: (AppRoute) -> Void

    @State private var vm: SettlementsViewModel

    public init(container: AppContainer, onNavigate: @escaping (AppRoute) -> Void) {
        self.container = container
        self.onNavigate = onNavigate
        self._vm = State(initialValue: SettlementsViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let err = vm.error {
                    ErrorBannerView(message: err, onDismiss: { vm.clearBanner() })
                }
                if vm.loading && vm.items.isEmpty {
                    LoadingSkeletonView(rows: 4)
                } else if vm.items.isEmpty {
                    EmptyStateCard(systemImage: "banknote", title: L10n.tr("settlements_empty", lang: lang))
                } else {
                    ForEach(vm.items) { s in
                        Button {
                            onNavigate(.settlementDetail(id: s.id))
                        } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(s.title).font(GrTypography.bodyMedium).foregroundStyle(GrColors.text)
                                    Text("\(s.eventTitle) · \(s.confirmed)/\(s.count)")
                                        .font(GrTypography.caption)
                                        .foregroundStyle(GrColors.muted)
                                }
                                Spacer()
                                VStack(alignment: .trailing, spacing: 4) {
                                    Text(Money.rm(s.totalCents)).font(GrTypography.label).foregroundStyle(GrColors.primary)
                                    Text(s.status).font(GrTypography.badge).foregroundStyle(GrColors.muted)
                                }
                            }
                            .grCard()
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("profile_settlements", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await vm.loadList() }
        .task { await vm.loadList() }
    }
}

public struct SettlementDetailScreen: View {
    public let container: AppContainer
    public let settlementId: Int64

    @State private var vm: SettlementsViewModel

    public init(container: AppContainer, settlementId: Int64) {
        self.container = container
        self.settlementId = settlementId
        self._vm = State(initialValue: SettlementsViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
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
                if vm.loading && vm.detail == nil {
                    LoadingSkeletonView(rows: 4)
                } else if let s = vm.detail {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(s.title).font(GrTypography.titleMedium)
                        Text("\(s.event.title) · \(Money.rm(s.totalCents))")
                            .font(GrTypography.subheadline)
                            .foregroundStyle(GrColors.primary)
                        Text("\(L10n.tr("settlement_payee", lang: lang)): \(s.payeeName) (\(s.payeeAccount))")
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.muted)
                        if s.canManage {
                            HStack(spacing: 10) {
                                if s.status == "draft" {
                                    Button(L10n.tr("settlement_publish", lang: lang)) {
                                        Task { await vm.publish(id: s.id) }
                                    }
                                    .buttonStyle(GrPrimaryButtonStyle())
                                }
                                if s.status == "published" {
                                    Button(L10n.tr("settlement_close", lang: lang)) {
                                        Task { await vm.close(id: s.id) }
                                    }
                                    .buttonStyle(GrOutlineButtonStyle())
                                }
                            }
                            .disabled(vm.busy)
                        }
                    }
                    .grCard()

                    VStack(alignment: .leading, spacing: 10) {
                        Text(L10n.tr("settlement_shares", lang: lang))
                            .font(GrTypography.label)
                            .foregroundStyle(GrColors.muted)
                        ForEach(s.shares) { share in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(share.name).font(GrTypography.bodyMedium)
                                    Text("\(Money.rm(share.amountCents)) · \(share.status)")
                                        .font(GrTypography.caption)
                                        .foregroundStyle(GrColors.muted)
                                }
                                Spacer()
                                if s.canManage && share.status == "pending_verify" {
                                    Button(L10n.tr("common_approve", lang: lang)) {
                                        Task { await vm.verifyShare(settlementId: s.id, shareId: share.id, action: "confirm") }
                                    }
                                    .font(GrTypography.caption.weight(.semibold))
                                    .foregroundStyle(GrColors.primary)
                                }
                            }
                        }
                    }
                    .grCard()
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("profile_settlements", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .task { await vm.loadDetail(id: settlementId) }
    }
}

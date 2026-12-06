import GraceRideKit
import PhotosUI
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
                        if let fileId = item.receiptFileId, fileId > 0 {
                            VStack(alignment: .leading, spacing: 6) {
                                Text(L10n.tr("reimb_receipt_label", lang: lang))
                                    .font(GrTypography.caption)
                                    .foregroundStyle(GrColors.muted)
                                AuthenticatedRemoteImage(fileId: fileId, container: container, contentMode: .fit) {
                                    ProgressView().frame(maxWidth: .infinity, minHeight: 120)
                                }
                                .frame(maxHeight: 240)
                                .clipShape(RoundedRectangle(cornerRadius: 10))
                            }
                            .padding(.top, 4)
                        }
                    }
                    .grCard()

                    let blocked = item.needsMakerCheckerBlock(me: me)
                    if blocked && (item.status == "pending" || item.status == "approved") && (me?.can("admin_reimb_review", act: "update") == true || me?.can("admin_reimb_pay", act: "update") == true) {
                        CalloutBanner(
                            tone: .info,
                            icon: "shield.lefthalf.filled",
                            text: L10n.tr("reimb_maker_checker_blocked", lang: lang)
                        )
                    }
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
    @State private var kind = "grab"
    @State private var selectedPhoto: PhotosPickerItem?
    @State private var receiptFileId: Int64?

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
                    Picker(L10n.tr("reimb_kind_label", lang: lang), selection: $kind) {
                        Text(L10n.tr("reimb_kind_grab", lang: lang)).tag("grab")
                        Text(L10n.tr("reimb_kind_mileage", lang: lang)).tag("mileage")
                        Text(L10n.tr("reimb_kind_other", lang: lang)).tag("other")
                    }
                    .pickerStyle(.segmented)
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

                    PhotosPicker(selection: $selectedPhoto, matching: .images) {
                        Label(
                            L10n.tr(receiptFileId != nil ? "reimb_receipt_replace" : "reimb_receipt_upload", lang: lang),
                            systemImage: receiptFileId != nil ? "checkmark.circle.fill" : "photo.badge.plus"
                        )
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(GrOutlineButtonStyle())
                    .onChange(of: selectedPhoto) { _, item in
                        guard let item else { return }
                        Task {
                            if let prep = try? await ImageUploadPrep.prepare(from: item, prefix: "receipt"),
                               let fid = await vm.uploadReceipt(data: prep.data, filename: prep.fileName, mime: prep.mimeType) {
                                receiptFileId = fid
                            }
                        }
                    }

                    if let fid = receiptFileId {
                        AuthenticatedRemoteImage(fileId: fid, container: container, contentMode: .fit) {
                            ProgressView().frame(maxWidth: .infinity, minHeight: 100)
                        }
                        .frame(maxHeight: 180)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    }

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
                                receiptFileId: receiptFileId,
                                payeeName: payeeName,
                                payeePhone: payeePhone,
                                kind: kind,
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
        .toolbar {
            let me = container.auth.me
            if me?.can("settlements", act: "create") == true || me?.can("admin_bills", act: "create") == true {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        onNavigate(.settlementNew(eventId: nil))
                    } label: {
                        Image(systemName: "plus")
                    }
                    .accessibilityLabel(L10n.tr("settlement_new_title", lang: lang))
                }
            }
        }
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

private struct SettlementLineDraft: Identifiable {
    let id = UUID()
    var label: String = ""
    var amountRm: String = ""
}

public struct SettlementFormScreen: View {
    public let container: AppContainer
    public let eventId: Int64?
    public let onCreated: (Int64) -> Void

    @State private var vm: SettlementsViewModel
    @State private var selectedEventId: Int64?
    @State private var events: [EventItem] = []
    @State private var signups: [EventSignupDto] = []
    @State private var selectedUserIds: Set<Int64> = []
    @State private var customAmounts: [Int64: String] = [:]
    @State private var title: String = ""
    @State private var items: [SettlementLineDraft] = [SettlementLineDraft()]
    @State private var subsidyRm: String = ""
    @State private var splitMode: String = "equal"
    @State private var payeeName: String = ""
    @State private var payeeAccount: String = ""
    @State private var loadingEvents: Bool = false
    @State private var localError: String?

    public init(container: AppContainer, eventId: Int64? = nil, onCreated: @escaping (Int64) -> Void) {
        self.container = container
        self.eventId = eventId
        self.onCreated = onCreated
        self._vm = State(initialValue: SettlementsViewModel(container: container))
        self._selectedEventId = State(initialValue: eventId)
    }

    public var body: some View {
        let lang = container.lang
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let err = localError ?? vm.error {
                    ErrorBannerView(message: err, onDismiss: {
                        localError = nil
                        vm.clearBanner()
                    })
                }

                VStack(alignment: .leading, spacing: 10) {
                    Text(L10n.tr("settlement_event_label", lang: lang))
                        .font(GrTypography.label)
                        .foregroundStyle(GrColors.muted)
                    if loadingEvents && events.isEmpty {
                        ProgressView()
                    } else if !events.isEmpty {
                        Picker(L10n.tr("settlement_event_label", lang: lang), selection: $selectedEventId) {
                            ForEach(events) { ev in
                                Text(ev.title).tag(Optional(ev.id))
                            }
                        }
                        .pickerStyle(.menu)
                    } else if let evId = selectedEventId {
                        Text("#\(evId)").font(GrTypography.bodyMedium)
                    }

                    TextField(L10n.tr("settlement_title_label", lang: lang), text: $title)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                }
                .grCard()

                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Text(L10n.tr("settlement_items_label", lang: lang))
                            .font(GrTypography.label)
                            .foregroundStyle(GrColors.muted)
                        Spacer()
                        Button(L10n.tr("settlement_add_item", lang: lang)) {
                            items.append(SettlementLineDraft())
                        }
                        .font(GrTypography.caption.weight(.semibold))
                    }
                    ForEach($items) { $item in
                        HStack(spacing: 8) {
                            TextField(L10n.tr("settlement_item_label", lang: lang), text: $item.label)
                                .padding(10)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 10))
                            TextField("0.00", text: $item.amountRm)
                                .keyboardType(.decimalPad)
                                .frame(width: 96)
                                .padding(10)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 10))
                            if items.count > 1 {
                                Button(role: .destructive) {
                                    items.removeAll { $0.id == item.id }
                                } label: {
                                    Image(systemName: "trash")
                                }
                            }
                        }
                    }
                    TextField(L10n.tr("settlement_subsidy_label", lang: lang), text: $subsidyRm)
                        .keyboardType(.decimalPad)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                }
                .grCard()

                VStack(alignment: .leading, spacing: 10) {
                    Text(L10n.tr("settlement_split_mode", lang: lang))
                        .font(GrTypography.label)
                        .foregroundStyle(GrColors.muted)
                    Picker("", selection: $splitMode) {
                        Text(L10n.tr("settlement_split_equal", lang: lang)).tag("equal")
                        Text(L10n.tr("settlement_split_custom", lang: lang)).tag("custom")
                    }
                    .pickerStyle(.segmented)

                    Text(L10n.tr("settlement_participants_label", lang: lang))
                        .font(GrTypography.label)
                        .foregroundStyle(GrColors.muted)
                        .padding(.top, 4)

                    if signups.isEmpty {
                        Text("—")
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.muted)
                    } else {
                        ForEach(signups) { person in
                            let checked = selectedUserIds.contains(person.userId)
                            HStack {
                                Toggle(isOn: Binding(
                                    get: { checked },
                                    set: { next in
                                        if next {
                                            selectedUserIds.insert(person.userId)
                                        } else {
                                            selectedUserIds.remove(person.userId)
                                        }
                                    }
                                )) {
                                    Text(person.name).font(GrTypography.bodyMedium)
                                }
                                if checked && splitMode == "custom" {
                                    TextField("0.00", text: Binding(
                                        get: { customAmounts[person.userId] ?? "" },
                                        set: { customAmounts[person.userId] = $0 }
                                    ))
                                    .keyboardType(.decimalPad)
                                    .frame(width: 88)
                                    .padding(8)
                                    .background(GrColors.surface2)
                                    .clipShape(RoundedRectangle(cornerRadius: 8))
                                }
                            }
                        }
                    }
                }
                .grCard()

                VStack(alignment: .leading, spacing: 10) {
                    Text(L10n.tr("settlement_payee", lang: lang))
                        .font(GrTypography.label)
                        .foregroundStyle(GrColors.muted)
                    TextField(L10n.tr("settlement_payee_name", lang: lang), text: $payeeName)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                    TextField(L10n.tr("settlement_payee_account", lang: lang), text: $payeeAccount)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 10))

                    Button {
                        Task { await submit() }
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
        .navigationTitle(L10n.tr("settlement_new_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            if payeeName.isEmpty, let me = container.auth.me {
                payeeName = me.name
                payeeAccount = me.phone
            }
        }
        .task { await loadInitial() }
        .onChange(of: selectedEventId) { _, next in
            if let next {
                Task { await loadSignups(eventId: next) }
            }
        }
    }

    private func parseCents(_ raw: String) -> Int64? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let dec = Double(trimmed), dec >= 0 else { return nil }
        return Int64((dec * 100.0).rounded())
    }

    private func loadInitial() async {
        loadingEvents = true
        defer { loadingEvents = false }
        let managing = (try? await container.events.managing()) ?? []
        let upcoming = (try? await container.events.upcoming()) ?? []
        var merged: [EventItem] = []
        var seen = Set<Int64>()
        for ev in managing + upcoming where seen.insert(ev.id).inserted {
            if ev.status != "draft" && ev.status != "cancelled" {
                merged.append(ev)
            }
        }
        events = merged
        if selectedEventId == nil {
            selectedEventId = merged.first?.id
        }
        if let evId = selectedEventId {
            await loadSignups(eventId: evId)
        }
    }

    private func loadSignups(eventId: Int64) async {
        let loaded = (try? await container.events.signups(id: eventId)) ?? []
        signups = loaded.filter { $0.status == "going" }
        selectedUserIds = Set(signups.map(\.userId))
    }

    private func submit() async {
        localError = nil
        guard let evId = selectedEventId else {
            localError = "Event is required"
            return
        }
        let cleanTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let reqItems: [SettlementItemInReq] = items.compactMap { draft in
            let lbl = draft.label.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !lbl.isEmpty, let cents = parseCents(draft.amountRm), cents > 0 else { return nil }
            return SettlementItemInReq(label: lbl, amountCents: cents)
        }
        let participants: [SettlementParticipantInReq] = signups
            .filter { selectedUserIds.contains($0.userId) }
            .map { person in
                let custom = splitMode == "custom" ? parseCents(customAmounts[person.userId] ?? "") : nil
                return SettlementParticipantInReq(userId: person.userId, amountCents: custom)
            }
        guard !cleanTitle.isEmpty, !reqItems.isEmpty, !participants.isEmpty else {
            localError = "Title, line items, and participants are required"
            return
        }
        let subsidy = parseCents(subsidyRm)
        if let createdId = await vm.createSettlement(
            eventId: evId,
            title: cleanTitle,
            items: reqItems,
            subsidyCents: subsidy,
            splitMode: splitMode,
            participants: participants,
            payeeName: payeeName.trimmingCharacters(in: .whitespacesAndNewlines),
            payeeAccount: payeeAccount.trimmingCharacters(in: .whitespacesAndNewlines)
        ) {
            onCreated(createdId)
        }
    }
}

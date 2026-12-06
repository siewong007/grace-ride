import Charts
import GraceRideKit
import SwiftUI

public struct HelpCenterScreen: View {
    public let container: AppContainer
    public let onNavigate: (AppRoute) -> Void

    @State private var vm: HelpCenterViewModel
    @State private var showNewTicket = false
    @State private var subject = ""
    @State private var bodyText = ""

    public init(container: AppContainer, onNavigate: @escaping (AppRoute) -> Void) {
        self.container = container
        self.onNavigate = onNavigate
        self._vm = State(initialValue: HelpCenterViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        let isStaff = container.auth.me?.can("admin_help") == true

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

                if vm.loading && vm.guides.isEmpty && vm.tickets.isEmpty {
                    LoadingSkeletonView(rows: 4)
                } else {
                    if !vm.guides.isEmpty {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(L10n.tr("help_guides_title", lang: lang))
                                .font(GrTypography.label)
                                .foregroundStyle(GrColors.muted)
                            ForEach(vm.guides) { g in
                                Button {
                                    onNavigate(.guideDetail(key: g.slug.isEmpty ? String(g.id) : g.slug))
                                } label: {
                                    HStack {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(lang == "zh" ? g.titleZh : g.titleEn)
                                                .font(GrTypography.bodyMedium)
                                                .foregroundStyle(GrColors.text)
                                            Text(lang == "zh" ? g.summaryZh : g.summaryEn)
                                                .font(GrTypography.caption)
                                                .foregroundStyle(GrColors.muted)
                                                .lineLimit(2)
                                        }
                                        Spacer()
                                        Image(systemName: "chevron.right").foregroundStyle(GrColors.muted)
                                    }
                                    .padding(.vertical, 4)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .grCard()
                    }

                    VStack(alignment: .leading, spacing: 10) {
                        Text(L10n.tr("help_tickets_title", lang: lang))
                            .font(GrTypography.label)
                            .foregroundStyle(GrColors.muted)
                        if vm.tickets.isEmpty {
                            Text(L10n.tr("help_tickets_empty", lang: lang))
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                        } else {
                            ForEach(vm.tickets) { t in
                                Button {
                                    onNavigate(.ticketDetail(id: t.id))
                                } label: {
                                    HStack {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(t.subject).font(GrTypography.bodyMedium).foregroundStyle(GrColors.text)
                                            Text("\(t.status) · \(KlTime.display(t.updatedAt, lang: lang))")
                                                .font(GrTypography.caption)
                                                .foregroundStyle(GrColors.muted)
                                        }
                                        Spacer()
                                        Image(systemName: "chevron.right").foregroundStyle(GrColors.muted)
                                    }
                                    .padding(.vertical, 4)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                    .grCard()
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("profile_help", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { showNewTicket = true } label: { Image(systemName: "plus") }
            }
        }
        .refreshable { await vm.loadAll(staffAll: isStaff) }
        .task { await vm.loadAll(staffAll: isStaff) }
        .sheet(isPresented: $showNewTicket) {
            NavigationStack {
                VStack(alignment: .leading, spacing: 12) {
                    TextField(L10n.tr("help_ticket_subject", lang: lang), text: $subject)
                        .padding(10)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    TextEditor(text: $bodyText)
                        .frame(minHeight: 140)
                        .padding(8)
                        .background(GrColors.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                    Button {
                        let s = subject
                        let b = bodyText
                        Task {
                            if await vm.createTicket(subject: s, body: b) != nil {
                                subject = ""
                                bodyText = ""
                                showNewTicket = false
                            }
                        }
                    } label: {
                        Text(L10n.tr("common_submit", lang: lang)).frame(maxWidth: .infinity)
                    }
                    .buttonStyle(GrPrimaryButtonStyle())
                    .disabled(vm.busy || subject.trimmingCharacters(in: .whitespaces).isEmpty || bodyText.trimmingCharacters(in: .whitespaces).isEmpty)
                    Spacer()
                }
                .padding()
                .navigationTitle(L10n.tr("help_new_ticket", lang: lang))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(L10n.tr("common_cancel", lang: lang)) { showNewTicket = false }
                    }
                }
            }
        }
    }
}

public struct GuideDetailScreen: View {
    public let container: AppContainer
    public let guideKey: String

    @State private var vm: HelpCenterViewModel

    public init(container: AppContainer, guideKey: String) {
        self.container = container
        self.guideKey = guideKey
        self._vm = State(initialValue: HelpCenterViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if vm.loading && vm.selectedGuide == nil {
                    LoadingSkeletonView(rows: 4)
                } else if let guide = vm.selectedGuide {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(lang == "zh" ? guide.titleZh : guide.titleEn).font(GrTypography.titleMedium)
                        Text(lang == "zh" ? guide.summaryZh : guide.summaryEn)
                            .font(GrTypography.subheadline)
                            .foregroundStyle(GrColors.muted)
                    }
                    .grCard()

                    ForEach(Array(guide.steps.enumerated()), id: \.offset) { idx, step in
                        VStack(alignment: .leading, spacing: 6) {
                            Text("\(idx + 1). \(lang == "zh" ? step.titleZh : step.titleEn)")
                                .font(GrTypography.titleSmall)
                            Text(lang == "zh" ? step.bodyZh : step.bodyEn)
                                .font(GrTypography.body)
                            if let note = lang == "zh" ? step.noteZh : step.noteEn, !note.isEmpty {
                                Text(note)
                                    .font(GrTypography.caption)
                                    .foregroundStyle(GrColors.primary)
                            }
                        }
                        .grCard()
                    }

                    HStack(spacing: 12) {
                        Button {
                            Task { await vm.sendGuideFeedback(id: guide.id, helpful: true, key: guideKey) }
                        } label: {
                            Label(L10n.tr("help_helpful_yes", lang: lang), systemImage: "hand.thumbsup")
                        }
                        .buttonStyle(GrOutlineButtonStyle())

                        Button {
                            Task { await vm.sendGuideFeedback(id: guide.id, helpful: false, key: guideKey) }
                        } label: {
                            Label(L10n.tr("help_helpful_no", lang: lang), systemImage: "hand.thumbsdown")
                        }
                        .buttonStyle(GrOutlineButtonStyle())
                    }
                    .disabled(vm.busy)
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("help_guides_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .task { await vm.loadGuide(key: guideKey) }
    }
}

public struct TicketDetailScreen: View {
    public let container: AppContainer
    public let ticketId: Int64

    @State private var vm: HelpCenterViewModel
    @State private var replyText = ""

    public init(container: AppContainer, ticketId: Int64) {
        self.container = container
        self.ticketId = ticketId
        self._vm = State(initialValue: HelpCenterViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let err = vm.error {
                    ErrorBannerView(message: err, onDismiss: { vm.clearBanner() })
                }
                if vm.loading && vm.selectedTicket == nil {
                    LoadingSkeletonView(rows: 4)
                } else if let ticket = vm.selectedTicket {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(ticket.subject).font(GrTypography.titleMedium)
                        Text(ticket.status).font(GrTypography.caption).foregroundStyle(GrColors.primary)
                    }
                    .grCard()

                    ForEach(ticket.replies) { reply in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(reply.name).font(GrTypography.label)
                                Spacer()
                                Text(KlTime.display(reply.createdAt, lang: lang))
                                    .font(GrTypography.caption)
                                    .foregroundStyle(GrColors.muted)
                            }
                            Text(reply.body).font(GrTypography.body)
                        }
                        .grCard()
                    }

                    if ticket.status != "closed" {
                        VStack(alignment: .leading, spacing: 10) {
                            TextField(L10n.tr("help_reply_placeholder", lang: lang), text: $replyText)
                                .padding(10)
                                .background(GrColors.surface2)
                                .clipShape(RoundedRectangle(cornerRadius: 8))
                            Button(L10n.tr("common_send", lang: lang)) {
                                let text = replyText
                                Task {
                                    if await vm.replyTicket(id: ticket.id, body: text) {
                                        replyText = ""
                                    }
                                }
                            }
                            .buttonStyle(GrPrimaryButtonStyle())
                            .disabled(vm.busy || replyText.trimmingCharacters(in: .whitespaces).isEmpty)

                            Button(L10n.tr("help_close_ticket", lang: lang)) {
                                Task { await vm.setTicketClosed(id: ticket.id, closed: true) }
                            }
                            .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                            .disabled(vm.busy)
                        }
                        .grCard()
                    } else {
                        Button(L10n.tr("help_reopen_ticket", lang: lang)) {
                            Task { await vm.setTicketClosed(id: ticket.id, closed: false) }
                        }
                        .buttonStyle(GrOutlineButtonStyle())
                        .disabled(vm.busy)
                        .grCard()
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("help_tickets_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .task { await vm.loadTicket(id: ticketId) }
    }
}

public struct ReportScreen: View {
    public let container: AppContainer

    @State private var vm: MonthlyReportViewModel

    public init(container: AppContainer) {
        self.container = container
        self._vm = State(initialValue: MonthlyReportViewModel(container: container))
    }

    public var body: some View {
        let lang = container.lang
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Picker("", selection: $vm.range) {
                    Text(L10n.tr("report_range_month", lang: lang)).tag("monthly")
                    Text(L10n.tr("report_range_year", lang: lang)).tag("yearly")
                }
                .pickerStyle(.segmented)
                .onChange(of: vm.range) { _, _ in
                    Task { await vm.load() }
                }

                if let err = vm.error {
                    ErrorBannerView(message: err)
                }

                if vm.loading && vm.report == nil {
                    LoadingSkeletonView(rows: 4)
                } else if let rep = vm.report {
                    HStack {
                        Button {
                            vm.month = Self.shiftMonth(vm.month ?? rep.month, delta: -1)
                            Task { await vm.load() }
                        } label: {
                            Image(systemName: "chevron.left")
                        }
                        .grMinTouchTarget()
                        Spacer()
                        Text(rep.month).font(GrTypography.titleSmall)
                        Spacer()
                        Button {
                            vm.month = Self.shiftMonth(vm.month ?? rep.month, delta: 1)
                            Task { await vm.load() }
                        } label: {
                            Image(systemName: "chevron.right")
                        }
                        .grMinTouchTarget()
                    }
                    .grCard()

                    VStack(alignment: .leading, spacing: 8) {
                        Text(rep.user.name).font(GrTypography.titleMedium)
                        Text("\(rep.periodStart) – \(rep.periodEndInclusive ?? rep.periodEnd)")
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.muted)
                        Divider()
                        if let d = rep.ridesDriven { stat(L10n.tr("report_rides_driven", lang: lang), "\(d)") }
                        if let r = rep.ridesReceived { stat(L10n.tr("report_rides_received", lang: lang), "\(r)") }
                        if let e = rep.eventsAttended { stat(L10n.tr("report_events_attended", lang: lang), "\(e)") }
                        if let km = rep.distanceKm { stat(L10n.tr("report_distance_km", lang: lang), "\(km) km") }
                        if let cents = rep.reimbursementCents { stat(L10n.tr("report_reimb_total", lang: lang), Money.rm(cents)) }
                        if let paid = rep.costsPaidCents { stat(L10n.tr("report_costs_paid", lang: lang), Money.rm(paid)) }
                    }
                    .grCard()

                    let bars = Self.chartBars(rep: rep, lang: lang)
                    if !bars.isEmpty {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(L10n.tr("report_chart_title", lang: lang))
                                .font(GrTypography.label)
                                .foregroundStyle(GrColors.muted)
                            Chart(bars, id: \.label) { bar in
                                BarMark(
                                    x: .value("Category", bar.label),
                                    y: .value("Count", bar.value)
                                )
                                .foregroundStyle(GrColors.primary)
                            }
                            .frame(height: 160)
                        }
                        .grCard()
                    }

                    ShareLink(item: Self.csvSummary(rep: rep)) {
                        Label(L10n.tr("report_export_csv", lang: lang), systemImage: "square.and.arrow.up")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(GrOutlineButtonStyle())
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("profile_report", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await vm.load() }
        .task { await vm.load() }
    }

    private func stat(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label).font(GrTypography.subheadline).foregroundStyle(GrColors.muted)
            Spacer()
            Text(value).font(GrTypography.label)
        }
    }

    private struct ChartDatum {
        let label: String
        let value: Int64
    }

    private static func chartBars(rep: MonthReportDto, lang: String) -> [ChartDatum] {
        var out: [ChartDatum] = []
        if let d = rep.ridesDriven { out.append(ChartDatum(label: L10n.tr("report_rides_driven", lang: lang), value: d)) }
        if let r = rep.ridesReceived { out.append(ChartDatum(label: L10n.tr("report_rides_received", lang: lang), value: r)) }
        if let e = rep.eventsAttended { out.append(ChartDatum(label: L10n.tr("report_events_attended", lang: lang), value: e)) }
        return out
    }

    private static func shiftMonth(_ ym: String, delta: Int) -> String {
        let parts = ym.split(separator: "-")
        guard parts.count == 2, let y = Int(parts[0]), let m = Int(parts[1]) else { return ym }
        var total = y * 12 + (m - 1) + delta
        if total < 2000 * 12 { total = 2000 * 12 }
        return String(format: "%04d-%02d", total / 12, (total % 12) + 1)
    }

    private static func csvSummary(rep: MonthReportDto) -> String {
        var rows = ["metric,value", "month,\(rep.month)", "member,\"\(rep.user.name.replacingOccurrences(of: "\"", with: "\"\""))\""]
        if let d = rep.ridesDriven { rows.append("rides_driven,\(d)") }
        if let r = rep.ridesReceived { rows.append("rides_received,\(r)") }
        if let e = rep.eventsAttended { rows.append("events_attended,\(e)") }
        if let km = rep.distanceKm { rows.append("distance_km,\(km)") }
        if let c = rep.reimbursementCents { rows.append("reimbursement_cents,\(c)") }
        return rows.joined(separator: "\n")
    }
}

public struct PasskeyResetsScreen: View {
    public let container: AppContainer

    @State private var vm: PasskeyResetsViewModel

    public init(container: AppContainer) {
        self.container = container
        self._vm = State(initialValue: PasskeyResetsViewModel(container: container))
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
                if let link = vm.issuedLinkURL, let url = URL(string: link) {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(link).font(GrTypography.caption)
                        ShareLink(item: url) {
                            Label(L10n.tr("family_share_invite", lang: lang), systemImage: "square.and.arrow.up")
                        }
                        .buttonStyle(GrOutlineButtonStyle())
                    }
                    .grCard()
                }
                if let err = vm.error {
                    ErrorBannerView(message: err, onDismiss: { vm.clearBanner() })
                }

                if vm.loading && vm.requests.isEmpty {
                    LoadingSkeletonView(rows: 3)
                } else if vm.requests.isEmpty {
                    EmptyStateCard(systemImage: "key", title: L10n.tr("recovery_empty", lang: lang))
                } else {
                    ForEach(vm.requests) { req in
                        VStack(alignment: .leading, spacing: 8) {
                            Text(req.name ?? req.email).font(GrTypography.bodyMedium)
                            Text(req.email).font(GrTypography.caption).foregroundStyle(GrColors.muted)
                            if !req.reason.isEmpty {
                                Text(req.reason).font(GrTypography.subheadline)
                            }
                            if req.status == "pending" {
                                HStack(spacing: 10) {
                                    Button(L10n.tr("common_approve", lang: lang)) {
                                        Task { await vm.approve(id: req.id) }
                                    }
                                    .buttonStyle(GrPrimaryButtonStyle())
                                    .disabled(vm.busy)

                                    Button(L10n.tr("common_reject", lang: lang)) {
                                        Task { await vm.reject(id: req.id) }
                                    }
                                    .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                                    .disabled(vm.busy)
                                }
                            } else {
                                Text(req.status).font(GrTypography.badge).foregroundStyle(GrColors.muted)
                            }
                        }
                        .grCard()
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("profile_web_passkey_resets", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await vm.load() }
        .task { await vm.load() }
    }
}

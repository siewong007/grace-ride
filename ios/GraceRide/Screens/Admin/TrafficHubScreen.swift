import GraceRideKit
import SwiftUI

public struct TrafficHubScreen: View {
    public let container: AppContainer
    public let onNavigate: (AppRoute) -> Void

    @State private var tab = 0
    @State private var loading = false
    @State private var busy = false
    @State private var error: String?
    @State private var message: String?

    @State private var dashboard: AdminDashboardSummary?
    @State private var unmatched: Unmatched24hDto?
    @State private var rides: [Ride] = []
    @State private var statusFilter = ""
    @State private var liveDrivers: AdminLiveDriversDto?
    @State private var plans: [TrafficEventPlanItemDto] = []
    @State private var selectedPlan: AdminPlanData?
    @State private var draftAssign: [Int64: Int64?] = [:]

    public init(container: AppContainer, onNavigate: @escaping (AppRoute) -> Void) {
        self.container = container
        self.onNavigate = onNavigate
    }

    public var body: some View {
        let lang = container.lang

        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Picker("", selection: $tab) {
                    Text(L10n.tr("traffic_tab_overview", lang: lang)).tag(0)
                    Text(L10n.tr("traffic_tab_rides", lang: lang)).tag(1)
                    Text(L10n.tr("traffic_tab_live", lang: lang)).tag(2)
                    Text(L10n.tr("traffic_tab_plans", lang: lang)).tag(3)
                }
                .pickerStyle(.segmented)
                .onChange(of: tab) { _, _ in
                    Task { await loadCurrentTab() }
                }

                if let message {
                    CalloutBanner(tone: .success, icon: "checkmark.circle.fill", text: message) { self.message = nil }
                }
                if let error {
                    ErrorBannerView(message: error) { self.error = nil }
                }

                if loading {
                    LoadingSkeletonView(rows: 4)
                } else {
                    switch tab {
                    case 0: overviewSection(lang: lang)
                    case 1: ridesSection(lang: lang)
                    case 2: liveSection(lang: lang)
                    default: plansSection(lang: lang)
                    }
                }
            }
            .padding()
        }
        .background(GrColors.bg.ignoresSafeArea())
        .navigationTitle(L10n.tr("traffic_hub_title", lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await loadCurrentTab() }
        .task { await loadCurrentTab() }
    }

    @ViewBuilder
    private func overviewSection(lang: String) -> some View {
        if let d = dashboard {
            VStack(alignment: .leading, spacing: 8) {
                Text(L10n.tr("traffic_today_stats", lang: lang)).font(GrTypography.label).foregroundStyle(GrColors.muted)
                statRow(L10n.tr("traffic_today_total", lang: lang), "\(d.todayTotal)")
                statRow(L10n.tr("traffic_today_confirmed", lang: lang), "\(d.todayConfirmed)")
                statRow(L10n.tr("traffic_pending_approval", lang: lang), "\(d.pendingApproval)")
                statRow(L10n.tr("traffic_no_driver", lang: lang), "\(d.noDriver)")
                statRow(L10n.tr("traffic_needs_attention", lang: lang), "\(d.needsAttention)")
                statRow(L10n.tr("traffic_live_drivers", lang: lang), "\(d.liveDrivers)")
            }
            .grCard()
        }

        if let u = unmatched, u.total > 0 {
            VStack(alignment: .leading, spacing: 8) {
                Label(L10n.tr("traffic_unmatched_24h", lang: lang, u.total), systemImage: "exclamationmark.triangle.fill")
                    .font(GrTypography.titleSmall)
                    .foregroundStyle(GrColors.warning)
                ForEach(u.byGroup, id: \.groupName) { g in
                    HStack {
                        Text(g.groupName).font(GrTypography.bodyMedium)
                        Spacer()
                        Text("\(g.count)").font(GrTypography.label)
                    }
                }
            }
            .grCard()
        }
    }

    @ViewBuilder
    private func ridesSection(lang: String) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                filterChip("", L10n.tr("common_all", lang: lang))
                filterChip("pending_approval", L10n.tr("ride_status_pending_approval", lang: lang))
                filterChip("pending_driver", L10n.tr("ride_status_pending_driver", lang: lang))
                filterChip("confirmed", L10n.tr("ride_status_confirmed", lang: lang))
                filterChip("in_progress", L10n.tr("ride_status_in_progress", lang: lang))
            }
        }
        if rides.isEmpty {
            EmptyStateCard(systemImage: "car", title: L10n.tr("rides_empty", lang: lang))
        } else {
            ForEach(rides) { r in
                Button {
                    onNavigate(.rideDetail(id: r.id, justBooked: false))
                } label: {
                    HStack {
                        VStack(alignment: .leading, spacing: 3) {
                            Text("\(r.passenger.name) → \(r.destination)")
                                .font(GrTypography.bodyMedium)
                                .foregroundStyle(GrColors.text)
                            Text("\(KlTime.display(r.pickupAt, lang: lang)) · \(r.area.name)")
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                        }
                        Spacer()
                        RideStatusBadge(status: r.status, lang: lang)
                    }
                    .grCard()
                }
                .buttonStyle(.plain)
            }
        }
    }

    @ViewBuilder
    private func liveSection(lang: String) -> some View {
        if let live = liveDrivers, !live.drivers.isEmpty {
            ForEach(live.drivers) { drv in
                HStack {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(drv.name).font(GrTypography.bodyMedium)
                        if let lat = drv.lat, let lng = drv.lng {
                            Text(String(format: "%.4f, %.4f", lat, lng))
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                        }
                    }
                    Spacer()
                    if let ts = drv.updatedAt {
                        Text(KlTime.displayTime(ts)).font(GrTypography.caption).foregroundStyle(GrColors.primary)
                    }
                }
                .grCard()
            }
        } else {
            EmptyStateCard(systemImage: "location.slash", title: L10n.tr("traffic_no_live_drivers", lang: lang))
        }
    }

    @ViewBuilder
    private func plansSection(lang: String) -> some View {
        if let plan = selectedPlan {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Button(L10n.tr("a11y_back", lang: lang)) { selectedPlan = nil }
                    Spacer()
                    if container.isFeatureEnabled("feature.auto_arrange") {
                        Button(L10n.tr("plan_auto_arrange", lang: lang)) {
                            Task { await runAutoArrange(plan: plan, lang: lang) }
                        }
                        .disabled(busy)
                    }
                    if plan.canApprove {
                        Button(L10n.tr("plan_apply", lang: lang)) {
                            Task { await applyPlan(plan: plan, lang: lang) }
                        }
                        .buttonStyle(GrPrimaryButtonStyle())
                        .disabled(busy)
                    }
                }
                Text(plan.event.title).font(GrTypography.titleSmall)
                ForEach(plan.rides) { r in
                    VStack(alignment: .leading, spacing: 6) {
                        Text("\(r.passenger.name) · \(r.area.name) · \(r.seats) seats")
                            .font(GrTypography.bodyMedium)
                        Picker(L10n.tr("ride_driver", lang: lang), selection: Binding(
                            get: { draftAssign[r.id] ?? r.driverId },
                            set: { draftAssign[r.id] = $0 }
                        )) {
                            Text("-").tag(Int64?.none)
                            ForEach(plan.drivers) { drv in
                                Text("\(drv.name) (cap \(drv.cap))").tag(Int64?.some(drv.id))
                            }
                        }
                        .pickerStyle(.menu)
                    }
                    .grCard()
                }
            }
        } else if plans.isEmpty {
            EmptyStateCard(systemImage: "calendar", title: L10n.tr("events_empty", lang: lang))
        } else {
            ForEach(plans) { p in
                Button {
                    Task { await openPlan(eventId: p.id) }
                } label: {
                    HStack {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(p.title).font(GrTypography.bodyMedium).foregroundStyle(GrColors.text)
                            Text("\(KlTime.display(p.startsAt, lang: lang)) · \(p.unassignedCount)/\(p.rideCount) unassigned")
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                        }
                        Spacer()
                        Image(systemName: "chevron.right").foregroundStyle(GrColors.muted)
                    }
                    .grCard()
                }
                .buttonStyle(.plain)
            }
        }
    }

    private func filterChip(_ value: String, _ label: String) -> some View {
        Button(label) {
            statusFilter = value
            Task { await loadCurrentTab() }
        }
        .font(GrTypography.caption.weight(.semibold))
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(Capsule().fill(statusFilter == value ? GrColors.primary : GrColors.surface2))
        .foregroundStyle(statusFilter == value ? GrColors.primaryInk : GrColors.text)
    }

    private func statRow(_ k: String, _ v: String) -> some View {
        HStack {
            Text(k).font(GrTypography.subheadline).foregroundStyle(GrColors.muted)
            Spacer()
            Text(v).font(GrTypography.label)
        }
    }

    private func loadCurrentTab() async {
        loading = true
        error = nil
        defer { loading = false }
        do {
            switch tab {
            case 0:
                dashboard = try await container.api.adminDashboard()
                unmatched = try? await container.api.trafficUnmatched24h()
            case 1:
                let res = try await container.api.adminRides(status: statusFilter.isEmpty ? nil : statusFilter, page: 1, limit: 40)
                rides = res.items
            case 2:
                liveDrivers = try await container.api.adminLive()
            default:
                plans = try await container.api.trafficPlans()
            }
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func openPlan(eventId: Int64) async {
        loading = true
        error = nil
        defer { loading = false }
        do {
            let p = try await container.api.eventPlan(id: eventId)
            selectedPlan = p
            draftAssign = Dictionary(uniqueKeysWithValues: p.rides.map { ($0.id, $0.driverId) })
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func runAutoArrange(plan: AdminPlanData, lang: String) async {
        busy = true
        error = nil
        defer { busy = false }
        do {
            let payload = ArrangePlanReq(
                assignments: Dictionary(uniqueKeysWithValues: draftAssign.map { ("\($0.key)", $0.value) })
            )
            let res = try await container.api.arrangeEventPlan(id: plan.event.id, payload)
            for p in res.placed {
                draftAssign[p.rideId] = p.driverId
            }
            message = L10n.tr("plan_auto_arrange_done", lang: lang, Int64(res.placed.count))
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func applyPlan(plan: AdminPlanData, lang: String) async {
        busy = true
        error = nil
        defer { busy = false }
        do {
            let changes = plan.rides.compactMap { ride -> PlanChangeDto? in
                let target = draftAssign[ride.id] ?? ride.driverId
                guard target != ride.driverId else { return nil }
                return PlanChangeDto(rideId: ride.id, fromDriverId: ride.driverId, driverId: target)
            }
            _ = try await container.api.applyEventPlan(id: plan.event.id, AdminPlanApplyReq(changes: changes))
            message = L10n.tr("plan_applied_done", lang: lang)
            await openPlan(eventId: plan.event.id)
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }
}

import CoreLocation
import GraceRideKit
import MapKit
import SwiftUI

public struct VisitScreen: View {
    public let container: AppContainer
    public let token: String
    public var onDismiss: (() -> Void)?

    @State private var vm: VisitViewModel

    public init(container: AppContainer, token: String, onDismiss: (() -> Void)? = nil) {
        self.container = container
        self.token = token
        self.onDismiss = onDismiss
        self._vm = State(initialValue: VisitViewModel(container: container, token: token))
    }

    public var body: some View {
        let lang = container.lang
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let msg = vm.message {
                        CalloutBanner(tone: .success, icon: "checkmark.circle.fill", text: L10n.tr(msg, lang: lang)) {
                            vm.clearBanner()
                        }
                    }
                    if let err = vm.error {
                        ErrorBannerView(message: err, retryTitle: L10n.tr("common_retry", lang: lang), onRetry: {
                            Task { await vm.load() }
                        })
                    }

                    if vm.loading && vm.preview == nil && vm.claimedRide == nil {
                        LoadingSkeletonView(rows: 4)
                    } else if let rideInfo = vm.claimedRide {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(rideInfo.event.title)
                                .font(GrTypography.titleMedium)
                            Text(KlTime.display(rideInfo.event.startsAt, lang: lang))
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                            Divider()
                            row(L10n.tr("visit_guest_label", lang: lang), rideInfo.name)
                            row(L10n.tr("visit_host_label", lang: lang), rideInfo.host.name)
                            row(L10n.tr("ride_pickup_label", lang: lang), KlTime.display(rideInfo.ride.pickupAt, lang: lang))
                            row(L10n.tr("ride_area_label", lang: lang), rideInfo.ride.area)
                            HStack {
                                Text(L10n.tr("ride_status_label", lang: lang))
                                    .font(GrTypography.caption)
                                    .foregroundStyle(GrColors.muted)
                                Spacer()
                                RideStatusBadge(status: rideInfo.ride.status, lang: lang)
                            }
                            if let driver = rideInfo.ride.driver {
                                row(L10n.tr("ride_driver_label", lang: lang), driver.name)
                                if let veh = driver.vehicle {
                                    let desc = [veh.color, veh.model, veh.plate].compactMap { $0 }.joined(separator: " · ")
                                    if !desc.isEmpty {
                                        row(L10n.tr("driver_vehicle", lang: lang), desc)
                                    }
                                }
                            }
                        }
                        .grCard()

                        VStack(spacing: 8) {
                            HStack(spacing: 10) {
                                Button(L10n.tr("readiness_ready", lang: lang)) {
                                    Task { await vm.setReadiness(status: "ready") }
                                }
                                .buttonStyle(GrPrimaryButtonStyle())
                                .disabled(vm.busy)

                                Button(L10n.tr("readiness_unable", lang: lang)) {
                                    Task { await vm.setReadiness(status: "unable_to_join") }
                                }
                                .buttonStyle(GrOutlineButtonStyle())
                                .disabled(vm.busy)
                            }
                            HStack(spacing: 10) {
                                Button(L10n.tr("readiness_delayed_5m", lang: lang)) {
                                    Task { await vm.setReadiness(status: "delayed_5m") }
                                }
                                .buttonStyle(GrOutlineButtonStyle())
                                .disabled(vm.busy)

                                Button(L10n.tr("readiness_delayed_10m", lang: lang)) {
                                    Task { await vm.setReadiness(status: "delayed_10m") }
                                }
                                .buttonStyle(GrOutlineButtonStyle())
                                .disabled(vm.busy)
                            }
                        }
                    } else if let preview = vm.preview {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(preview.event.title)
                                .font(GrTypography.titleMedium)
                            Text(KlTime.display(preview.event.startsAt, lang: lang))
                                .font(GrTypography.caption)
                                .foregroundStyle(GrColors.muted)
                            row(L10n.tr("visit_guest_label", lang: lang), preview.name)
                            row(L10n.tr("visit_host_label", lang: lang), preview.host)
                            if preview.state == "open" {
                                Button {
                                    Task { await vm.claim() }
                                } label: {
                                    Text(L10n.tr("visit_claim_btn", lang: lang))
                                        .frame(maxWidth: .infinity)
                                }
                                .buttonStyle(GrPrimaryButtonStyle())
                                .disabled(vm.busy)
                            } else {
                                Text(preview.closedReason ?? L10n.tr("visit_closed_desc", lang: lang))
                                    .font(GrTypography.subheadline)
                                    .foregroundStyle(GrColors.muted)
                            }
                        }
                        .grCard()
                    }
                }
                .padding()
            }
            .background(GrColors.bg.ignoresSafeArea())
            .navigationTitle(L10n.tr("visit_title", lang: lang))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if let onDismiss {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(L10n.tr("common_close", lang: lang), action: onDismiss)
                    }
                }
            }
            .refreshable { await vm.load() }
            .task { await vm.load() }
        }
    }

    private func row(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label).font(GrTypography.caption).foregroundStyle(GrColors.muted)
            Spacer()
            Text(value).font(GrTypography.bodyMedium).multilineTextAlignment(.trailing)
        }
    }
}

public struct CarePassScreen: View {
    public let container: AppContainer
    public let token: String
    public var onDismiss: (() -> Void)?

    @State private var vm: CarePassViewModel

    public init(container: AppContainer, token: String, onDismiss: (() -> Void)? = nil) {
        self.container = container
        self.token = token
        self.onDismiss = onDismiss
        self._vm = State(initialValue: CarePassViewModel(container: container, token: token))
    }

    public var body: some View {
        let lang = container.lang
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let msg = vm.message {
                        CalloutBanner(tone: .success, icon: "checkmark.circle.fill", text: L10n.tr(msg, lang: lang)) {
                            vm.clearBanner()
                        }
                    }
                    if let err = vm.error {
                        ErrorBannerView(message: err, retryTitle: L10n.tr("common_retry", lang: lang), onRetry: {
                            Task { await vm.load() }
                        })
                    }

                    if vm.loading && vm.status == nil {
                        LoadingSkeletonView(rows: 4)
                    } else if let care = vm.status {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(care.label.isEmpty ? care.riderName : "\(care.riderName) · \(care.label)")
                                .font(GrTypography.titleMedium)
                            RideStatusBadge(status: care.status, lang: lang)
                            Divider()
                            row(L10n.tr("ride_pickup_label", lang: lang), KlTime.display(care.pickupAt, lang: lang))
                            row(L10n.tr("ride_area_label", lang: lang), care.area.name)
                            if !care.destination.isEmpty {
                                row(L10n.tr("ride_dest_label", lang: lang), care.destination)
                            }
                            if let driver = care.driver {
                                row(L10n.tr("ride_driver_label", lang: lang), driver.name)
                            }
                            if let eta = care.location.eta?.eta {
                                row(L10n.tr("care_eta_label", lang: lang), eta)
                            }
                        }
                        .grCard()

                        if let lat = care.location.lat, let lng = care.location.lng {
                            let driverCoord = CLLocationCoordinate2D(latitude: lat, longitude: lng)
                            let pathCoords: [CLLocationCoordinate2D] = (care.location.eta?.path ?? []).compactMap { pair in
                                guard pair.count >= 2 else { return nil }
                                return CLLocationCoordinate2D(latitude: pair[0], longitude: pair[1])
                            }
                            Map(initialPosition: .region(MKCoordinateRegion(
                                center: driverCoord,
                                span: MKCoordinateSpan(latitudeDelta: 0.015, longitudeDelta: 0.015)
                            ))) {
                                if pathCoords.count >= 2 {
                                    MapPolyline(coordinates: pathCoords)
                                        .stroke(GrColors.primary, lineWidth: 4)
                                }
                                Marker(care.driver?.name ?? L10n.tr("ride_driver", lang: lang), coordinate: driverCoord)
                                    .tint(GrColors.primary)
                            }
                            .frame(height: 160)
                            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                            .accessibilityIdentifier("care_live_map")
                            .grCard()
                        }

                        HStack(spacing: 10) {
                            Button(L10n.tr("readiness_ready", lang: lang)) {
                                Task { await vm.setReadiness(status: "ready") }
                            }
                            .buttonStyle(GrPrimaryButtonStyle())
                            .disabled(vm.busy)

                            Button(L10n.tr("readiness_delayed_5m", lang: lang)) {
                                Task { await vm.setReadiness(status: "delayed_5m") }
                            }
                            .buttonStyle(GrOutlineButtonStyle())
                            .disabled(vm.busy)

                            Button(L10n.tr("readiness_delayed_10m", lang: lang)) {
                                Task { await vm.setReadiness(status: "delayed_10m") }
                            }
                            .buttonStyle(GrOutlineButtonStyle())
                            .disabled(vm.busy)
                        }
                    }
                }
                .padding()
            }
            .background(GrColors.bg.ignoresSafeArea())
            .navigationTitle(L10n.tr("care_title", lang: lang))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if let onDismiss {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(L10n.tr("common_close", lang: lang), action: onDismiss)
                    }
                }
            }
            .refreshable { await vm.load() }
            .task { await vm.load() }
        }
    }

    private func row(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label).font(GrTypography.caption).foregroundStyle(GrColors.muted)
            Spacer()
            Text(value).font(GrTypography.bodyMedium).multilineTextAlignment(.trailing)
        }
    }
}

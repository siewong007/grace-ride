import GraceRideKit
import SwiftUI

public struct RideDetailStaffSection: View {
    public let container: AppContainer
    public let ride: Ride
    public let onUpdated: () async -> Void

    @State private var drivers: [AdminDriverDto] = []
    @State private var selectedDriverId: Int64?
    @State private var reasonText = ""
    @State private var showReturnSheet = false
    @State private var showReassignSheet = false
    @State private var showAltSheet = false
    @State private var busy = false
    @State private var error: String?

    public init(container: AppContainer, ride: Ride, onUpdated: @escaping () async -> Void) {
        self.container = container
        self.ride = ride
        self.onUpdated = onUpdated
    }

    public var body: some View {
        let lang = container.lang
        let me = container.auth.me
        if me?.can("admin_rides", act: "update") == true {
            VStack(alignment: .leading, spacing: 10) {
                Text(L10n.tr("staff_ride_actions_title", lang: lang))
                    .font(GrTypography.label)
                    .foregroundStyle(GrColors.muted)

                if let error {
                    ErrorBannerView(message: error) { self.error = nil }
                }

                HStack(spacing: 8) {
                    if ride.status == "pending_approval" {
                        Button(L10n.tr("staff_approve_ride", lang: lang)) {
                            Task { await perform { _ = try await container.api.staffApproveRide(id: ride.id) } }
                        }
                        .buttonStyle(GrPrimaryButtonStyle())
                        .disabled(busy)
                    }

                    if !["completed", "cancelled", "alt_transport"].contains(ride.status) {
                        Button(L10n.tr("staff_reassign_driver", lang: lang)) {
                            Task {
                                if drivers.isEmpty {
                                    drivers = (try? await container.api.adminDrivers()) ?? []
                                }
                                selectedDriverId = drivers.first?.id
                                showReassignSheet = true
                            }
                        }
                        .buttonStyle(GrOutlineButtonStyle())
                        .disabled(busy)
                    }
                }

                HStack(spacing: 8) {
                    if !["completed", "cancelled", "pending_driver"].contains(ride.status) {
                        Button(L10n.tr("staff_return_pool", lang: lang)) {
                            reasonText = ""
                            showReturnSheet = true
                        }
                        .buttonStyle(GrOutlineButtonStyle(tint: GrColors.warning))
                        .disabled(busy)
                    }

                    if !["completed", "cancelled", "alt_transport"].contains(ride.status) {
                        Button(L10n.tr("staff_alt_transport", lang: lang)) {
                            reasonText = ""
                            showAltSheet = true
                        }
                        .buttonStyle(GrOutlineButtonStyle(tint: GrColors.danger))
                        .disabled(busy)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .grCard()
            .alert(L10n.tr("staff_return_pool", lang: lang), isPresented: $showReturnSheet) {
                TextField(L10n.tr("staff_reason_optional", lang: lang), text: $reasonText)
                Button(L10n.tr("common_cancel", lang: lang), role: .cancel) {}
                Button(L10n.tr("common_confirm", lang: lang)) {
                    let r = reasonText.trimmingCharacters(in: .whitespacesAndNewlines)
                    Task { await perform { _ = try await container.api.staffReturnRide(id: ride.id, CancelReq(reason: r.isEmpty ? nil : r)) } }
                }
            }
            .alert(L10n.tr("staff_alt_transport", lang: lang), isPresented: $showAltSheet) {
                TextField(L10n.tr("staff_reason_optional", lang: lang), text: $reasonText)
                Button(L10n.tr("common_cancel", lang: lang), role: .cancel) {}
                Button(L10n.tr("common_confirm", lang: lang)) {
                    let r = reasonText.trimmingCharacters(in: .whitespacesAndNewlines)
                    Task { await perform { _ = try await container.api.staffAltTransportRide(id: ride.id, CancelReq(reason: r.isEmpty ? nil : r)) } }
                }
            }
            .sheet(isPresented: $showReassignSheet) {
                NavigationStack {
                    Form {
                        Picker(L10n.tr("staff_select_driver", lang: lang), selection: $selectedDriverId) {
                            ForEach(drivers) { d in
                                Text("\(d.name) (\(d.spareSeats))").tag(Int64?.some(d.id))
                            }
                        }
                        TextField(L10n.tr("staff_reason_optional", lang: lang), text: $reasonText)
                    }
                    .navigationTitle(L10n.tr("staff_reassign_driver", lang: lang))
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button(L10n.tr("common_cancel", lang: lang)) { showReassignSheet = false }
                        }
                        ToolbarItem(placement: .confirmationAction) {
                            Button(L10n.tr("common_confirm", lang: lang)) {
                                guard let did = selectedDriverId else { return }
                                let r = reasonText.trimmingCharacters(in: .whitespacesAndNewlines)
                                showReassignSheet = false
                                Task {
                                    await perform {
                                        _ = try await container.api.staffReassignRide(id: ride.id, StaffReassignReq(driverId: did, reason: r.isEmpty ? nil : r))
                                    }
                                }
                            }
                            .disabled(selectedDriverId == nil || busy)
                        }
                    }
                }
            }
        }
    }

    private func perform(_ work: () async throws -> Void) async {
        guard !busy else { return }
        busy = true
        error = nil
        defer { busy = false }
        do {
            try await work()
            await onUpdated()
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }
}

import GraceRideKit
import SwiftUI

public struct EventFormScreen: View {
    public let container: AppContainer
    public let editId: Int64?
    public let duplicateFromId: Int64?
    public let onSaved: (Int64) -> Void

    @State private var title = ""
    @State private var kind = "service"
    @State private var location = ""
    @State private var description = ""
    @State private var costNote = ""
    @State private var capacity: Int64 = 0
    @State private var startsAt = Date().addingTimeInterval(24 * 3600)
    @State private var hasDeadline = false
    @State private var deadlineAt = Date().addingTimeInterval(18 * 3600)
    @State private var attendanceEnabled = true
    @State private var mileageClaimable = false
    @State private var publishNow = true
    @State private var areaId: Int64?
    @State private var areas: [Area] = []
    @State private var selectedGroupIds: Set<Int64> = []
    @State private var loading = false
    @State private var busy = false
    @State private var error: String?

    public init(
        container: AppContainer,
        editId: Int64? = nil,
        duplicateFromId: Int64? = nil,
        onSaved: @escaping (Int64) -> Void
    ) {
        self.container = container
        self.editId = editId
        self.duplicateFromId = duplicateFromId
        self.onSaved = onSaved
    }

    public var body: some View {
        let lang = container.lang
        let me = container.auth.me
        let kinds = container.activeCodeItems("event_kind")
        let effectiveKinds: [(code: String, label: String)] = kinds.isEmpty
            ? [
                ("service", L10n.tr("event_kind_service", lang: lang)),
                ("fellowship", L10n.tr("event_kind_fellowship", lang: lang)),
                ("prayer", L10n.tr("event_kind_prayer", lang: lang)),
                ("outreach", L10n.tr("event_kind_outreach", lang: lang)),
                ("other", L10n.tr("event_kind_other", lang: lang)),
            ]
            : kinds.map { ($0.code, $0.localizedLabel(lang: lang)) }

        Form {
            if let error {
                Section {
                    ErrorBannerView(message: error) { self.error = nil }
                }
            }

            if loading {
                ProgressView()
            } else {
                Section(L10n.tr("event_form_basics", lang: lang)) {
                    TextField(L10n.tr("event_form_title_hint", lang: lang), text: $title)
                    Picker(L10n.tr("event_form_kind", lang: lang), selection: $kind) {
                        ForEach(effectiveKinds, id: \.code) { item in
                            Text(item.label).tag(item.code)
                        }
                    }
                    DatePicker(L10n.tr("event_form_starts_at", lang: lang), selection: $startsAt)
                    TextField(L10n.tr("event_form_location", lang: lang), text: $location)
                    if !areas.isEmpty {
                        Picker(L10n.tr("ride_new_area", lang: lang), selection: $areaId) {
                            Text("-").tag(Int64?.none)
                            ForEach(areas.filter(\.active)) { a in
                                Text(a.name).tag(Int64?.some(a.id))
                            }
                        }
                    }
                }

                Section(L10n.tr("event_form_options", lang: lang)) {
                    Stepper("\(L10n.tr("event_form_capacity", lang: lang)): \(capacity == 0 ? L10n.tr("event_form_unlimited", lang: lang) : "\(capacity)")", value: $capacity, in: 0...1000, step: 5)
                    TextField(L10n.tr("event_form_cost_note", lang: lang), text: $costNote)
                    Toggle(L10n.tr("event_form_has_deadline", lang: lang), isOn: $hasDeadline)
                    if hasDeadline {
                        DatePicker(L10n.tr("event_form_deadline", lang: lang), selection: $deadlineAt)
                    }
                    Toggle(L10n.tr("event_form_attendance", lang: lang), isOn: $attendanceEnabled)
                    Toggle(L10n.tr("event_form_mileage", lang: lang), isOn: $mileageClaimable)
                    if editId == nil {
                        Toggle(L10n.tr("event_form_publish_now", lang: lang), isOn: $publishNow)
                    }
                }

                if let groups = me?.groups, !groups.isEmpty {
                    Section(L10n.tr("event_form_groups", lang: lang)) {
                        ForEach(groups) { g in
                            Toggle(isOn: Binding(
                                get: { selectedGroupIds.contains(g.id) },
                                set: { on in
                                    if on { selectedGroupIds.insert(g.id) } else { selectedGroupIds.remove(g.id) }
                                }
                            )) {
                                Text(g.name)
                            }
                        }
                    }
                }

                Section(L10n.tr("event_form_description", lang: lang)) {
                    TextEditor(text: $description)
                        .frame(minHeight: 110)
                }

                Section {
                    Button {
                        Task { await submit(lang: lang) }
                    } label: {
                        if busy {
                            ProgressView().frame(maxWidth: .infinity)
                        } else {
                            Text(L10n.tr(editId != nil ? "common_save" : "common_submit", lang: lang))
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .buttonStyle(GrPrimaryButtonStyle())
                    .disabled(busy || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || location.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .navigationTitle(L10n.tr(editId != nil ? "event_form_edit_title" : (duplicateFromId != nil ? "event_form_dup_title" : "event_form_new_title"), lang: lang))
        .navigationBarTitleDisplayMode(.inline)
        .task { await loadInitial(me: me) }
    }

    private func loadInitial(me: Me?) async {
        loading = true
        defer { loading = false }
        areas = (try? await container.api.areas()) ?? []
        if selectedGroupIds.isEmpty, let first = me?.groups.first?.id {
            selectedGroupIds.insert(first)
        }
        if let sourceId = editId ?? duplicateFromId,
           let ev = try? await container.api.event(id: sourceId) {
            title = duplicateFromId != nil ? "\(ev.title) (Copy)" : ev.title
            if !ev.kind.isEmpty { kind = ev.kind }
            location = ev.location
            description = ev.description
            costNote = ev.costNote
            capacity = ev.capacity
            attendanceEnabled = ev.attendanceEnabled
            mileageClaimable = ev.mileageClaimable
            areaId = ev.area?.id
            if let parsedStart = KlTime.parse(ev.startsAt) {
                startsAt = duplicateFromId != nil ? parsedStart.addingTimeInterval(7 * 24 * 3600) : parsedStart
            }
            if let dl = ev.signupDeadline, let parsedDl = KlTime.parse(dl) {
                hasDeadline = true
                deadlineAt = duplicateFromId != nil ? parsedDl.addingTimeInterval(7 * 24 * 3600) : parsedDl
            }
        }
    }

    private func submit(lang: String) async {
        guard !busy else { return }
        busy = true
        error = nil
        defer { busy = false }

        let startsISO = Self.formatLocalSQL(startsAt)
        let deadlineISO = hasDeadline ? Self.formatLocalSQL(deadlineAt) : nil
        let groupIds = Array(selectedGroupIds)

        do {
            if let dupId = duplicateFromId {
                let res = try await container.api.duplicateEvent(
                    id: dupId,
                    EventDuplicateReq(
                        startsAt: startsISO,
                        title: title.trimmingCharacters(in: .whitespacesAndNewlines),
                        status: publishNow ? "published" : "draft"
                    )
                )
                onSaved(res.id)
                return
            }

            let req = EventUpsertReq(
                title: title.trimmingCharacters(in: .whitespacesAndNewlines),
                kind: kind,
                description: description.trimmingCharacters(in: .whitespacesAndNewlines),
                startsAt: startsISO,
                location: location.trimmingCharacters(in: .whitespacesAndNewlines),
                capacity: capacity,
                costNote: costNote.trimmingCharacters(in: .whitespacesAndNewlines),
                signupDeadline: deadlineISO,
                groupIds: groupIds.isEmpty ? [1] : groupIds,
                attendanceEnabled: attendanceEnabled,
                mileageClaimable: mileageClaimable,
                areaId: areaId,
                status: editId == nil ? (publishNow ? "published" : "draft") : nil
            )
            if let eid = editId {
                _ = try await container.api.updateEvent(id: eid, req)
                onSaved(eid)
            } else {
                let res = try await container.api.createEvent(req)
                onSaved(res.id)
            }
        } catch let e as ApiException {
            error = e.message
        } catch {
            self.error = error.localizedDescription
        }
    }

    private static func formatLocalSQL(_ date: Date) -> String {
        let fmt = DateFormatter()
        fmt.calendar = KlTime.klCalendar
        fmt.timeZone = KlTime.klCalendar.timeZone
        fmt.locale = Locale(identifier: "en_US_POSIX")
        fmt.dateFormat = "yyyy-MM-dd HH:mm:ss"
        return fmt.string(from: date)
    }
}

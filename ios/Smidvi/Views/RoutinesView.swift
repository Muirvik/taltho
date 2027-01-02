// Routines list and editor (Daily, Every, Once, Called webhook with RenewHook, Run Now, Answers chat, Delete).

import SwiftUI
import UIKit

struct RoutinesView: View {
    @EnvironmentObject private var store: AppStore
    let onOpenChat: (String) -> Void

    @State private var editingRoutine: Routine?
    @State private var creatingNew: Bool = false

    private var l: L10n { store.l10n }
    private var sorted: [Routine] {
        store.routines.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
    }

    var body: some View {
        List {
            Section {
                Text(l.t("Werk dat een agent vanzelf doet, op vaste tijden of als een ander programma het vraagt.",
                         "Work that an agent does by itself, at set times or when another program asks."))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.soft)
            }
            .listRowBackground(SmidviPalette.raised)

            if sorted.isEmpty {
                Text(store.agents.isEmpty
                     ? l.t("Maak eerst een agent.", "Make an agent first.")
                     : l.t("Nog geen routines.", "No routines yet."))
                    .foregroundStyle(SmidviPalette.faint)
                    .listRowBackground(SmidviPalette.raised)
            } else {
                Section {
                    ForEach(sorted) { routine in
                        HStack(spacing: 12) {
                            Button {
                                editingRoutine = routine
                            } label: {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(routine.name)
                                        .font(.body.weight(.semibold))
                                        .foregroundStyle(SmidviPalette.ink)
                                    let agentName = store.agent(for: routine.agent)?.name ?? ""
                                    let schedule = SmidviHelpers.whenDescription(routine.when, zone: store.serverZone, l: l)
                                    Text(agentName.isEmpty ? schedule : "\(agentName), \(schedule)")
                                        .font(.caption)
                                        .foregroundStyle(SmidviPalette.soft)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .buttonStyle(.press)

                            Toggle("", isOn: Binding(
                                get: { routine.on },
                                set: { on in
                                    var updated = routine
                                    updated.on = on
                                    Task { _ = await store.saveRoutine(updated) }
                                }
                            ))
                            .labelsHidden()
                            .tint(SmidviPalette.accentFill)
                        }
                        .padding(.vertical, 4)
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Routines", "Routines"))
        .toolbar {
            if !store.agents.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        creatingNew = true
                    } label: {
                        Image(systemName: "plus")
                            .foregroundStyle(SmidviPalette.accent)
                    }
                }
            }
        }
        .refreshable { await store.refreshStart() }
        .sheet(isPresented: $creatingNew) {
            RoutineEditorView(existing: nil, onOpenChat: onOpenChat)
        }
        .sheet(item: $editingRoutine) { routine in
            RoutineEditorView(existing: routine, onOpenChat: onOpenChat)
        }
    }
}

struct RoutineEditorView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: Routine?
    let onOpenChat: (String) -> Void

    enum KindChoice: String, CaseIterable {
        case daily, every, once, called
    }

    @State private var routine: Routine = Routine()
    @State private var kind: KindChoice = .daily
    @State private var dailyTime: Date = Date()
    @State private var dailyDays: Set<UInt8> = []
    @State private var everyMinutes: Int = 60
    @State private var onceDate: Date = Date().addingTimeInterval(3600)
    @State private var saving: Bool = false
    @State private var confirmDelete: Bool = false
    @State private var confirmRenewHook: Bool = false

    private var l: L10n { store.l10n }
    private var isNew: Bool { existing == nil && routine.id.isEmpty }
    private var dayLabels: [(UInt8, String)] {
        [
            (1, l.t("ma", "Mon")), (2, l.t("di", "Tue")), (3, l.t("wo", "Wed")),
            (4, l.t("do", "Thu")), (5, l.t("vr", "Fri")), (6, l.t("za", "Sat")), (7, l.t("zo", "Sun"))
        ]
    }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("Algemeen", "General")) {
                    TextField(l.t("Naam", "Name"), text: $routine.name)
                    Picker(l.t("Agent", "Agent"), selection: $routine.agent) {
                        ForEach(store.agents) { a in
                            Text(a.name).tag(a.id)
                        }
                    }
                    Toggle(l.t("Aan", "On"), isOn: $routine.on)
                        .tint(SmidviPalette.accentFill)
                    VStack(alignment: .leading, spacing: 8) {
                        Text(l.t("Opdracht", "Task"))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                        TextEditor(text: $routine.prompt)
                            .frame(minHeight: 100)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Planning", "Schedule")) {
                    Picker(l.t("Start", "Starts"), selection: $kind) {
                        Text(l.t("Op vaste dagen", "On set days")).tag(KindChoice.daily)
                        Text(l.t("Steeds opnieuw", "Again and again")).tag(KindChoice.every)
                        Text(l.t("Eén keer", "Once")).tag(KindChoice.once)
                        Text(l.t("Via webhook-aanroep", "When called via webhook")).tag(KindChoice.called)
                    }

                    switch kind {
                    case .daily:
                        DatePicker(l.t("Tijd", "Time"), selection: $dailyTime, displayedComponents: .hourAndMinute)
                        VStack(alignment: .leading, spacing: 8) {
                            Text(l.t("Dagen (leeg = elke dag)", "Days (empty = every day)"))
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.faint)
                            HStack(spacing: 8) {
                                ForEach(dayLabels, id: \.0) { day, title in
                                    let active = dailyDays.isEmpty || dailyDays.contains(day)
                                    Button {
                                        if dailyDays.isEmpty { dailyDays = Set(1...7) }
                                        if dailyDays.contains(day) { dailyDays.remove(day) }
                                        else { dailyDays.insert(day) }
                                        if dailyDays.count == 7 { dailyDays.removeAll() }
                                    } label: {
                                        Text(title)
                                            .font(.caption.weight(.semibold))
                                            .frame(maxWidth: .infinity)
                                            .padding(.vertical, 8)
                                            .background(active ? SmidviPalette.main : SmidviPalette.surface2)
                                            .foregroundStyle(active ? SmidviPalette.onMain : SmidviPalette.soft)
                                            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                                    }
                                    .buttonStyle(.press)
                                }
                            }
                        }
                    case .every:
                        Stepper(value: $everyMinutes, in: 1...525600) {
                            HStack {
                                Text(l.t("Aantal minuten ertussen", "Minutes between runs"))
                                Spacer()
                                TextField("60", value: $everyMinutes, format: .number)
                                    .keyboardType(.numberPad)
                                    .multilineTextAlignment(.trailing)
                                    .frame(width: 72)
                            }
                        }
                    case .once:
                        DatePicker(l.t("Wanneer", "When"), selection: $onceDate, displayedComponents: [.date, .hourAndMinute])
                    case .called:
                        if let hook = routine.hook, !hook.isEmpty {
                            let url = "\(store.baseURL)/hooks/\(hook)"
                            VStack(alignment: .leading, spacing: 8) {
                                Text(l.t("Webhook-adres (POST). Wie het kent, kan deze routine starten.",
                                         "Webhook address (POST). Whoever knows it can start this routine."))
                                    .font(.caption)
                                    .foregroundStyle(SmidviPalette.faint)
                                Text(url)
                                    .font(.system(.caption, design: .monospaced))
                                    .textSelection(.enabled)
                                HStack {
                                    Button(l.t("Kopieer", "Copy")) {
                                        UIPasteboard.general.string = url
                                        store.showToast(l.t("Gekopieerd", "Copied"))
                                    }
                                    .foregroundStyle(SmidviPalette.accent)
                                    Spacer()
                                    Button(l.t("Nieuw adres", "New address"), role: .destructive) {
                                        confirmRenewHook = true
                                    }
                                }
                            }
                        } else {
                            Text(l.t("Na het bewaren krijg je een adres dat het andere programma met POST aanroept.",
                                     "After saving you get an address that another program calls with POST."))
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.faint)
                        }
                    }

                    if !store.serverZone.isEmpty {
                        Text(l.t("Servertijdzone: {0}", "Server time zone: {0}", "\(store.serverZone)"))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                    if !isNew, routine.on, let next = routine.next {
                        Text(l.t("Volgende keer: {0}", "Next run: {0}", "\(SmidviFormat.moment(next, timeZoneId: store.serverZone, locale: l.locale))"))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.soft)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if !isNew {
                    Section(l.t("Acties", "Actions")) {
                        Button {
                            saving = true
                            Task {
                                defer { saving = false }
                                if let chatId = await store.runRoutine(routine.id) {
                                    dismiss()
                                    onOpenChat(chatId)
                                }
                            }
                        } label: {
                            Label(l.t("Start nu", "Start now"), systemImage: "play.fill")
                                .foregroundStyle(SmidviPalette.accent)
                        }
                        .disabled(saving)

                        if let chatId = routine.chat, store.chat(for: chatId) != nil {
                            Button {
                                dismiss()
                                onOpenChat(chatId)
                            } label: {
                                Label(l.t("Antwoorden bekijken", "View answers"), systemImage: "bubble.left.and.bubble.right")
                                    .foregroundStyle(SmidviPalette.ink)
                            }
                        }

                        Button(role: .destructive) {
                            confirmDelete = true
                        } label: {
                            Label(l.t("Verwijder routine", "Delete routine"), systemImage: "trash")
                        }
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(isNew ? l.t("Nieuwe routine", "New routine") : l.t("Routine aanpassen", "Edit routine"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        save()
                    }
                    .disabled(saving || routine.name.trimmingCharacters(in: .whitespaces).isEmpty || routine.prompt.trimmingCharacters(in: .whitespaces).isEmpty || routine.agent.isEmpty)
                }
            }
            .confirmationDialog(
                l.t("Routine verwijderen?", "Delete this routine?"),
                isPresented: $confirmDelete,
                titleVisibility: .visible
            ) {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        if await store.deleteRoutine(routine.id) { dismiss() }
                    }
                }
                Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
            }
            .confirmationDialog(
                l.t("Het oude webhook-adres werkt dan niet meer. Zeker?", "The old webhook address will stop working. Sure?"),
                isPresented: $confirmRenewHook,
                titleVisibility: .visible
            ) {
                Button(l.t("Nieuw adres", "New address"), role: .destructive) {
                    Task {
                        if let updated = await store.renewRoutineHook(routine.id) {
                            routine = updated
                        }
                    }
                }
                Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
            }
            .onAppear { loadInitial() }
        }
    }

    private func loadInitial() {
        let initial = existing ?? Routine(agent: store.agents.first?.id ?? "", on: true)
        routine = initial
        var cal = Calendar.current
        if let tz = TimeZone(identifier: store.serverZone) { cal.timeZone = tz }
        switch initial.when {
        case .daily(let hour, let minute, let days):
            kind = .daily
            var comps = cal.dateComponents([.year, .month, .day], from: Date())
            comps.hour = Int(hour)
            comps.minute = Int(minute)
            dailyTime = cal.date(from: comps) ?? Date()
            dailyDays = Set(days)
        case .every(let minutes):
            kind = .every
            everyMinutes = max(1, Int(minutes))
        case .once(let at):
            kind = .once
            onceDate = Date(timeIntervalSince1970: Double(at) / 1000.0)
        case .called:
            kind = .called
        }
    }

    private func save() {
        saving = true
        var cal = Calendar.current
        if let tz = TimeZone(identifier: store.serverZone) { cal.timeZone = tz }
        var toSave = routine
        toSave.name = toSave.name.trimmingCharacters(in: .whitespacesAndNewlines)
        switch kind {
        case .daily:
            let comps = cal.dateComponents([.hour, .minute], from: dailyTime)
            toSave.when = .daily(
                hour: UInt8(comps.hour ?? 9),
                minute: UInt8(comps.minute ?? 0),
                days: dailyDays.count == 7 ? [] : Array(dailyDays).sorted()
            )
        case .every:
            toSave.when = .every(minutes: UInt32(max(1, everyMinutes)))
        case .once:
            toSave.when = .once(at: Int64(onceDate.timeIntervalSince1970 * 1000))
        case .called:
            toSave.when = .called
        }
        Task {
            defer { saving = false }
            if let saved = await store.saveRoutine(toSave) {
                routine = saved
                if saved.when != .called || existing != nil {
                    dismiss()
                }
            }
        }
    }
}

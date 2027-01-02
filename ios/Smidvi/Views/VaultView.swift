// Complete Vault management: Login, Card, Contact, API key & Crypto CRUD, Keep/Replace/Remove secret fields,
// live Two-Step Code (TOTP) viewer with auto-clear on background, and CSV import.

import SwiftUI
import UniformTypeIdentifiers

struct VaultView: View {
    @EnvironmentObject private var store: AppStore

    @State private var items: [VaultItem] = []
    @State private var loading: Bool = true
    @State private var search: String = ""
    @State private var kindFilter: VaultKind? = nil
    @State private var editingItem: VaultItem?
    @State private var newKind: VaultKind?
    @State private var showKindChooser: Bool = false
    @State private var totpItem: VaultItem?
    @State private var confirmDelete: VaultItem?
    @State private var showCsvImporter: Bool = false
    @State private var pendingCsv: (name: String, content: String)?

    private var l: L10n { store.l10n }

    private var filtered: [VaultItem] {
        let q = search.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return items.filter { item in
            if let kindFilter, item.kind != kindFilter { return false }
            if !q.isEmpty {
                let hay = "\(item.name) \(item.username) \(item.env_name) \(item.url)".lowercased()
                return hay.contains(q)
            }
            return true
        }
    }

    var body: some View {
        List {
            Section {
                Text(l.t("Alleen API-sleutels met een variabelenaam worden aan toegestane agents doorgegeven. Tweestapscodes kun je zelf tonen.",
                         "Only API keys with a variable name are passed to allowed agents. View two-step codes on request."))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.soft)

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        filterPill(title: "\(l.t("Alle", "All")) (\(items.count))", active: kindFilter == nil) {
                            kindFilter = nil
                        }
                        ForEach(VaultKind.allCases) { kind in
                            let count = items.filter { $0.kind == kind }.count
                            filterPill(title: "\(kind.title(l)) (\(count))", active: kindFilter == kind) {
                                kindFilter = kind
                            }
                        }
                    }
                    .padding(.vertical, 2)
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if loading {
                ProgressView().listRowBackground(SmidviPalette.raised)
            } else if filtered.isEmpty {
                Text(l.t("Geen kluisitems gevonden.", "No vault items found."))
                    .foregroundStyle(SmidviPalette.faint)
                    .listRowBackground(SmidviPalette.raised)
            } else {
                Section(l.t("Opgeslagen items ({0})", "Saved items ({0})", "\(filtered.count)")) {
                    ForEach(filtered) { item in
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text(item.name).font(.body.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                                Spacer()
                                Text(item.kind.title(l))
                                    .font(.caption2.weight(.medium))
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 2)
                                    .background(SmidviPalette.surface2)
                                    .foregroundStyle(SmidviPalette.soft)
                                    .clipShape(Capsule())
                            }
                            let details = [
                                item.username,
                                item.env_name,
                                item.url,
                                item.agents.compactMap { store.agent(for: $0)?.name }.joined(separator: ", ")
                            ].filter { !$0.isEmpty }.joined(separator: " · ")
                            if !details.isEmpty {
                                Text(details).font(.caption).foregroundStyle(SmidviPalette.soft).lineLimit(2)
                            }
                            HStack(spacing: 12) {
                                if item.hasTotp && !store.isMember {
                                    Button {
                                        totpItem = item
                                    } label: {
                                        Label(l.t("Tweestapscode", "Two-step code"), systemImage: "lock.rotation")
                                            .font(.caption.weight(.semibold))
                                            .foregroundStyle(SmidviPalette.accent)
                                    }
                                    .buttonStyle(.press)
                                }
                                Button {
                                    Task {
                                        if case .vaultItem(let full) = await store.runAction(.vaultItem(id: item.id)) {
                                            editingItem = full
                                        }
                                    }
                                } label: {
                                    Text(l.t("Aanpassen", "Edit"))
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(SmidviPalette.ink)
                                }
                                .buttonStyle(.press)
                                Spacer()
                                Button(role: .destructive) {
                                    confirmDelete = item
                                } label: {
                                    Image(systemName: "trash").font(.caption)
                                }
                                .buttonStyle(.press)
                            }
                            .padding(.top, 2)
                        }
                        .padding(.vertical, 4)
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }

            Section(l.t("Importeren uit CSV", "Import from CSV")) {
                Text(l.t("Kolommen: name,kind,username,url,env_name,agents,secret_name,secret_value (max. 2 MB / 1.000 regels).",
                         "Columns: name,kind,username,url,env_name,agents,secret_name,secret_value (max 2 MB / 1,000 rows)."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
                Button {
                    showCsvImporter = true
                } label: {
                    Label(l.t("CSV-bestand kiezen", "Choose CSV file"), systemImage: "square.and.arrow.down")
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
            .listRowBackground(SmidviPalette.raised)
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Kluis", "Vault"))
        .searchable(text: $search, prompt: l.t("Kluis doorzoeken", "Search vault"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    showKindChooser = true
                } label: {
                    Image(systemName: "plus")
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
        }
        .task { await reload() }
        .refreshable { await reload() }
        .confirmationDialog(
            l.t("Nieuw kluisitem", "New vault item"),
            isPresented: $showKindChooser,
            titleVisibility: .visible
        ) {
            ForEach(VaultKind.allCases) { kind in
                Button(kind.title(l)) { newKind = kind }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
        .sheet(item: $newKind) { kind in
            VaultItemEditorSheet(existing: VaultItem(kind: kind)) {
                newKind = nil
                Task { await reload() }
            }
        }
        .sheet(item: $editingItem) { item in
            VaultItemEditorSheet(existing: item) {
                editingItem = nil
                Task { await reload() }
            }
        }
        .sheet(item: $totpItem) { item in
            VaultTotpSheet(item: item)
        }
        .confirmationDialog(
            l.t("Item verwijderen? Alle geheime velden gaan definitief verloren.", "Delete item? All secret fields will be permanently lost."),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let item = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        if await store.runAction(.deleteVaultItem(id: item.id, confirm: true), successToast: l.t("Item verwijderd", "Item deleted")) != nil {
                            await reload()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
        .fileImporter(isPresented: $showCsvImporter, allowedContentTypes: [.commaSeparatedText, .plainText]) { result in
            guard case .success(let url) = result else { return }
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            guard let data = try? Data(contentsOf: url), data.count <= 2 * 1024 * 1024,
                  let text = String(data: data, encoding: .utf8) else {
                store.showToast(l.t("Kies een geldige CSV van maximaal 2 MB.", "Choose a valid CSV up to 2 MB."), isError: true)
                return
            }
            if text.components(separatedBy: .newlines).count > 1001 {
                store.showToast(l.t("Te veel regels (max. 1.000).", "Too many rows (max 1,000)."), isError: true)
                return
            }
            pendingCsv = (url.lastPathComponent, text)
        }
        .confirmationDialog(
            l.t("CSV importeren? Nieuwe items worden aan de kluis toegevoegd.", "Import CSV? New items will be added to the vault."),
            isPresented: Binding(get: { pendingCsv != nil }, set: { if !$0 { pendingCsv = nil } }),
            titleVisibility: .visible
        ) {
            if let csv = pendingCsv {
                Button(l.t("Importeren ({0})", "Import ({0})", "\(csv.name)")) {
                    Task {
                        if case .vaultImport(let r) = await store.runAction(.importVaultCsv(csv: csv.content, confirm: true)) {
                            store.showToast(l.t("Toegevoegd: {0}, overgeslagen: {1}", "Added: {0}, skipped: {1}", "\(r.imported)", "\(r.skipped)"))
                            await reload()
                        }
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    private func filterPill(title: String, active: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(active ? SmidviPalette.main : SmidviPalette.surface2)
                .foregroundStyle(active ? SmidviPalette.onMain : SmidviPalette.soft)
                .clipShape(Capsule())
        }
        .buttonStyle(.press)
    }

    private func reload() async {
        loading = true
        if case .vaultItems(let list) = try? await store.askRaw(.vaultItems) {
            items = list
        }
        loading = false
    }
}

private struct VaultItemEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: VaultItem
    let onSaved: () -> Void

    enum FieldMode: String, CaseIterable { case keep, replace, remove }

    @State private var name: String = ""
    @State private var username: String = ""
    @State private var url: String = ""
    @State private var envName: String = ""
    @State private var selectedAgents: Set<String> = []
    @State private var fieldModes: [String: FieldMode] = [:]
    @State private var fieldValues: [String: String] = [:]
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }
    private var isNew: Bool { existing.id.isEmpty }

    private var fieldSpecs: [(key: String, label: String)] {
        var specs = existing.kind.secretFieldSpecs(l)
        for extra in existing.secret_names where !specs.contains(where: { $0.key == extra }) {
            specs.append((extra, extra))
        }
        return specs
    }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("Zichtbare gegevens", "Visible details")) {
                    TextField(l.t("Naam", "Name"), text: $name)
                    if existing.kind == .login {
                        TextField(l.t("Gebruikersnaam", "Username"), text: $username)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                    }
                    if existing.kind == .login || existing.kind == .apiKey || !existing.url.isEmpty {
                        TextField("URL (https://...)", text: $url)
                            .keyboardType(.URL)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                    }
                    if existing.kind == .apiKey {
                        TextField(l.t("Omgevingsvariabele (bijv. MY_API_KEY)", "Environment variable (e.g. MY_API_KEY)"), text: $envName)
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled()
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Afgeschermde velden", "Protected fields")) {
                    if !isNew {
                        Text(l.t("Bestaande waarden worden nooit opgehaald. Kies per veld Behouden, Vervangen of Verwijderen.",
                                 "Stored values are never fetched. Choose Keep, Replace or Remove per field."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                    ForEach(fieldSpecs, id: \.key) { spec in
                        let exists = existing.secret_names.contains(spec.key)
                        let mode = fieldModes[spec.key] ?? (exists ? .keep : .replace)
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text(spec.label).font(.subheadline.weight(.medium))
                                Spacer()
                                if exists {
                                    Picker("", selection: Binding(
                                        get: { fieldModes[spec.key] ?? .keep },
                                        set: { fieldModes[spec.key] = $0 }
                                    )) {
                                        Text(l.t("Behouden", "Keep")).tag(FieldMode.keep)
                                        Text(l.t("Vervangen", "Replace")).tag(FieldMode.replace)
                                        Text(l.t("Verwijder", "Remove")).tag(FieldMode.remove)
                                    }
                                    .labelsHidden()
                                }
                            }
                            if !exists || mode == .replace {
                                SecureField(spec.label, text: Binding(
                                    get: { fieldValues[spec.key] ?? "" },
                                    set: { fieldValues[spec.key] = $0 }
                                ))
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                            }
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Toegestane agents", "Allowed agents")) {
                    if store.agents.isEmpty {
                        Text(l.t("Nog geen agents.", "No agents yet.")).foregroundStyle(SmidviPalette.faint)
                    } else {
                        ForEach(store.agents) { agent in
                            Toggle(agent.name, isOn: Binding(
                                get: { selectedAgents.contains(agent.id) },
                                set: { on in
                                    if on { selectedAgents.insert(agent.id) }
                                    else { selectedAgents.remove(agent.id) }
                                }
                            ))
                            .tint(SmidviPalette.accentFill)
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle("\(existing.kind.title(l)) · \(isNew ? l.t("Nieuw", "New") : l.t("Bewerken", "Edit"))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        save()
                    }
                    .disabled(saving || name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                name = existing.name
                username = existing.username
                url = existing.url
                envName = existing.env_name
                selectedAgents = Set(existing.agents)
                for spec in fieldSpecs {
                    fieldModes[spec.key] = existing.secret_names.contains(spec.key) ? .keep : .replace
                }
            }
        }
    }

    private func save() {
        let trimmedUrl = url.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmedUrl.isEmpty {
            guard let parsed = URL(string: trimmedUrl),
                  let scheme = parsed.scheme?.lowercased(), (scheme == "http" || scheme == "https"),
                  parsed.user == nil, parsed.password == nil, parsed.query == nil, parsed.fragment == nil else {
                store.showToast(l.t("Gebruik een URL zonder inloggegevens, query of fragment.", "Use a URL without credentials, query or fragment."), isError: true)
                return
            }
        }

        var fields: [VaultField] = []
        for spec in fieldSpecs {
            let exists = existing.secret_names.contains(spec.key)
            let mode = fieldModes[spec.key] ?? (exists ? .keep : .replace)
            switch mode {
            case .keep where exists:
                fields.append(VaultField(name: spec.key, change: .keep))
            case .remove where exists:
                fields.append(VaultField(name: spec.key, change: .remove))
            case .replace:
                let val = fieldValues[spec.key] ?? ""
                if !val.isEmpty {
                    fields.append(VaultField(name: spec.key, change: .replace(val)))
                }
            default:
                break
            }
        }
        guard fields.contains(where: { $0.change != .remove }) else {
            store.showToast(l.t("Vul ten minste één geheim veld in.", "Enter at least one secret field."), isError: true)
            return
        }

        saving = true
        let input = VaultItemInput(
            id: existing.id,
            name: name.trimmingCharacters(in: .whitespacesAndNewlines),
            kind: existing.kind,
            username: username.trimmingCharacters(in: .whitespacesAndNewlines),
            url: trimmedUrl,
            env_name: envName.trimmingCharacters(in: .whitespacesAndNewlines),
            agents: Array(selectedAgents),
            fields: fields
        )
        Task {
            defer { saving = false }
            if await store.runAction(.saveVaultItem(input), successToast: l.t("Bewaard in kluis", "Saved to vault")) != nil {
                onSaved()
                dismiss()
            }
        }
    }
}

private struct VaultTotpSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @Environment(\.scenePhase) private var scenePhase

    let item: VaultItem
    @State private var code: String = ""
    @State private var secondsLeft: Int = 0
    @State private var statusText: String = ""
    @State private var loading: Bool = false
    @State private var timerTask: Task<Void, Never>?

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            VStack(spacing: 16) {
                Text(item.name).font(.title3.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                Text(l.t("Alleen voor jou. Geef deze code nooit aan een agent. De code verdwijnt zodra je de app verlaat.",
                         "For your eyes only. Never give this code to an agent. The code clears automatically when leaving the app."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.soft)
                    .multilineTextAlignment(.center)

                if !code.isEmpty {
                    Text(code)
                        .font(.system(size: 40, weight: .bold, design: .monospaced))
                        .foregroundStyle(SmidviPalette.accent)
                        .padding(.vertical, 12)
                        .padding(.horizontal, 24)
                        .background(SmidviPalette.surface2)
                        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    Text(l.t("Geldig voor {0} s", "Valid for {0} s", "\(secondsLeft)"))
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(secondsLeft <= 5 ? SmidviPalette.warn : SmidviPalette.ok)
                } else if !statusText.isEmpty {
                    Text(statusText).font(.footnote).foregroundStyle(SmidviPalette.soft)
                }

                Button {
                    fetchCode()
                } label: {
                    HStack {
                        if loading { ProgressView().tint(SmidviPalette.onMain) }
                        Text(l.t("Code tonen", "Show code")).fontWeight(.semibold)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .background(SmidviPalette.main)
                    .foregroundStyle(SmidviPalette.onMain)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
                .disabled(loading || !code.isEmpty)

                Spacer()
            }
            .padding(24)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Tweestapscode", "Two-step code"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { clearAndClose() }
                }
            }
            .onChange(of: scenePhase) { _, phase in
                if phase != .active { clearAndClose() }
            }
            .onDisappear {
                timerTask?.cancel()
                code = ""
            }
        }
    }

    private func clearAndClose() {
        timerTask?.cancel()
        code = ""
        dismiss()
    }

    private func fetchCode() {
        loading = true
        statusText = l.t("Code ophalen...", "Fetching code...")
        Task {
            defer { loading = false }
            if case .totp(let totp) = await store.runAction(.vaultTotp(id: item.id)),
               totp.item_id == item.id, totp.seconds_left > 0 {
                code = totp.code
                secondsLeft = Int(totp.seconds_left)
                statusText = ""
                timerTask?.cancel()
                timerTask = Task {
                    while !Task.isCancelled && secondsLeft > 0 {
                        try? await Task.sleep(nanoseconds: 1_000_000_000)
                        guard !Task.isCancelled else { return }
                        secondsLeft -= 1
                    }
                    code = ""
                    statusText = l.t("Code verlopen.", "Code expired.")
                }
            } else {
                statusText = l.t("Geen code beschikbaar. Controleer de tweestapssleutel.", "No code available. Check the two-step key.")
            }
        }
    }
}

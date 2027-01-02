// Complete Skills management: agent proposals, CRUD, Markdown viewer, SKILL.md/.zip import and bundled library browser.

import SwiftUI
import UniformTypeIdentifiers

struct SkillsView: View {
    @EnvironmentObject private var store: AppStore

    @State private var search: String = ""
    @State private var showLibrary: Bool = false
    @State private var showImporter: Bool = false
    @State private var importKind: String = "md"
    @State private var pendingPreview: SkillPreview?
    @State private var viewingSkill: Skill?
    @State private var editingSkill: Skill?
    @State private var creatingNew: Bool = false
    @State private var confirmDelete: SkillInfo?
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }

    private var filteredSkills: [SkillInfo] {
        let words = search.lowercased().split(whereSeparator: \.isWhitespace).map(String.init)
        return store.skills
            .filter { s in
                let hay = "\(s.name.lowercased()) \(s.description.lowercased())"
                return words.allSatisfy { hay.contains($0) }
            }
            .sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
    }

    var body: some View {
        List {
            Section {
                Text(l.t("Een skill is een vaste werkwijze die je een agent kunt geven. Toevoegen bewaart alleen tekst; er wordt niets uitgevoerd.",
                         "A skill is a reusable way of working you can give an agent. Adding only saves text; nothing is run."))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.soft)

                HStack(spacing: 12) {
                    Button {
                        showLibrary = true
                    } label: {
                        Label(l.t("Bibliotheek", "Library"), systemImage: "books.vertical")
                            .font(.subheadline.weight(.medium))
                    }
                    .foregroundStyle(SmidviPalette.accent)
                    Spacer()
                    Menu {
                        Button {
                            importKind = "md"
                            showImporter = true
                        } label: {
                            Label(l.t("SKILL.md importeren", "Import SKILL.md"), systemImage: "doc.text")
                        }
                        Button {
                            importKind = "zip"
                            showImporter = true
                        } label: {
                            Label(l.t("Zip importeren", "Import zip"), systemImage: "doc.zipper")
                        }
                    } label: {
                        Label(l.t("Importeer", "Import"), systemImage: "square.and.arrow.down")
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(SmidviPalette.accent)
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if !store.skillProposals.isEmpty {
                Section(l.t("Voorstellen van agents ({0})", "Agent suggestions ({0})", "\(store.skillProposals.count)")) {
                    ForEach(store.skillProposals) { proposal in
                        VStack(alignment: .leading, spacing: 8) {
                            let who = store.agent(for: proposal.agent)?.name ?? proposal.agent
                            let targetName = proposal.target.flatMap { tid in store.skills.first(where: { $0.id == tid })?.name }
                            Text("\(who) · \(targetName.map { l.t("verbetering van {0}", "improvement of {0}", "\($0)") } ?? l.t("nieuwe skill", "new skill"))")
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.accent)
                            Text(proposal.name).font(.headline)
                            Text(proposal.description).font(.subheadline).foregroundStyle(SmidviPalette.soft)
                            if !proposal.why.isEmpty {
                                Text(proposal.why).font(.caption).foregroundStyle(SmidviPalette.faint)
                            }
                            DisclosureGroup(l.t("Volledige tekst bekijken", "View full text")) {
                                Text(proposal.body)
                                    .font(.system(.caption, design: .monospaced))
                                    .foregroundStyle(SmidviPalette.soft)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.top, 4)
                            }
                            HStack(spacing: 12) {
                                Button(l.t("Afwijzen", "Reject"), role: .destructive) {
                                    Task {
                                        _ = await store.runAction(.keepProposal(id: proposal.id, accept: false), successToast: l.t("Afgewezen", "Rejected"))
                                    }
                                }
                                .buttonStyle(.bordered)
                                Spacer()
                                Button(l.t("Aanvaarden", "Accept")) {
                                    Task {
                                        _ = await store.runAction(.keepProposal(id: proposal.id, accept: true), successToast: l.t("Skill aanvaard", "Skill accepted"))
                                    }
                                }
                                .buttonStyle(.borderedProminent)
                                .tint(SmidviPalette.accentFill)
                            }
                        }
                        .padding(.vertical, 8)
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }

            Section(l.t("Eigen skills ({0})", "Your skills ({0})", "\(filteredSkills.count)")) {
                if filteredSkills.isEmpty {
                    Text(l.t("Geen skills gevonden.", "No skills found."))
                        .foregroundStyle(SmidviPalette.faint)
                        .listRowBackground(SmidviPalette.raised)
                } else {
                    ForEach(filteredSkills) { info in
                        HStack(spacing: 12) {
                            Button {
                                Task {
                                    if case .skill(let full) = try? await store.askRaw(.skill(id: info.id)) {
                                        viewingSkill = full
                                    }
                                }
                            } label: {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(info.name).font(.body.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                                    Text(info.description).font(.caption).foregroundStyle(SmidviPalette.soft).lineLimit(2)
                                    Text(agentsText(info)).font(.caption2).foregroundStyle(SmidviPalette.faint)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .buttonStyle(.press)

                            Toggle("", isOn: Binding(
                                get: { info.on },
                                set: { newVal in
                                    Task {
                                        if case .skill(var full) = try? await store.askRaw(.skill(id: info.id)) {
                                            full.on = newVal
                                            _ = await store.runAction(.saveSkill(full))
                                        }
                                    }
                                }
                            ))
                            .labelsHidden()
                            .tint(SmidviPalette.accentFill)
                        }
                        .swipeActions(edge: .trailing) {
                            Button(role: .destructive) {
                                confirmDelete = info
                            } label: {
                                Label(l.t("Verwijder", "Delete"), systemImage: "trash")
                            }
                            Button {
                                Task {
                                    if case .skill(let full) = try? await store.askRaw(.skill(id: info.id)) {
                                        editingSkill = full
                                    }
                                }
                            } label: {
                                Label(l.t("Bewerk", "Edit"), systemImage: "pencil")
                            }
                            .tint(SmidviPalette.accentFill)
                        }
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Skills", "Skills"))
        .searchable(text: $search, prompt: l.t("Zoek in je skills", "Search your skills"))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    creatingNew = true
                } label: {
                    Image(systemName: "plus")
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
        }
        .task { await store.loadSkills() }
        .refreshable { await store.loadSkills() }
        .sheet(isPresented: $creatingNew) {
            SkillEditorSheet(existing: nil)
        }
        .sheet(item: $editingSkill) { skill in
            SkillEditorSheet(existing: skill)
        }
        .sheet(item: $viewingSkill) { skill in
            NavigationStack {
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(skill.description).font(.subheadline).foregroundStyle(SmidviPalette.soft)
                        Divider()
                        Text(skill.body)
                            .font(.system(.footnote, design: .monospaced))
                            .foregroundStyle(SmidviPalette.ink)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(16)
                }
                .background(SmidviPalette.bg.ignoresSafeArea())
                .navigationTitle(skill.name)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(l.t("Sluiten", "Close")) { viewingSkill = nil }
                    }
                    ToolbarItem(placement: .topBarTrailing) {
                        Button(l.t("Aanpassen", "Edit")) {
                            let s = skill
                            viewingSkill = nil
                            editingSkill = s
                        }
                    }
                }
            }
        }
        .sheet(isPresented: $showLibrary) {
            SkillLibrarySheet { preview in
                showLibrary = false
                pendingPreview = preview
            }
        }
        .sheet(item: Binding(
            get: { pendingPreview.map { PreviewBox(preview: $0) } },
            set: { if $0 == nil { pendingPreview = nil } }
        )) { box in
            SkillPreviewSheet(preview: box.preview) {
                pendingPreview = nil
            }
        }
        .fileImporter(
            isPresented: $showImporter,
            allowedContentTypes: importKind == "zip" ? [.zip] : [.plainText, .data]
        ) { result in
            guard case .success(let url) = result else { return }
            Task {
                busy = true
                defer { busy = false }
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                guard let data = try? Data(contentsOf: url) else {
                    store.showToast(l.t("Bestand kon niet worden gelezen.", "Could not read file."), isError: true)
                    return
                }
                do {
                    pendingPreview = try await store.importSkillFile(kind: importKind, data: data)
                } catch let err as SmidviError {
                    store.showToast(err.localized(l), isError: true)
                } catch {
                    store.showToast(error.localizedDescription, isError: true)
                }
            }
        }
        .confirmationDialog(
            l.t("Skill verwijderen?", "Delete this skill?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let info = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task { _ = await store.runAction(.deleteSkill(id: info.id), successToast: l.t("Verwijderd", "Deleted")) }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    private func agentsText(_ s: SkillInfo) -> String {
        if s.all_agents { return l.t("Alle agents", "All agents") }
        if s.agents.isEmpty { return l.t("Geen agents", "No agents") }
        return s.agents.compactMap { store.agent(for: $0)?.name }.joined(separator: ", ")
    }
}

private struct PreviewBox: Identifiable {
    let id = UUID()
    let preview: SkillPreview
}

private struct SkillPreviewSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let preview: SkillPreview
    let onDone: () -> Void
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    Text(l.t("Kijk het na. Toevoegen bewaart alleen de tekst; er wordt niets uitgevoerd.",
                             "Check it. Adding only saves the text; nothing is run."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                    Text(preview.name).font(.title3.weight(.semibold))
                    Text(preview.description).font(.subheadline).foregroundStyle(SmidviPalette.soft)
                    if !preview.source.isEmpty {
                        Text(preview.source).font(.caption).foregroundStyle(SmidviPalette.accent)
                    }
                    Divider()
                    Text(preview.body)
                        .font(.system(.caption, design: .monospaced))
                        .foregroundStyle(SmidviPalette.ink)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(16)
            }
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Skill bekijken", "Preview skill"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss(); onDone() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Toevoegen", "Add")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            let skill = Skill(name: preview.name, description: preview.description, body: preview.body, on: true, all_agents: true)
                            if await store.runAction(.saveSkill(skill), successToast: l.t("Skill toegevoegd", "Skill added")) != nil {
                                dismiss()
                                onDone()
                            }
                        }
                    }
                    .disabled(saving)
                }
            }
        }
    }
}

private struct SkillEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: Skill?
    @State private var skill: Skill = Skill()
    @State private var saving: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("Details", "Details")) {
                    TextField(l.t("Naam (bijv. korte-naam)", "Name (e.g. short-name)"), text: $skill.name)
                    TextField(l.t("Korte beschrijving", "Short description"), text: $skill.description)
                    Toggle(l.t("Aan", "On"), isOn: $skill.on).tint(SmidviPalette.accentFill)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Voor wie", "For whom")) {
                    Toggle(l.t("Alle agents", "All agents"), isOn: $skill.all_agents)
                        .tint(SmidviPalette.accentFill)
                    if !skill.all_agents {
                        ForEach(store.agents) { agent in
                            Toggle(agent.name, isOn: Binding(
                                get: { skill.agents.contains(agent.id) },
                                set: { on in
                                    if on {
                                        if !skill.agents.contains(agent.id) { skill.agents.append(agent.id) }
                                    } else {
                                        skill.agents.removeAll { $0 == agent.id }
                                    }
                                }
                            ))
                            .tint(SmidviPalette.accentFill)
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Tekst (Markdown)", "Text (Markdown)")) {
                    TextEditor(text: $skill.body)
                        .font(.system(.footnote, design: .monospaced))
                        .frame(minHeight: 200)
                }
                .listRowBackground(SmidviPalette.raised)
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("Nieuwe skill", "New skill") : l.t("Skill aanpassen", "Edit skill"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        Task {
                            defer { saving = false }
                            var toSave = skill
                            toSave.name = toSave.name.trimmingCharacters(in: .whitespacesAndNewlines)
                            toSave.description = toSave.description.trimmingCharacters(in: .whitespacesAndNewlines)
                            if toSave.all_agents { toSave.agents = [] }
                            if await store.runAction(.saveSkill(toSave), successToast: l.t("Bewaard", "Saved")) != nil {
                                dismiss()
                            }
                        }
                    }
                    .disabled(saving || skill.name.trimmingCharacters(in: .whitespaces).isEmpty || skill.body.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                if let existing { skill = existing }
            }
        }
    }
}

private struct SkillLibrarySheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let onPreview: (SkillPreview) -> Void

    @State private var query: String = ""
    @State private var selectedSource: Int? = nil
    @State private var result: LibraryResult?
    @State private var loading: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            List {
                if let r = result {
                    Section {
                        if !r.problem.isEmpty {
                            Text(ServerWords.plain(r.problem, l)).foregroundStyle(SmidviPalette.bad)
                        } else {
                            Text("\(r.matched) \(l.t("van", "of")) \(r.total) skills")
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.faint)
                        }
                        if !r.sources.isEmpty {
                            Picker(l.t("Bron", "Source"), selection: $selectedSource) {
                                Text(l.t("Alle bronnen", "All sources")).tag(Optional<Int>.none)
                                ForEach(Array(r.sources.enumerated()), id: \.offset) { idx, src in
                                    Text(src.name).tag(Optional<Int>.some(idx))
                                }
                            }
                            .onChange(of: selectedSource) { _, _ in
                                Task { await searchLibrary() }
                            }
                        }
                    }
                    .listRowBackground(SmidviPalette.raised)

                    Section {
                        ForEach(r.skills) { item in
                            Button {
                                Task {
                                    loading = true
                                    defer { loading = false }
                                    if case .skillPreview(let p) = await store.runAction(.skillLibraryPreview(index: item.index)) {
                                        onPreview(p)
                                    }
                                }
                            } label: {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(item.name).font(.body.weight(.semibold)).foregroundStyle(SmidviPalette.ink)
                                    Text(item.description).font(.caption).foregroundStyle(SmidviPalette.soft).lineLimit(2)
                                    if item.source < r.sources.count {
                                        Text(r.sources[item.source].name).font(.caption2).foregroundStyle(SmidviPalette.accent)
                                    }
                                }
                                .padding(.vertical, 2)
                            }
                            .listRowBackground(SmidviPalette.raised)
                        }
                    }
                } else if loading {
                    ProgressView(l.t("Bibliotheek laden...", "Loading library..."))
                        .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Skill-bibliotheek", "Skill library"))
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: l.t("Zoek in de bibliotheek", "Search library"))
            .onChange(of: query) { _, _ in
                Task { await searchLibrary() }
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
            }
            .task { await searchLibrary() }
        }
    }

    private func searchLibrary() async {
        loading = true
        defer { loading = false }
        if case .library(let res) = try? await store.askRaw(.skillLibrary(query: query, source: selectedSource)) {
            result = res
        }
    }
}

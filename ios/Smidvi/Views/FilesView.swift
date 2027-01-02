// Complete Files browser matching web/src/files_page.rs: search, Kind/Chat/Agent filters, native preview, download/share & delete.

import SwiftUI

struct FilesView: View {
    @EnvironmentObject private var store: AppStore
    let onOpenChat: (String) -> Void

    @State private var entries: [FileEntry] = []
    @State private var loading: Bool = true
    @State private var search: String = ""
    @State private var kindFilter: FileKind = .all
    @State private var chatFilter: String = ""
    @State private var agentFilter: String = ""
    @State private var selectedEntry: FileEntry?

    private var l: L10n { store.l10n }

    private var chatChoices: [(id: String, title: String)] {
        var seen = Set<String>()
        var result: [(String, String)] = []
        for e in entries {
            if let cid = e.chat, seen.insert(cid).inserted {
                let title = e.chat_title.isEmpty ? l.t("Zonder titel", "Untitled") : e.chat_title
                result.append((cid, title))
            }
        }
        return result.sorted { $0.1.localizedCaseInsensitiveCompare($1.1) == .orderedAscending }
    }

    private var agentChoices: [(id: String, name: String)] {
        var seen = Set<String>()
        var result: [(String, String)] = []
        for e in entries {
            if let aid = e.agent, seen.insert(aid).inserted {
                let name = store.agent(for: aid)?.name ?? aid
                result.append((aid, name))
            }
        }
        return result.sorted { $0.1.localizedCaseInsensitiveCompare($1.1) == .orderedAscending }
    }

    private var filtered: [FileEntry] {
        let needle = search.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return entries.filter { e in
            if kindFilter != .all && SmidviHelpers.fileKind(of: e.file) != kindFilter { return false }
            if !chatFilter.isEmpty && e.chat != chatFilter { return false }
            if !agentFilter.isEmpty && e.agent != agentFilter { return false }
            if !needle.isEmpty {
                let agentName = e.agent.flatMap { store.agent(for: $0)?.name.lowercased() } ?? ""
                let hay = "\(e.file.name.lowercased()) \(e.chat_title.lowercased()) \(agentName) \(e.file.mime.lowercased())"
                return hay.contains(needle)
            }
            return true
        }
    }

    var body: some View {
        List {
            Section(l.t("Filters", "Filters")) {
                Picker(l.t("Soort", "Kind"), selection: $kindFilter) {
                    ForEach(FileKind.allCases) { kind in
                        Text(kind.title(l)).tag(kind)
                    }
                }
                if !chatChoices.isEmpty {
                    Picker(l.t("Gesprek", "Chat"), selection: $chatFilter) {
                        Text(l.t("Alle gesprekken", "All chats")).tag("")
                        ForEach(chatChoices, id: \.id) { c in
                            Text(c.title).tag(c.id)
                        }
                    }
                }
                if !agentChoices.isEmpty {
                    Picker(l.t("Agent", "Agent"), selection: $agentFilter) {
                        Text(l.t("Alle agents", "All agents")).tag("")
                        ForEach(agentChoices, id: \.id) { a in
                            Text(a.name).tag(a.id)
                        }
                    }
                }
            }
            .listRowBackground(SmidviPalette.raised)

            if loading {
                ProgressView(l.t("Bestanden laden...", "Loading files..."))
                    .listRowBackground(SmidviPalette.raised)
            } else if filtered.isEmpty {
                Text(entries.isEmpty
                     ? l.t("Nog geen bestanden.", "No files yet.")
                     : l.t("Geen bestanden gevonden met deze filters.", "No files match these filters."))
                    .foregroundStyle(SmidviPalette.faint)
                    .listRowBackground(SmidviPalette.raised)
            } else {
                Section(l.t("Bestanden ({0})", "Files ({0})", "\(filtered.count)")) {
                    ForEach(filtered) { entry in
                        Button {
                            selectedEntry = entry
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: icon(for: entry.file))
                                    .font(.title3)
                                    .foregroundStyle(SmidviPalette.accent)
                                    .frame(width: 28)
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(entry.file.name.isEmpty ? l.t("Bestand zonder naam", "Unnamed file") : entry.file.name)
                                        .font(.body.weight(.medium))
                                        .foregroundStyle(SmidviPalette.ink)
                                        .lineLimit(1)
                                    Text(metaLine(for: entry))
                                        .font(.caption)
                                        .foregroundStyle(SmidviPalette.soft)
                                        .lineLimit(2)
                                }
                                Spacer()
                                Image(systemName: "chevron.right")
                                    .font(.caption)
                                    .foregroundStyle(SmidviPalette.faint)
                            }
                            .padding(.vertical, 4)
                        }
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Bibliotheek", "Library"))
        .searchable(text: $search, prompt: l.t("Zoek op bestandsnaam", "Search by file name"))
        .task { await reload() }
        .refreshable { await reload() }
        .sheet(item: $selectedEntry) { entry in
            FilePreviewSheet(
                file: entry.file,
                metaLine: metaLine(for: entry),
                chatId: entry.chat,
                onOpenChat: { cid in onOpenChat(cid) },
                onDelete: { Task { await reload() } }
            )
        }
    }

    private func icon(for file: SmidviFile) -> String {
        switch SmidviHelpers.fileKind(of: file) {
        case .image: return "photo"
        case .video: return "film"
        case .pdf: return "doc.richtext"
        case .text: return "doc.text"
        default: return "doc.fill"
        }
    }

    private func metaLine(for entry: FileEntry) -> String {
        var bits = [SmidviHelpers.fileKind(of: entry.file).title(l), SmidviFormat.bytes(entry.file.size)]
        if !entry.chat_title.isEmpty { bits.append(entry.chat_title) }
        if let aid = entry.agent {
            let name = store.agent(for: aid)?.name ?? aid
            if !bits.contains(name) { bits.append(name) }
        }
        if entry.chat == nil {
            bits.append(l.t("Niet in een gesprek verstuurd", "Not sent in a chat"))
        }
        return bits.joined(separator: " · ")
    }

    private func reload() async {
        loading = true
        if case .files(let list) = try? await store.askRaw(.files) {
            entries = list
        }
        loading = false
    }
}

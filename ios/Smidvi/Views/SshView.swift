// Complete SSH management matching web/src/ssh_page.rs: per-agent public keys, pinned host keys, server CRUD & connection test.

import SwiftUI
import UIKit

struct SshView: View {
    @EnvironmentObject private var store: AppStore

    @State private var agentKeys: [String: SshAgentKey] = [:]
    @State private var loadingAgentKey: Set<String> = []
    @State private var testStatus: [String: (ok: Bool, text: String)] = [:]
    @State private var testingServer: Set<String> = []
    @State private var editingServer: SshServer?
    @State private var creatingNew: Bool = false
    @State private var confirmDelete: SshServer?

    private var l: L10n { store.l10n }

    var body: some View {
        List {
            Section {
                Text(l.t(
                    "Elke agent heeft een eigen SSH-sleutel. Voeg servers toe, controleer de vingerafdruk en kies per server welke agents hem mogen gebruiken.",
                    "Each agent has its own SSH key. Add servers, verify the server fingerprint and choose which agents may use each server."
                ))
                .font(.footnote)
                .foregroundStyle(SmidviPalette.soft)
            }
            .listRowBackground(SmidviPalette.raised)

            Section(l.t("Sleutels van agents", "Agent keys")) {
                if store.agents.isEmpty {
                    Text(l.t("Nog geen agents.", "No agents yet."))
                        .foregroundStyle(SmidviPalette.faint)
                        .listRowBackground(SmidviPalette.raised)
                } else {
                    ForEach(store.agents) { agent in
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text(agent.name).font(.body.weight(.semibold))
                                Spacer()
                                Button {
                                    loadKey(for: agent.id)
                                } label: {
                                    if loadingAgentKey.contains(agent.id) {
                                        ProgressView().controlSize(.small)
                                    } else {
                                        Text(l.t("Toon sleutel", "Show key"))
                                            .font(.caption.weight(.semibold))
                                            .foregroundStyle(SmidviPalette.accent)
                                    }
                                }
                                .disabled(loadingAgentKey.contains(agent.id))
                            }

                            if let key = agentKeys[agent.id] {
                                Text("\(l.t("Vingerafdruk", "Fingerprint")): \(key.fingerprint)")
                                    .font(.caption)
                                    .foregroundStyle(SmidviPalette.soft)
                                Text(key.public)
                                    .font(.system(.caption2, design: .monospaced))
                                    .foregroundStyle(SmidviPalette.faint)
                                    .textSelection(.enabled)
                                    .padding(8)
                                    .background(SmidviPalette.surface2)
                                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                                Button {
                                    UIPasteboard.general.string = key.public
                                    store.showToast(l.t("Sleutel gekopieerd", "Key copied"))
                                } label: {
                                    Label(l.t("Kopieer sleutel", "Copy key"), systemImage: "doc.on.doc")
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(SmidviPalette.accent)
                                }
                            }
                        }
                        .padding(.vertical, 4)
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
            }

            Section(l.t("SSH-servers", "SSH servers")) {
                if store.sshServers.isEmpty {
                    Text(l.t("Nog geen SSH-servers.", "No SSH servers yet."))
                        .foregroundStyle(SmidviPalette.faint)
                        .listRowBackground(SmidviPalette.raised)
                } else {
                    ForEach(store.sshServers) { server in
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text(server.name).font(.headline)
                                Spacer()
                                if server.verified {
                                    Label(l.t("Geverifieerd", "Verified"), systemImage: "checkmark.seal.fill")
                                        .font(.caption2)
                                        .foregroundStyle(SmidviPalette.ok)
                                } else {
                                    Text(l.t("Sleutel niet gecontroleerd", "Key unverified"))
                                        .font(.caption2)
                                        .foregroundStyle(SmidviPalette.bad)
                                }
                            }
                            Text("\(server.user)@\(server.host):\(server.port)")
                                .font(.system(.caption, design: .monospaced))
                                .foregroundStyle(SmidviPalette.soft)
                            if server.verified && !server.fingerprint.isEmpty {
                                Text("\(l.t("Vingerafdruk", "Fingerprint")): \(server.fingerprint)")
                                    .font(.caption2)
                                    .foregroundStyle(SmidviPalette.faint)
                            }
                            let names = server.agents.compactMap { store.agent(for: $0)?.name }.joined(separator: ", ")
                            Text("\(l.t("Toegestaan voor:", "Allowed for:")) \(names.isEmpty ? l.t("niemand", "nobody") : names)")
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.soft)

                            if let status = testStatus[server.id] {
                                Text(status.text)
                                    .font(.caption)
                                    .foregroundStyle(status.ok ? SmidviPalette.ok : SmidviPalette.bad)
                            }

                            HStack(spacing: 12) {
                                Button {
                                    testConnection(server)
                                } label: {
                                    if testingServer.contains(server.id) {
                                        ProgressView().controlSize(.small)
                                    } else {
                                        Text(l.t("Verbinding testen", "Test connection"))
                                            .font(.caption.weight(.semibold))
                                            .foregroundStyle(SmidviPalette.accent)
                                    }
                                }
                                .buttonStyle(.press)
                                .disabled(testingServer.contains(server.id))

                                Button {
                                    editingServer = server
                                } label: {
                                    Text(l.t("Bewerken", "Edit"))
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(SmidviPalette.ink)
                                }
                                .buttonStyle(.press)

                                Spacer()

                                Button(role: .destructive) {
                                    confirmDelete = server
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
        }
        .scrollContentBackground(.hidden)
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle("SSH")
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
        .task { await store.loadSshServers() }
        .refreshable { await store.loadSshServers() }
        .sheet(isPresented: $creatingNew) {
            SshServerEditorSheet(existing: nil)
        }
        .sheet(item: $editingServer) { server in
            SshServerEditorSheet(existing: server)
        }
        .confirmationDialog(
            l.t("SSH-server verwijderen?", "Delete this SSH server?"),
            isPresented: Binding(get: { confirmDelete != nil }, set: { if !$0 { confirmDelete = nil } }),
            titleVisibility: .visible
        ) {
            if let s = confirmDelete {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        _ = await store.runAction(.deleteSshServer(id: s.id), successToast: l.t("Verwijderd", "Deleted"))
                    }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
    }

    private func loadKey(for agentId: String) {
        loadingAgentKey.insert(agentId)
        Task {
            defer { loadingAgentKey.remove(agentId) }
            if case .sshAgentKey(let key) = await store.runAction(.sshAgentKey(agent: agentId)) {
                agentKeys[agentId] = key
            }
        }
    }

    private func testConnection(_ server: SshServer) {
        guard let agentId = server.agents.first(where: { store.agent(for: $0) != nil }) ?? server.agents.first else {
            store.showToast(l.t("Kies eerst een agent voor deze server.", "Choose an agent for this server first."), isError: true)
            return
        }
        testingServer.insert(server.id)
        Task {
            defer { testingServer.remove(server.id) }
            do {
                if case .sshTest(let text) = try await store.askRaw(.sshTest(id: server.id, agent: agentId)) {
                    testStatus[server.id] = (true, text)
                }
            } catch let err as SmidviError {
                testStatus[server.id] = (false, err.localized(l))
            } catch {
                testStatus[server.id] = (false, error.localizedDescription)
            }
        }
    }
}

private struct SshServerEditorSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let existing: SshServer?

    @State private var name: String = ""
    @State private var host: String = ""
    @State private var portText: String = "22"
    @State private var user: String = ""
    @State private var hostKey: String = ""
    @State private var fetchedHostKey: SshHostKey?
    @State private var selectedAgents: Set<String> = []
    @State private var removedKeys: [String: SshAgentKey] = [:]
    @State private var busy: Bool = false

    private var l: L10n { store.l10n }
    private var removedAgentIds: [String] {
        (existing?.agents ?? []).filter { !selectedAgents.contains($0) }
    }

    var body: some View {
        NavigationStack {
            Form {
                Section(l.t("Servergegevens", "Server details")) {
                    TextField(l.t("Naam", "Name"), text: $name)
                    TextField(l.t("Adres (bijv. 192.168.1.20)", "Address (e.g. 192.168.1.20)"), text: $host)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    TextField(l.t("Poort", "Port"), text: $portText)
                        .keyboardType(.numberPad)
                    TextField(l.t("Gebruiker", "User"), text: $user)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()

                    Button {
                        fetchHostKey()
                    } label: {
                        HStack {
                            Text(l.t("Sleutel van server ophalen", "Fetch server key"))
                                .foregroundStyle(SmidviPalette.accent)
                            Spacer()
                            if busy { ProgressView().controlSize(.small) }
                        }
                    }
                    .disabled(busy || host.trimmingCharacters(in: .whitespaces).isEmpty)

                    if let fetched = fetchedHostKey {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(l.t("Controleer deze vingerafdruk voordat je bewaart:", "Check this fingerprint before saving:"))
                                .font(.caption)
                                .foregroundStyle(SmidviPalette.soft)
                            Text(fetched.fingerprint)
                                .font(.system(.caption, design: .monospaced))
                                .foregroundStyle(SmidviPalette.ok)
                                .textSelection(.enabled)
                        }
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Welke agents mogen deze server gebruiken?", "Which agents may use this server?")) {
                    ForEach(store.agents) { agent in
                        Toggle(agent.name, isOn: Binding(
                            get: { selectedAgents.contains(agent.id) },
                            set: { on in
                                if on { selectedAgents.insert(agent.id) }
                                else {
                                    selectedAgents.remove(agent.id)
                                    loadRemovedKeyIfNeeded(agent.id)
                                }
                            }
                        ))
                        .tint(SmidviPalette.accentFill)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if !removedAgentIds.isEmpty {
                    Section(l.t("Let op: sleutel op server intrekken", "Note: revoke key on server")) {
                        Text(l.t("Als je een agent weghaalt, blijft zijn sleutel op de server geldig. Verwijder daar de regel uit authorized_keys:",
                                 "When you remove an agent, its key stays valid on the server. Remove its line from authorized_keys there:"))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.warn)
                        ForEach(removedAgentIds, id: \.self) { aid in
                            if let key = removedKeys[aid] {
                                Text(key.public)
                                    .font(.system(.caption2, design: .monospaced))
                                    .textSelection(.enabled)
                            }
                        }
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(existing == nil ? l.t("SSH-server toevoegen", "Add SSH server") : l.t("SSH-server bewerken", "Edit SSH server"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Annuleer", "Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) { save() }
                        .disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty || host.trimmingCharacters(in: .whitespaces).isEmpty || user.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                if let existing {
                    name = existing.name
                    host = existing.host
                    portText = "\(existing.port)"
                    user = existing.user
                    hostKey = existing.host_key
                    selectedAgents = Set(existing.agents)
                }
            }
        }
    }

    private func loadRemovedKeyIfNeeded(_ agentId: String) {
        guard removedKeys[agentId] == nil else { return }
        Task {
            if case .sshAgentKey(let k) = try? await store.askRaw(.sshAgentKey(agent: agentId)) {
                removedKeys[agentId] = k
            }
        }
    }

    private func fetchHostKey() {
        guard let port = UInt16(portText.trimmingCharacters(in: .whitespaces)), port > 0 else {
            store.showToast(l.t("De poort is niet geldig.", "The port is not valid."), isError: true)
            return
        }
        busy = true
        Task {
            defer { busy = false }
            if case .sshHostKey(let k) = await store.runAction(.sshHostKey(host: host.trimmingCharacters(in: .whitespaces), port: port)) {
                fetchedHostKey = k
                hostKey = k.host_key
            }
        }
    }

    private func save() {
        guard let port = UInt16(portText.trimmingCharacters(in: .whitespaces)), port > 0 else {
            store.showToast(l.t("De poort is niet geldig.", "The port is not valid."), isError: true)
            return
        }
        busy = true
        var server = existing ?? SshServer()
        server.name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        server.host = host.trimmingCharacters(in: .whitespacesAndNewlines)
        server.port = port
        server.user = user.trimmingCharacters(in: .whitespacesAndNewlines)
        server.host_key = hostKey
        server.agents = Array(selectedAgents)
        Task {
            defer { busy = false }
            if await store.runAction(.saveSshServer(server), successToast: l.t("SSH-server bewaard.", "SSH server saved.")) != nil {
                await store.loadSshServers()
                dismiss()
            }
        }
    }
}

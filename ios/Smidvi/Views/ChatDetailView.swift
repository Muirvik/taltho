// Full-parity conversation detail view: streaming, Markdown code blocks, grouped steps, per-chat model picker,
// @mentions, voice dictation & read-aloud, Vault references, threads/rooms management, attachments & approval cards.

import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

private struct PickedVideo: Transferable {
    let data: Data
    let ext: String

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { file in
            let ext = file.file.pathExtension.lowercased()
            let data = try Data(contentsOf: file.file)
            return PickedVideo(data: data, ext: ext.isEmpty ? "mov" : ext)
        }
    }
}

struct ChatDetailView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    let chatId: String

    @State private var draft: String = ""
    @State private var pendingFiles: [SmidviFile] = []
    @State private var uploading: Bool = false
    @State private var selectedPhoto: PhotosPickerItem?
    @State private var showDocPicker: Bool = false
    @State private var sending: Bool = false

    @State private var showModelSheet: Bool = false
    @State private var showMediaSheet: Bool = false
    @State private var showEditRoom: Bool = false
    @State private var showEditAgent: Bool = false
    @State private var confirmDeleteThread: Bool = false
    @State private var previewFile: SmidviFile?
    @State private var highlightedMessageId: String?

    @StateObject private var voice = VoiceController()

    private var l: L10n { store.l10n }
    private var chat: Chat? { store.chat(for: chatId) }
    private var messages: [ChatMessage] { store.messagesByChat[chatId] ?? [] }
    private var chatQuestions: [Question] { store.questions(for: chatId) }
    private var isWorking: Bool { store.isWorking(chatId: chatId) }
    private var waitingAgents: [Agent] { store.waitingAgents(for: chatId) }
    private var primaryAgent: Agent? { chat?.members.first.flatMap { store.agent(for: $0) } }
    private var filesOff: Bool {
        chat?.members.contains { store.agent(for: $0)?.limits?.no_files == true } ?? false
    }
    private var filesOffLabel: String { l.t("Bijlagen staan uit voor deze chat.", "Attachments are disabled for this chat.") }
    private var isMuted: Bool { store.pushState.muted.contains(chatId) }

    private var chatBgColor: Color {
        SmidviPalette.chatBackground(for: store.settings.preferences.chat_background)
    }

    var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 12) {
                        if store.hasMoreByChat[chatId] == true, let oldest = messages.first?.seq {
                            Button {
                                Task { await store.loadMessages(chatId: chatId, before: oldest) }
                            } label: {
                                Text(l.t("Oudere berichten laden", "Load older messages"))
                                    .font(.footnote.weight(.medium))
                                    .foregroundStyle(SmidviPalette.accent)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 8)
                            }
                        }

                        if messages.isEmpty && !isWorking && waitingAgents.isEmpty, let chat {
                            emptyChatHint(for: chat)
                        }

                        ForEach(Array(messages.enumerated()), id: \.element.id) { idx, message in
                            let showDay = idx == 0 || !SmidviFormat.sameDay(messages[idx - 1].at, message.at)
                            if showDay && message.at > 0 {
                                Text(SmidviFormat.dayName(message.at, l: l))
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(SmidviPalette.faint)
                                    .frame(maxWidth: .infinity)
                                    .padding(.top, idx == 0 ? 2 : 10)
                            }
                            MessageBubble(
                                message: message,
                                inRoom: chat?.kind == .room,
                                tone: chat?.kind == .room ? nil : primaryAgent.map(SmidviPalette.hex(of:)),
                                joined: idx > 0 && !showDay && messages[idx - 1].author == message.author && message.at - messages[idx - 1].at < 300_000,
                                highlighted: highlightedMessageId == message.id,
                                onTapFile: { file in previewFile = file }
                            )
                            .modifier(Arrives(at: message.at, fromRight: message.author == .owner))
                            .id(message.id)
                        }

                        ForEach(store.outbox.filter { $0.chat == chatId }) { letter in waiting(letter) }

                        if !store.isViewer {
                            ForEach(chatQuestions) { question in
                                QuestionCard(question: question)
                            }
                        }

                        ForEach(waitingAgents) { waitingAgent in
                            waitingRow(for: waitingAgent)
                        }

                        if isWorking && waitingAgents.isEmpty && messages.last?.state != .working {
                            HStack(spacing: 10) {
                                Text(l.t("Denkt na", "Thinking")).foregroundStyle(SmidviPalette.soft)
                                HeatLine()
                            }
                                .padding(.horizontal, 16)
                                .padding(.vertical, 10)
                                .background(SmidviPalette.bubble, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                                .id("working-indicator")
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 16)
                    Color.clear.frame(height: 1).id(Self.end)
                }
                .scrollDismissesKeyboard(.interactively)
                // A question that was already waiting is in view too.
                .onAppear {
                    if store.jumpTargetMessageId == nil { proxy.scrollTo(Self.end, anchor: .bottom) }
                }
                .background(chatBgColor)
                .onChange(of: messages.count) { _, _ in
                    if highlightedMessageId == nil {
                        scrollToBottom(proxy)
                    }
                }
                .onChange(of: messages.last?.parts.count) { _, _ in
                    if highlightedMessageId == nil {
                        scrollToBottom(proxy)
                    }
                }
                .onChange(of: chatQuestions.count) { _, _ in
                    scrollToBottom(proxy)
                }
                .task(id: store.jumpTargetMessageId) {
                    guard let target = store.jumpTargetMessageId else { return }
                    await jumpToTargetMessage(target, proxy: proxy)
                }
            }

            if store.isViewer {
                Text(l.t("Alleen lezen", "Read only"))
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.faint)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .background(SmidviPalette.side)
            } else {
                composer
            }
        }
        .background(chatBgColor.ignoresSafeArea())
        .navigationTitle(chat.map { store.chatTitle($0) } ?? "Smidvi")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) { who }
            ToolbarItem(placement: .topBarTrailing) {
                if !store.isMember || store.pushState.subscribed {
                    Menu { choices } label: { Image(systemName: "ellipsis").foregroundStyle(SmidviPalette.ink) }
                        .accessibilityLabel(l.t("Meer", "More"))
                }
            }
        }
        .task {
            await store.openChat(chatId)
        }
        .onDisappear {
            voice.stopDictation()
            voice.stopSpeaking()
            Task { await store.closeChat(chatId) }
        }
        .sheet(isPresented: $showModelSheet) {
            if let chat, let agent = primaryAgent {
                ChatModelSheet(chat: chat, agent: agent)
            }
        }
        .sheet(isPresented: $showMediaSheet) {
            ChatMediaSheet(
                chat: chat,
                primaryAgent: primaryAgent,
                latestReplyText: latestAgentReplyText,
                voice: voice,
                onInsertDraft: { text in
                    if draft.isEmpty { draft = text }
                    else { draft += (draft.hasSuffix(" ") ? "" : " ") + text }
                }
            )
        }
        .sheet(isPresented: $showEditRoom) {
            if let chat {
                RoomEditorView(existing: chat, onSaved: { _ in showEditRoom = false }, onDeleted: { dismiss() })
            }
        }
        .sheet(isPresented: $showEditAgent) {
            if let agent = primaryAgent {
                NavigationStack {
                    AgentEditorView(existing: agent, onSaved: { _ in showEditAgent = false }, onDeleted: { dismiss() })
                }
            }
        }
        .sheet(item: $previewFile) { file in
            FilePreviewSheet(file: file)
        }
        .confirmationDialog(
            l.t("Thread definitief verwijderen?", "Delete this thread permanently?"),
            isPresented: $confirmDeleteThread,
            titleVisibility: .visible
        ) {
            Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                Task {
                    if await store.deleteChat(chatId) { dismiss() }
                }
            }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
        .onChange(of: selectedPhoto) { _, item in
            guard let item else { return }
            Task {
                uploading = true
                defer { uploading = false; selectedPhoto = nil }
                let movie = item.supportedContentTypes.contains { $0.conforms(to: .movie) }
                let stamp = Int(Date().timeIntervalSince1970)
                if movie, let clip = try? await item.loadTransferable(type: PickedVideo.self) {
                    await handleUpload(name: "video-\(stamp).\(clip.ext)", data: clip.data)
                } else if !movie, let data = try? await item.loadTransferable(type: Data.self) {
                    // Preserve animated GIFs. Convert camera HEIC to a format accepted by vision models.
                    let ext = item.supportedContentTypes.first?.preferredFilenameExtension?.lowercased() ?? "jpg"
                    if ["heic", "heif", "avif"].contains(ext), let jpeg = UIImage(data: data)?.jpegData(compressionQuality: 0.9) {
                        await handleUpload(name: "photo-\(stamp).jpg", data: jpeg)
                    } else {
                        await handleUpload(name: "photo-\(stamp).\(ext)", data: data)
                    }
                } else {
                    store.showToast(l.t("Bestand kon niet worden gelezen.", "Could not read file."), isError: true)
                }
            }
        }
        .fileImporter(isPresented: $showDocPicker, allowedContentTypes: [.item]) { result in
            guard case .success(let url) = result else { return }
            Task {
                uploading = true
                defer { uploading = false }
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                if let data = try? Data(contentsOf: url) {
                    await handleUpload(name: url.lastPathComponent, data: data)
                } else {
                    store.showToast(l.t("Bestand kon niet worden gelezen.", "Could not read file."), isError: true)
                }
            }
        }
    }

    private var roomAgents: [Agent] {
        chat?.kind == .room ? chat?.members.compactMap { store.agent(for: $0) } ?? [] : []
    }

    /// The face, the name and what it is for.
    private var who: some View {
        HStack(spacing: 8) {
            if !roomAgents.isEmpty {
                RoomFaces(agents: roomAgents, size: 30, busy: isWorking)
            } else if let agent = primaryAgent {
                AgentFaceView(agent: agent, size: 30, busy: isWorking)
            }
            VStack(alignment: .leading, spacing: 0) {
                Text(chat.map { store.chatTitle($0) } ?? "Smidvi")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(SmidviPalette.ink)
                    .lineLimit(1)
                if !whoBelow.isEmpty {
                    // Two lines, so a long description is not cut off in the middle.
                    Text(whoBelow).font(.caption2).foregroundStyle(SmidviPalette.faint)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .padding(.leading, 6)
        .padding(.trailing, 16)
        .padding(.vertical, 3)
        .frame(minHeight: 44)
        .background(SmidviPalette.surface2, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .frame(maxWidth: 240)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }

    private var whoBelow: String {
        guard let chat else { return "" }
        switch chat.kind {
        case .direct: return primaryAgent?.role ?? ""
        case .room: return chat.members.compactMap { store.agent(for: $0)?.name }.joined(separator: ", ")
        case .thread: return primaryAgent?.name ?? ""
        }
    }

    @ViewBuilder
    private var choices: some View {
        if let chat, !store.isMember {
            if chat.kind != .room && primaryAgent != nil {
                Button { showModelSheet = true } label: { Label(modelButtonLabel, systemImage: "cpu") }
            }
            switch chat.kind {
            case .direct:
                Button {
                    Task {
                        if let thread = await store.createThread(from: chat) { store.jumpToChat(thread.id) }
                    }
                } label: {
                    Label(l.t("Nieuwe thread", "New thread"), systemImage: "bubble.left.and.text.bubble.right")
                }
                if primaryAgent != nil {
                    Button { showEditAgent = true } label: { Label(l.t("Agent aanpassen", "Edit agent"), systemImage: "slider.horizontal.3") }
                }
            case .room:
                Button { showEditRoom = true } label: { Label(l.t("Kanaal aanpassen", "Edit channel"), systemImage: "slider.horizontal.3") }
            case .thread:
                Button {
                    var updated = chat
                    updated.archived.toggle()
                    Task {
                        if await store.saveChat(updated) != nil {
                            store.showToast(updated.archived ? l.t("Thread gearchiveerd", "Thread archived") : l.t("Thread teruggezet", "Thread restored"))
                            if updated.archived { dismiss() }
                        }
                    }
                } label: {
                    Label(chat.archived ? l.t("Terugzetten", "Restore") : l.t("Archiveren", "Archive"),
                          systemImage: chat.archived ? "arrow.uturn.backward" : "archivebox")
                }
                Button(role: .destructive) { confirmDeleteThread = true } label: { Label(l.t("Verwijder thread", "Delete thread"), systemImage: "trash") }
            }
        }
        if store.pushState.subscribed {
            Button {
                Task { await store.toggleMuteChat(chatId) }
            } label: {
                Label(isMuted ? l.t("Meldingen weer aan", "Unmute") : l.t("Meldingen dempen", "Mute"), systemImage: isMuted ? "bell" : "bell.slash")
            }
        }
    }

    private func handleUpload(name: String, data: Data) async {
        guard !filesOff else { store.showToast(filesOffLabel, isError: true); return }
        let limit = store.maxUploadMB
        if !(store.isMember && limit == 0) && UInt64(data.count) > limit * 1_048_576 {
            store.showToast(l.t("{0}: te groot, het maximum is {1} MB", "{0}: too large, the limit is {1} MB", "\(name)", "\(limit)"), isError: true)
            return
        }
        do {
            let uploaded = try await store.uploadAttachment(fileName: name, data: data, chatId: chatId)
            pendingFiles.append(uploaded)
        } catch let err as SmidviError {
            store.showToast(err.localized(l), isError: true)
        } catch {
            store.showToast(error.localizedDescription, isError: true)
        }
    }

    private var latestAgentReplyText: String {
        messages.reversed().first {
            if case .agent = $0.author { return !$0.plainText.isEmpty }
            return false
        }?.plainText ?? ""
    }

    private func emptyChatHint(for chat: Chat) -> some View {
        VStack(spacing: 12) {
            if !roomAgents.isEmpty {
                RoomFaces(agents: roomAgents, size: 96).padding(.bottom, 8)
            } else if let agent = primaryAgent {
                AgentFaceView(agent: agent, size: 96).padding(.bottom, 8)
            }
            Text(chat.kind == .room
                 ? l.t("Zet @ en een naam in je bericht om iemand aan te spreken. Zonder naam antwoordt de eerste agent.",
                       "Put @ and a name in your message to call someone. Without a name the first agent answers.")
                 : (chat.kind == .thread
                    ? l.t("Dit is een losse thread voor één onderwerp, apart van je hoofdgesprek.",
                          "This is a separate thread for one topic, apart from your main chat.")
                    : l.t("Stel een vraag of geef een opdracht.",
                          "Ask a question or give it something to do.")))
            .font(.subheadline)
            .foregroundStyle(SmidviPalette.soft)
            .multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 32)
        .padding(.horizontal, 16)
    }

    private func scrollToBottom(_ proxy: ScrollViewProxy) {
        withAnimation(.easeOut(duration: 0.2)) { proxy.scrollTo(Self.end, anchor: .bottom) }
    }

    /// The empty line below the last message and question.
    private static let end = "end"

    private func jumpToTargetMessage(_ targetId: String, proxy: ScrollViewProxy) async {
        store.jumpTargetMessageId = nil
        for _ in 0..<25 {
            if messages.contains(where: { $0.id == targetId }) { break }
            guard store.hasMoreByChat[chatId] == true, let oldest = messages.first?.seq else { break }
            await store.loadMessages(chatId: chatId, before: oldest)
        }
        if messages.contains(where: { $0.id == targetId }) {
            highlightedMessageId = targetId
            withAnimation { proxy.scrollTo(targetId, anchor: .center) }
            try? await Task.sleep(nanoseconds: 2_500_000_000)
            if highlightedMessageId == targetId { highlightedMessageId = nil }
        } else {
            store.showToast(l.t("Dit bericht staat te ver terug.", "This message is too far back."), isError: true)
        }
    }

    // MARK: - Mention Autocomplete

    private var mentionCandidates: [Agent] {
        guard let chat, chat.kind == .room else { return [] }
        guard let atIdx = draft.lastIndex(of: "@") else { return [] }
        if atIdx > draft.startIndex {
            let prev = draft[draft.index(before: atIdx)]
            if prev.isLetter || prev.isNumber { return [] }
        }
        let query = String(draft[draft.index(after: atIdx)...])
        if query.contains(where: \.isWhitespace) { return [] }
        let clean = SmidviHelpers.handle(query)
        return chat.members
            .compactMap { store.agent(for: $0) }
            .filter { clean.isEmpty || $0.handle.hasPrefix(clean) }
    }

    private func applyMention(_ handle: String) {
        guard let atIdx = draft.lastIndex(of: "@") else { return }
        draft = String(draft[..<atIdx]) + "@\(handle) "
    }

    // MARK: - Per-chat Model Button Label

    private var modelButtonLabel: String {
        guard let agent = primaryAgent, let chat else { return "" }
        let brain = store.brain(for: agent.brain)
        var merged = agent.options
        for (k, v) in chat.options { merged[k] = v }

        func pickName(_ category: String) -> String? {
            guard let setting = brain?.settings.first(where: { $0.category == category }) else { return nil }
            let val = (merged[setting.id] ?? setting.value).stringValue ?? ""
            guard !val.isEmpty else { return nil }
            return setting.choices.first(where: { $0.value == val })?.name ?? val
        }
        let parts = [pickName("model"), pickName("thought_level")].compactMap { $0 }
        if !parts.isEmpty { return parts.joined(separator: ", ") }
        if let name = brain?.name, !name.isEmpty { return name }
        return agent.brain.isEmpty ? l.t("Kies een AI", "Choose an AI") : agent.brain
    }

    /// A message that was written without a line. It goes out by itself later.
    private func waiting(_ letter: Letter) -> some View {
        VStack(alignment: .trailing, spacing: 4) {
            Text(([letter.text] + letter.files.map(\.name)).filter { !$0.isEmpty }.joined(separator: "\n"))
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .background(SmidviPalette.bubble, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .opacity(0.7)
            HStack(spacing: 12) {
                if let problem = letter.problem {
                    Label(problem, systemImage: "exclamationmark.circle").foregroundStyle(SmidviPalette.bad)
                    Button(l.t("Opnieuw", "Try again")) { store.retryLetter(letter.id) }.foregroundStyle(SmidviPalette.accent)
                } else {
                    Label(store.connection == .connected ? l.t("Wordt verstuurd", "Being sent") : l.t("Wacht op verbinding", "Waiting for a connection"), systemImage: "clock")
                }
                Button(l.t("Verwijderen", "Delete")) { store.outbox.removeAll { $0.id == letter.id } }.foregroundStyle(SmidviPalette.bad)
            }
            .font(.caption2)
            .foregroundStyle(SmidviPalette.faint)
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.leading, 48)
    }

    // MARK: - Composer

    private var composer: some View {
        VStack(alignment: .leading, spacing: 8) {
            if !mentionCandidates.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        Button {
                            applyMention(l.lang == .nl ? "iedereen" : "everyone")
                        } label: {
                            Text(l.lang == .nl ? "@iedereen" : "@everyone")
                                .font(.caption.weight(.semibold))
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(SmidviPalette.accent.opacity(0.2))
                                .foregroundStyle(SmidviPalette.accent)
                                .clipShape(Capsule())
                        }
                        ForEach(mentionCandidates) { agent in
                            Button {
                                applyMention(agent.handle)
                            } label: {
                                HStack(spacing: 8) {
                                    AgentFaceView(agent: agent, size: 18)
                                    Text("@\(agent.handle)")
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(SmidviPalette.ink)
                                }
                                .padding(.horizontal, 12)
                                .padding(.vertical, 4)
                                .background(SmidviPalette.surface2)
                                .clipShape(Capsule())
                            }
                        }
                    }
                }
            }

            if let chat, !chat.suggestion.isEmpty, draft.isEmpty, pendingFiles.isEmpty, !isWorking {
                Button { draft = chat.suggestion } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "text.bubble").foregroundStyle(SmidviPalette.faint)
                        Text(chat.suggestion).lineLimit(2).multilineTextAlignment(.leading)
                    }
                    .font(.subheadline)
                    .foregroundStyle(SmidviPalette.soft)
                    .padding(.horizontal, 14)
                    .frame(minHeight: 44)
                    .background(SmidviPalette.surface2, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                }
                .accessibilityLabel(l.t("Voorstel overnemen: ", "Use suggestion: ") + chat.suggestion)
            }

            if !pendingFiles.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(pendingFiles) { file in
                            HStack(spacing: 8) {
                                Image(systemName: file.isImage ? "photo" : (file.isVideo ? "film" : "doc"))
                                    .font(.caption)
                                Text(file.name)
                                    .font(.caption)
                                    .lineLimit(1)
                                Button {
                                    pendingFiles.removeAll { $0.id == file.id }
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .font(.caption)
                                        .foregroundStyle(SmidviPalette.faint)
                                }
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 8)
                            .background(SmidviPalette.surface2)
                            .clipShape(Capsule())
                        }
                    }
                }
            }

            if filesOff {
                Text(filesOffLabel).font(.caption).foregroundStyle(SmidviPalette.faint)
            }
            HStack(alignment: .bottom, spacing: 8) {
                Menu {
                    PhotosPicker(selection: $selectedPhoto, matching: .any(of: [.images, .videos]), preferredItemEncoding: .current) {
                        Label(l.t("Foto of video kiezen", "Choose photo or video"), systemImage: "photo.on.rectangle")
                    }
                    Button {
                        showDocPicker = true
                    } label: {
                        Label(l.t("Bestand kiezen", "Choose file"), systemImage: "doc")
                    }
                } label: {
                    if uploading {
                        ProgressView().frame(width: 44, height: 44)
                    } else {
                        RoundKey(icon: "plus")
                    }
                }
                .disabled(filesOff || uploading)
                .accessibilityLabel(filesOff ? filesOffLabel : l.t("Bestand toevoegen", "Add a file"))

                HStack(alignment: .bottom, spacing: 0) {
                    TextField(chat?.kind == .room || primaryAgent == nil ? l.t("Bericht", "Message") : l.t("Bericht aan {0}", "Message {0}", primaryAgent?.name ?? ""), text: $draft, axis: .vertical)
                        .lineLimit(1...6)
                        .padding(.leading, 16)
                        .padding(.vertical, 11)
                        .foregroundStyle(SmidviPalette.ink)
                    Button {
                        showMediaSheet = true
                    } label: {
                        Image(systemName: "mic")
                            .font(.system(size: 17))
                            .foregroundStyle(SmidviPalette.soft)
                            .frame(width: 44, height: 44)
                            .contentShape(Rectangle())
                    }
                    .accessibilityLabel(l.t("Spraak en kluis", "Voice and vault"))
                }
                .background(SmidviPalette.surface2, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(SmidviPalette.edge, lineWidth: 1))

                if isWorking && !canSend {
                    Button {
                        Task { await store.stopChat(chatId) }
                    } label: {
                        RoundKey(icon: "stop.fill")
                    }
                    .accessibilityLabel(l.t("Stoppen", "Stop"))
                } else if canSend {
                    Button {
                        send()
                    } label: {
                        RoundKey(icon: "arrow.up", filled: true)
                    }
                    .accessibilityLabel(l.t("Versturen", "Send"))
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(chatBgColor)
        .animation(.easeOut(duration: 0.15), value: canSend)
    }

    @ViewBuilder
    private func waitingRow(for agent: Agent) -> some View {
        let candidates = reassignCandidates(excluding: agent.id)
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                waitingLabel(for: agent)
                if !store.isViewer && !candidates.isEmpty {
                    askSomeoneElseMenu(from: agent, candidates: candidates)
                }
            }
            VStack(alignment: .leading, spacing: 8) {
                waitingLabel(for: agent)
                if !store.isViewer && !candidates.isEmpty {
                    askSomeoneElseMenu(from: agent, candidates: candidates)
                }
            }
        }
        .padding(.horizontal, 4)
        .padding(.vertical, 4)
    }

    private func waitingLabel(for agent: Agent) -> some View {
        HStack(spacing: 6) {
            Image(systemName: "hourglass")
                .font(.footnote)
                .foregroundStyle(SmidviPalette.faint)
            Text(l.t("Wachten: {0} maakt eerst een andere taak af", "Waiting: {0} is finishing another task first", agent.name))
                .font(.footnote)
                .foregroundStyle(SmidviPalette.soft)
        }
    }

    private func reassignCandidates(excluding agentId: String) -> [Agent] {
        var list = store.agents.filter { $0.id != agentId }
        if let chat, chat.kind == .room {
            if store.isMember {
                list = list.filter { chat.members.contains($0.id) }
            } else {
                list.sort { lhs, rhs in
                    let lIn = chat.members.contains(lhs.id)
                    let rIn = chat.members.contains(rhs.id)
                    if lIn != rIn { return lIn }
                    return lhs.name.localizedCaseInsensitiveCompare(rhs.name) == .orderedAscending
                }
            }
        }
        return list
    }

    private func askSomeoneElseMenu(from agent: Agent, candidates: [Agent]) -> some View {
        Menu {
            ForEach(candidates) { other in
                Button {
                    Task {
                        if let target = await store.reassignWaiting(chatId: chatId, from: agent.id, to: other.id),
                           target.id != chatId {
                            store.requestedChatId = target.id
                        }
                    }
                } label: {
                    let suffix = store.isAgentWorking(other.id) ? " (\(l.t("Bezig", "Busy")))" : ""
                    Text(other.name + suffix)
                }
            }
        } label: {
            Text(l.t("Iemand anders vragen", "Ask someone else"))
                .font(.footnote.weight(.medium))
                .foregroundStyle(SmidviPalette.ink)
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(SmidviPalette.surface2, in: Capsule())
                .overlay(Capsule().stroke(SmidviPalette.edge, lineWidth: 1))
        }
    }

    private var canSend: Bool {
        !sending && !uploading && (!filesOff || pendingFiles.isEmpty) && (!draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !pendingFiles.isEmpty)
    }

    private func send() {
        let text = draft
        let files = pendingFiles
        draft = ""
        pendingFiles = []
        sending = true
        Task {
            defer { sending = false }
            let ok = await store.sendMessage(chatId: chatId, text: text, files: files)
            if !ok {
                draft = text
                pendingFiles = files
            }
        }
    }
}

// MARK: - Chat Media Sheet (Dictate, Read Aloud, Vault Reference)

private struct ChatMediaSheet: View {
    @Environment(\.scenePhase) private var scenePhase
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let chat: Chat?
    let primaryAgent: Agent?
    let latestReplyText: String
    @ObservedObject var voice: VoiceController
    let onInsertDraft: (String) -> Void

    @State private var vaultRefs: [VaultItem] = []
    @State private var loadingVault: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        NavigationStack {
            List {
                Section(l.t("Dicteren", "Dictate")) {
                    Text(l.t("TinyASR herkent spraak op dit apparaat in de taal van de app. Spreek maximaal één minuut en controleer de tekst.",
                             "TinyASR recognises speech on this device in the app language. Speak for up to one minute and check the text."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)

                    HStack(spacing: 12) {
                        Button {
                            if voice.isRecording {
                                voice.finishDictation(language: store.language, l: l)
                            } else {
                                Task { await voice.startDictation(language: store.language, l: l) }
                            }
                        } label: {
                            Label(voice.isRecording ? l.t("Stop opname", "Stop recording") : l.t("Microfoon starten", "Start microphone"),
                                  systemImage: voice.isRecording ? "stop.circle.fill" : "mic.fill")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(voice.isRecording ? SmidviPalette.bad : SmidviPalette.accent)
                        }
                        .disabled(voice.processing)
                        .buttonStyle(.borderless)
                        Spacer()
                        if voice.isRecording || voice.processing {
                            ProgressView().controlSize(.small)
                        }
                    }

                    if !voice.statusMessage.isEmpty {
                        Text(voice.statusMessage)
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.soft)
                    }

                    TextEditor(text: $voice.transcript)
                        .accessibilityLabel(l.t("Gesproken tekst", "Transcript"))
                        .disabled(voice.isRecording || voice.processing)
                        .frame(minHeight: 80)

                    Button {
                        let text = voice.transcript.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard !text.isEmpty else { return }
                        voice.stopDictation()
                        onInsertDraft(text)
                        voice.transcript = ""
                        dismiss()
                    } label: {
                        Text(l.t("In concept zetten", "Insert into draft"))
                            .font(.subheadline.weight(.semibold))
                            .frame(maxWidth: .infinity)
                    }
                    .disabled(voice.processing || voice.isRecording || voice.transcript.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .foregroundStyle(SmidviPalette.accent)
                }
                .listRowBackground(SmidviPalette.raised)

                Section(l.t("Laatste antwoord voorlezen", "Read latest reply")) {
                    if latestReplyText.isEmpty {
                        Text(l.t("Geen antwoord in beeld.", "No reply available."))
                            .font(.footnote)
                            .foregroundStyle(SmidviPalette.faint)
                    } else {
                        Button {
                            if voice.isSpeaking {
                                voice.stopSpeaking()
                            } else {
                                let voicePref = primaryAgent.flatMap { ag in
                                    store.settings.defaults.voices.first(where: { $0.agent == ag.id })?.answer
                                }
                                voice.speak(latestReplyText, voiceName: voicePref, language: store.language)
                            }
                        } label: {
                            Label(voice.isSpeaking ? l.t("Stop voorlezen", "Stop reading") : l.t("Voorlezen", "Read aloud"),
                                  systemImage: voice.isSpeaking ? "speaker.slash.fill" : "speaker.wave.2.fill")
                                .foregroundStyle(SmidviPalette.accent)
                        }
                        .disabled(voice.isRecording || voice.processing)
                    }
                }
                .listRowBackground(SmidviPalette.raised)

                if !store.isMember, let chat, chat.kind == .direct, let agent = primaryAgent {
                    Section(l.t("Kluisverwijzing", "Vault reference")) {
                        Text(l.t("Alleen de variabelenaam komt in je concept. De sleutel blijft buiten de chat.",
                                 "Only the variable name is inserted into your draft. The key stays out of chat."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)

                        if loadingVault {
                            ProgressView()
                        } else if vaultRefs.isEmpty {
                            Text(l.t("Geen API-sleutel met variabelenaam toegewezen aan {0}.", "No named API key granted to {0}.", "\(agent.name)"))
                                .font(.footnote)
                                .foregroundStyle(SmidviPalette.faint)
                        } else {
                            ForEach(vaultRefs) { item in
                                Button {
                                    let hint = l.t("Gebruik de omgevingsvariabele {0} zonder de waarde te tonen.", "Use the environment variable {0} without displaying its value.", "\(item.env_name)")
                                    onInsertDraft(hint)
                                    dismiss()
                                } label: {
                                    HStack {
                                        Text(item.name).foregroundStyle(SmidviPalette.ink)
                                        Spacer()
                                        Text(item.env_name)
                                            .font(.system(.caption, design: .monospaced))
                                            .foregroundStyle(SmidviPalette.accent)
                                    }
                                }
                            }
                        }
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
            }
            .scrollContentBackground(.hidden)
            .background(SmidviPalette.bg.ignoresSafeArea())
            .navigationTitle(l.t("Spraak en hulpmiddelen", "Voice and tools"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) {
                        voice.stopDictation()
                        dismiss()
                    }
                }
            }
            .onDisappear { voice.stopDictation() }
            .onChange(of: scenePhase) { _, phase in
                if phase == .background { voice.stopDictation() }
            }
            .task {
                guard !store.isMember, let agent = primaryAgent else { return }
                loadingVault = true
                defer { loadingVault = false }
                if case .vaultItems(let items) = try? await store.askRaw(.vaultItems) {
                    vaultRefs = items.filter {
                        $0.kind == .apiKey && $0.agents.contains(agent.id) && !$0.env_name.isEmpty
                    }
                }
            }
        }
    }
}

// MARK: - Message Rendering

private struct MessageBubble: View {
    @EnvironmentObject private var store: AppStore
    let message: ChatMessage
    let inRoom: Bool
    /// The colour of the agent you talk to; a room has no single one.
    let tone: String?
    /// The message above is from the same one, just before.
    let joined: Bool
    let highlighted: Bool
    let onTapFile: (SmidviFile) -> Void

    private var l: L10n { store.l10n }
    private var isOwner: Bool { message.author == .owner }
    private var prefs: PersonalSettings { store.settings.preferences }

    private var authorLabel: String {
        switch message.author {
        case .owner: return store.ownerName.isEmpty ? l.t("Jij", "You") : store.ownerName
        case .smidvi: return "Smidvi"
        case .agent(let id): return store.agent(for: id)?.name ?? l.t("Verwijderde agent", "Deleted agent")
        }
    }

    private var bubbleBackground: Color {
        guard isOwner else { return SmidviPalette.bubble }
        let color = tone.map { SmidviPalette.fromHex($0) } ?? SmidviPalette.bubble
        switch prefs.bubble_style {
        case .full: return color
        case .tint: return color.opacity(0.28)
        case .off: return .clear
        }
    }

    private var bubbleInk: Color {
        guard isOwner, prefs.bubble_style == .full, let tone else { return SmidviPalette.ink }
        return SmidviPalette.ink(on: tone)
    }

    var body: some View {
        if message.author == .smidvi {
            smidviTaskRow
        } else {
            standardBubble
        }
    }

    private var smidviTaskRow: some View {
        let text = message.plainText
        return VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                Image(systemName: "play.fill")
                    .font(.caption2)
                    .foregroundStyle(SmidviPalette.accent)
                Text(text.isEmpty ? "Smidvi" : text)
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.soft)
                    .lineLimit(4)
                Spacer()
                if message.at > 0 {
                    Text(SmidviFormat.clock(message.at, timeZoneId: store.serverZone))
                        .font(.caption2)
                        .foregroundStyle(SmidviPalette.faint)
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(SmidviPalette.surface2.opacity(0.75))
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
    }

    private var standardBubble: some View {
        HStack(alignment: .top, spacing: 8) {
            if isOwner {
                Spacer(minLength: 48)
            } else if inRoom {
                Group {
                    if !joined, case .agent(let id) = message.author, let agent = store.agent(for: id) {
                        AgentFaceView(agent: agent, size: 32, busy: message.state == .working, still: message.state != .working)
                    } else {
                        Color.clear
                    }
                }
                .frame(width: 32, height: 32)
            }

            VStack(alignment: isOwner ? .trailing : .leading, spacing: 4) {
                if inRoom && !isOwner && !joined {
                    Text(authorLabel)
                        .font(.caption.weight(.medium))
                        .foregroundStyle(SmidviPalette.soft)
                        .padding(.horizontal, 16)
                }
                GroupedPartsView(
                    parts: message.parts,
                    working: message.state == .working,
                    onTapFile: onTapFile
                )
                .environment(\.bubble, BubbleLook(fill: bubbleBackground, ink: bubbleInk, outline: isOwner && prefs.bubble_style == .off))
                foot
            }
            .overlay {
                if highlighted {
                    RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(SmidviPalette.accent, lineWidth: 2).padding(-4)
                }
            }
            .contextMenu {
                if !message.plainText.isEmpty {
                    Button(action: copy) { Label(l.t("Kopieer bericht", "Copy message"), systemImage: "doc.on.doc") }
                }
            }

            if !isOwner { Spacer(minLength: 24) }
        }
        .padding(.top, joined ? -8 : 0)
    }

    private func copy() {
        UIPasteboard.general.string = message.plainText
        store.showToast(l.t("Gekopieerd", "Copied"))
    }

    @ViewBuilder
    private var foot: some View {
        let state = message.state == .failed ? l.t("Mislukt", "Failed") : message.state == .stopped ? l.t("Gestopt", "Stopped") : ""
        if !state.isEmpty || (!prefs.compact_messages && message.state != .working) {
            HStack(spacing: 8) {
                if !state.isEmpty {
                    Text(state).foregroundStyle(message.state == .failed ? SmidviPalette.bad : SmidviPalette.faint)
                }
                if !prefs.compact_messages {
                    if message.at > 0 { Text(SmidviFormat.clock(message.at, timeZoneId: store.serverZone)) }
                    if !message.plainText.isEmpty {
                        Button(action: copy) { Image(systemName: "doc.on.doc").frame(minWidth: 28, minHeight: 20).contentShape(Rectangle()) }
                            .accessibilityLabel(l.t("Kopieer bericht", "Copy message"))
                    }
                }
            }
            .font(.caption2)
            .foregroundStyle(SmidviPalette.faint)
            .padding(.horizontal, 16)
        }
    }
}

/// How the text of one message looks. Steps and files stay outside the bubble.
private struct BubbleLook {
    var fill: Color = SmidviPalette.bubble
    var ink: Color = SmidviPalette.ink
    var outline = false
}

private struct BubbleKey: EnvironmentKey { static let defaultValue = BubbleLook() }
private extension EnvironmentValues {
    var bubble: BubbleLook {
        get { self[BubbleKey.self] }
        set { self[BubbleKey.self] = newValue }
    }
}

private struct Bubble: ViewModifier {
    @Environment(\.bubble) private var look
    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .background(look.fill, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay {
                if look.outline { RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(SmidviPalette.edge, lineWidth: 1) }
            }
    }
}

private enum PartGroup: Identifiable {
    case steps(id: Int, items: [Part])
    case single(id: Int, part: Part)
    var id: Int {
        switch self {
        case .steps(let id, _): return id
        case .single(let id, _): return id
        }
    }
}

private struct GroupedPartsView: View {
    @EnvironmentObject private var store: AppStore
    let parts: [Part]
    let working: Bool
    let onTapFile: (SmidviFile) -> Void

    private var groups: [PartGroup] {
        var result: [PartGroup] = []
        var i = 0
        while i < parts.count {
            if parts[i].isStep {
                let start = i
                var collected: [Part] = []
                while i < parts.count && parts[i].isStep {
                    collected.append(parts[i])
                    i += 1
                }
                result.append(.steps(id: start, items: collected))
            } else {
                result.append(.single(id: i, part: parts[i]))
                i += 1
            }
        }
        return result
    }

    var body: some View {
        ForEach(groups) { group in
            switch group {
            case .steps(_, let items):
                StepsClusterView(
                    steps: items,
                    working: working,
                    defaultExpanded: store.settings.preferences.show_steps
                )
            case .single(_, let part):
                SinglePartView(part: part, onTapFile: onTapFile)
            }
        }
    }
}

private struct StepsClusterView: View {
    @EnvironmentObject private var store: AppStore
    let steps: [Part]
    let working: Bool
    let defaultExpanded: Bool
    @State private var expanded: Bool = false

    private var l: L10n { store.l10n }

    private var summaryTitle: String {
        if let last = steps.last {
            switch last {
            case .tool(let t):
                let name = t.title.isEmpty ? l.t("Hulpmiddel", "Tool") : t.title
                if working || steps.count == 1 { return name }
            case .thought:
                if working { return l.t("Denkt na", "Thinking") }
                if steps.count == 1 { return l.t("Nagedacht", "Thought") }
            default: break
            }
        }
        return "\(steps.count) \(l.t("stappen", "steps"))"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { withAnimation(.easeOut(duration: 0.15)) { expanded.toggle() } } label: { line }
                .buttonStyle(.press)
                .accessibilityValue(expanded ? l.t("Open", "Open") : l.t("Dicht", "Closed"))
            if expanded { list }
        }
        .padding(.horizontal, 14)
        .onAppear {
            if defaultExpanded { expanded = true }
        }
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(steps.enumerated()), id: \.offset) { _, step in
                switch step {
                case .thought(let raw):
                    if !raw.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        Text(raw.trimmingCharacters(in: .whitespacesAndNewlines))
                            .font(.footnote)
                            .foregroundStyle(SmidviPalette.soft)
                    }
                case .tool(let tool):
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 8) {
                            Image(systemName: toolIcon(tool.state))
                                .font(.caption)
                                .foregroundStyle(toolColor(tool.state))
                            Text(tool.title.isEmpty ? tool.kind : tool.title)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(SmidviPalette.ink)
                        }
                        if !tool.input.isEmpty && tool.input != tool.title {
                            Text(tool.input)
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(SmidviPalette.soft)
                                .textSelection(.enabled)
                        }
                        if !tool.output.isEmpty {
                            Text(tool.output)
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(SmidviPalette.faint)
                                .textSelection(.enabled)
                        }
                    }
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(SmidviPalette.surface2)
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                default: EmptyView()
                }
            }
        }
        .padding(.vertical, 4)
    }

    private var line: some View {
        HStack(spacing: 8) {
            if working {
                ProgressView().controlSize(.mini)
            } else {
                Image(systemName: "wrench.and.screwdriver")
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
            }
            Text(summaryTitle)
                .font(.caption.weight(.medium))
                .foregroundStyle(SmidviPalette.soft)
                .lineLimit(1)
            Image(systemName: "chevron.right")
                .font(.system(size: 10, weight: .semibold))
                .foregroundStyle(SmidviPalette.faint)
                .rotationEffect(.degrees(expanded ? 90 : 0))
        }
        .frame(minHeight: 32)
        .contentShape(Rectangle())
    }
}

private struct SinglePartView: View {
    @EnvironmentObject private var store: AppStore
    let part: Part
    let onTapFile: (SmidviFile) -> Void
    @Environment(\.bubble) private var look

    private var textFont: Font {
        switch store.settings.preferences.chat_text_size {
        case .small: return .subheadline
        case .normal: return .body
        case .large: return .title3
        }
    }

    var body: some View {
        switch part {
        case .text(let raw):
            if !raw.isEmpty {
                MarkdownView(text: raw, font: textFont, ink: look.ink).modifier(Bubble())
            }
        case .file(let file):
            AttachmentView(file: file, onTap: { onTapFile(file) })
        case .plan(let steps):
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(steps.enumerated()), id: \.offset) { _, step in
                    HStack(spacing: 8) {
                        Image(systemName: toolIcon(step.state))
                            .font(.caption)
                            .foregroundStyle(toolColor(step.state))
                        Text(step.text)
                            .font(.footnote)
                            .foregroundStyle(SmidviPalette.ink)
                    }
                }
            }
            .padding(8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(SmidviPalette.surface2)
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        case .notice(let level, let text):
            let isAcpNote = level == .info && !text.hasPrefix("#")
            if !isAcpNote || store.settings.preferences.show_acp_notices {
                Text(SmidviHelpers.routingNotice(text, l: store.l10n))
                    .font(.footnote)
                    .foregroundStyle(level == .error ? SmidviPalette.bad : (level == .warning ? SmidviPalette.warn : SmidviPalette.soft))
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background((level == .error ? SmidviPalette.bad : SmidviPalette.warn).opacity(0.12))
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
        case .thought, .tool:
            EmptyView()
        }
    }
}

private struct AttachmentView: View {
    @EnvironmentObject private var store: AppStore
    let file: SmidviFile
    let onTap: () -> Void
    @State private var imageData: Data?
    @State private var playingInlineVideo: Bool = false

    private var l: L10n { store.l10n }

    private var fileIcon: String {
        if file.isImage { return "photo" }
        if file.isVideo { return "film" }
        if file.isPdf { return "doc.richtext" }
        return "doc.fill"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if file.isImage, let imageData {
                Button(action: onTap) {
                    if file.isGif {
                        AnimatedImageView(data: imageData, maxPixelSize: 900)
                            .frame(maxHeight: 240)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            .overlay(alignment: .bottomLeading) {
                                Text(verbatim: "GIF")
                                    .font(.caption2.weight(.bold))
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(.black.opacity(0.65), in: Capsule())
                                    .foregroundStyle(.white)
                                    .padding(8)
                            }
                    } else if let uiImage = UIImage(data: imageData) {
                        Image(uiImage: uiImage)
                            .resizable()
                            .scaledToFit()
                            .frame(maxHeight: 240)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    }
                }
                .buttonStyle(.press)
            } else if file.isVideo {
                if playingInlineVideo {
                    SmidviVideoPlayerView(
                        file: file,
                        compact: true,
                        onCloseCompact: { playingInlineVideo = false }
                    )
                    .frame(maxWidth: 320)
                } else {
                    Button {
                        if file.isNativeVideo {
                            playingInlineVideo = true
                        } else {
                            onTap()
                        }
                    } label: {
                        ZStack {
                            RoundedRectangle(cornerRadius: 10, style: .continuous)
                                .fill(SmidviPalette.surface2)
                                .frame(maxWidth: 320)
                                .frame(height: 150)
                            VStack(spacing: 6) {
                                Image(systemName: file.isNativeVideo ? "play.circle.fill" : "film")
                                    .font(.system(size: 40))
                                    .foregroundStyle(SmidviPalette.accent)
                                if file.isNativeVideo {
                                    Text(l.t("Video afspelen", "Play video"))
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(SmidviPalette.ink)
                                }
                            }
                        }
                    }
                    .buttonStyle(.press)
                    .accessibilityLabel(file.isNativeVideo ? l.t("Video afspelen", "Play video") : file.name)
                }
            }

            Button(action: onTap) {
                HStack(spacing: 8) {
                    Image(systemName: fileIcon)
                        .foregroundStyle(SmidviPalette.accent)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(file.name.isEmpty ? l.t("Bestand", "File") : file.name)
                            .font(.footnote.weight(.medium))
                            .foregroundStyle(SmidviPalette.ink)
                            .lineLimit(1)
                        Text(SmidviFormat.bytes(file.size))
                            .font(.caption2)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                    Spacer()
                    Image(systemName: "arrow.up.left.and.arrow.down.right")
                        .font(.caption2)
                        .foregroundStyle(SmidviPalette.faint)
                }
                .padding(8)
                .background(SmidviPalette.surface2)
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
            .buttonStyle(.press)
        }
        .task {
            if file.isImage && imageData == nil {
                imageData = try? await store.downloadAttachment(file)
            }
        }
    }
}

private struct QuestionCard: View {
    @EnvironmentObject private var store: AppStore
    let question: Question
    @State private var sending: Bool = false
    @State private var showRaw: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        let who = store.agent(for: question.agent)?.name ?? "Agent"
        let parsed: (main: String, raw: String?) = (!question.detail.isEmpty && question.detail != question.title)
            ? SmidviHelpers.readablePermission(question.detail)
            : (main: "", raw: nil)
        let titleText = question.title == "Run this command with sudo?"
            ? l.t("Deze opdracht met sudo uitvoeren?", "Run this command with sudo?")
            : question.title

        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Image(systemName: question.kind == .confirm ? "shield.lefthalf.filled" : "questionmark.circle.fill")
                    .foregroundStyle(SmidviPalette.accent)
                Text("\(who) \(question.kind == .confirm ? l.t("vraagt toestemming:", "asks permission:") : l.t("vraagt:", "asks:")) \(titleText)")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(SmidviPalette.ink)
            }
            if !parsed.main.isEmpty {
                Text(parsed.main)
                    .font(.system(.caption, design: .monospaced))
                    .foregroundStyle(SmidviPalette.soft)
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(SmidviPalette.surface2)
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
            if let raw = parsed.raw {
                DisclosureGroup(isExpanded: $showRaw) {
                    Text(raw)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(SmidviPalette.faint)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.top, 4)
                } label: {
                    Text(l.t("Overige gegevens", "More details"))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                }
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(question.choices) { choice in
                        let label: String = {
                            switch choice.kind {
                            case "allow_once": return l.t("Toestaan", "Allow")
                            case "reject_once": return l.t("Weigeren", "Refuse")
                            default: return choice.name
                            }
                        }()
                        let isPrimary = choice.kind == "allow_once" || choice.kind == "allow" || choice.kind == "primary" || (question.kind == .choice && choice.kind.isEmpty)
                        Button {
                            sending = true
                            Task {
                                await store.decide(question: question, choiceId: choice.id)
                                sending = false
                            }
                        } label: {
                            Text(label)
                                .font(.footnote.weight(.semibold))
                                .padding(.horizontal, 18)
                                .frame(minHeight: 44)
                                .background(isPrimary ? SmidviPalette.main : SmidviPalette.surface2)
                                .foregroundStyle(isPrimary ? SmidviPalette.onMain : SmidviPalette.ink)
                                .clipShape(Capsule())
                                .overlay(Capsule().stroke(isPrimary ? .clear : SmidviPalette.edge, lineWidth: 1))
                        }
                        .disabled(sending)
                    }
                }
            }
        }
        .padding(16)
        .frame(maxWidth: 520, alignment: .leading)
        .background(SmidviPalette.bubble, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(question.kind == .confirm ? SmidviPalette.warn.opacity(0.55) : SmidviPalette.line, lineWidth: 1)
        )
    }
}

private func toolIcon(_ state: ToolState) -> String {
    switch state {
    case .pending: return "circle"
    case .working: return "arrow.trianglehead.2.clockwise"
    case .done: return "checkmark.circle.fill"
    case .failed: return "xmark.circle.fill"
    }
}

private func toolColor(_ state: ToolState) -> Color {
    switch state {
    case .pending: return SmidviPalette.faint
    case .working: return SmidviPalette.accent
    case .done: return SmidviPalette.ok
    case .failed: return SmidviPalette.bad
    }
}

// HTTP API and WebSocket transport for the Smidvi iPhone and iPad app.

import Foundation

enum SmidviError: LocalizedError {
    case invalidAddress
    case proxyAuthRequired(host: String)
    case unauthorized
    case rateLimited
    case serverFault(Fault)
    case httpStatus(Int, String)
    case disconnected
    case invalidResponse

    func localized(_ l: L10n) -> String {
        switch self {
        case .invalidAddress:
            return l.t("Vul een geldig serveradres in (bijvoorbeeld https://smidvi.example.com of http://192.168.1.20:8791).",
                       "Enter a valid server address (for example https://smidvi.example.com or http://192.168.1.20:8791).")
        case .proxyAuthRequired(let host):
            return l.t("Dit adres stuurt door naar een inlogpoort ({0}). Gebruik je lokale netwerkadres of open de API-routes buiten de proxy.", "This address redirects to a login gateway ({0}). Use your local network address or allow the API routes through your proxy.", "\(host)")
        case .unauthorized:
            return l.t("Niet ingelogd of sessie verlopen. Log opnieuw in.", "Not signed in or session expired. Sign in again.")
        case .rateLimited:
            return l.t("Te veel pogingen. Wacht een minuut en probeer opnieuw.", "Too many attempts. Wait a minute and try again.")
        case .serverFault(let fault):
            return fault.message(l)
        case .httpStatus(let code, let text):
            return text.isEmpty ? "HTTP \(code)" : "HTTP \(code): \(text)"
        case .disconnected:
            return l.t("Geen verbinding met de server.", "Not connected to the server.")
        case .invalidResponse:
            return l.t("Onverwacht antwoord van de server.", "Unexpected response from the server.")
        }
    }
}

final class NoRedirectDelegate: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

final class SmidviHTTPClient {
    private let noRedirectSession: URLSession

    init(config: URLSessionConfiguration = .ephemeral) {
        config.httpShouldSetCookies = false
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 120
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        noRedirectSession = URLSession(configuration: config, delegate: NoRedirectDelegate(), delegateQueue: nil)
    }

    func hello(baseURL: String) async throws -> HelloResponse {
        let url = try endpoint(baseURL, path: "/api/hello")
        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        let (data, response) = try await noRedirectSession.data(for: req)
        let http = try validateHTTP(response, data: data, baseURL: baseURL)
        guard (200..<300).contains(http.statusCode) else {
            throw decodeError(status: http.statusCode, data: data)
        }
        guard let decoded = try? JSONDecoder().decode(HelloResponse.self, from: data) else {
            throw SmidviError.invalidResponse
        }
        return decoded
    }

    func pair(baseURL: String, code: String, deviceName: String) async throws -> String {
        try await postAuth(baseURL: baseURL, path: "/api/pair", payload: SignInPayload(device: deviceName, code: code, key: true))
    }

    func login(baseURL: String, name: String, password: String, deviceName: String) async throws -> String {
        try await postAuth(baseURL: baseURL, path: "/api/login", payload: SignInPayload(name: name, password: password, device: deviceName, key: true))
    }

    func join(baseURL: String, name: String, password: String, code: String, deviceName: String) async throws -> String {
        try await postAuth(baseURL: baseURL, path: "/api/join", payload: SignInPayload(name: name, password: password, device: deviceName, code: code, key: true))
    }

    func setup(baseURL: String, name: String, password: String, code: String, mode: RightsMode, deviceName: String) async throws -> String {
        try await postAuth(baseURL: baseURL, path: "/api/setup", payload: SignInPayload(name: name, password: password, device: deviceName, code: code, mode: mode, key: true))
    }

    private func postAuth(baseURL: String, path: String, payload: SignInPayload) async throws -> String {
        let url = try endpoint(baseURL, path: path)
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONEncoder().encode(payload)
        let (data, response) = try await noRedirectSession.data(for: req)
        let http = try validateHTTP(response, data: data, baseURL: baseURL)
        guard (200..<300).contains(http.statusCode) else {
            throw decodeError(status: http.statusCode, data: data)
        }
        guard let decoded = try? JSONDecoder().decode(DeviceKeyResponse.self, from: data), !decoded.key.isEmpty else {
            throw SmidviError.invalidResponse
        }
        return decoded.key
    }

    func logout(baseURL: String, key: String) async {
        guard let url = try? endpoint(baseURL, path: "/api/logout") else { return }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        _ = try? await noRedirectSession.data(for: req)
    }

    func uploadURL(baseURL: String, fileName: String, chatId: String?) throws -> URL {
        var comps = URLComponents(string: PairingInput.normalizeAddress(baseURL))
        comps?.path = "/files"
        var items = [URLQueryItem(name: "name", value: fileName)]
        if let chatId, !chatId.isEmpty {
            items.append(URLQueryItem(name: "chat", value: chatId))
        }
        comps?.queryItems = items
        // Axum's Query decoder reads a bare plus as a space.
        let query = comps?.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B")
        comps?.percentEncodedQuery = query
        guard let url = comps?.url else { throw SmidviError.invalidAddress }
        return url
    }

    func uploadFile(baseURL: String, key: String, fileName: String, data: Data, chatId: String? = nil) async throws -> SmidviFile {
        let url = try uploadURL(baseURL: baseURL, fileName: fileName, chatId: chatId)
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        req.httpBody = data
        let (respData, response) = try await noRedirectSession.data(for: req)
        let http = try validateHTTP(response, data: respData, baseURL: baseURL)
        guard (200..<300).contains(http.statusCode) else {
            throw decodeError(status: http.statusCode, data: respData)
        }
        guard let file = try? JSONDecoder().decode(SmidviFile.self, from: respData) else {
            throw SmidviError.invalidResponse
        }
        return file
    }

    func fileRequest(baseURL: String, key: String, file: SmidviFile, maxBytes: Int? = nil) throws -> URLRequest {
        let name = FileExport.safeName(file.name)
        guard !file.id.isEmpty, !file.id.contains(where: { "/?#%".contains($0) }),
              ![".", ".."].contains(file.id),
              let encodedName = name.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) else {
            throw SmidviError.invalidAddress
        }
        let url = try endpoint(baseURL, path: "/files/\(file.id)/\(encodedName)")
        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        if let maxBytes, maxBytes > 0 {
            req.setValue("bytes=0-\(maxBytes - 1)", forHTTPHeaderField: "Range")
        }
        return req
    }

    func downloadFile(baseURL: String, key: String, file: SmidviFile, maxBytes: Int? = nil) async throws -> Data {
        let req = try fileRequest(baseURL: baseURL, key: key, file: file, maxBytes: maxBytes)
        let (data, response) = try await noRedirectSession.data(for: req)
        let http = try validateHTTP(response, data: data, baseURL: baseURL)
        guard http.statusCode == 200 || (maxBytes != nil && http.statusCode == 206) else {
            throw decodeError(status: http.statusCode, data: data)
        }
        return data
    }

    func exportFile(baseURL: String, key: String, file: SmidviFile, preview: Data?) async throws -> FileExport {
        if let preview, file.size > 0, UInt64(preview.count) == file.size {
            return try FileExport.stage(file: file) { try preview.write(to: $0, options: .atomic) }
        }
        // A ranged preview is never a substitute for the complete file. Stream to disk.
        let req = try fileRequest(baseURL: baseURL, key: key, file: file)
        let (source, response) = try await noRedirectSession.download(for: req)
        defer { try? FileManager.default.removeItem(at: source) }
        let http = try validateHTTP(response, data: Data(), baseURL: baseURL)
        guard http.statusCode == 200 else { throw SmidviError.invalidResponse }
        try Task.checkCancellation()
        return try FileExport.stage(file: file) { try FileManager.default.moveItem(at: source, to: $0) }
    }

    func downloadFileById(baseURL: String, key: String, fileId: String, name: String = "image.png") async throws -> Data {
        let file = SmidviFile(id: fileId, name: name, mime: "image/png", size: 0)
        return try await downloadFile(baseURL: baseURL, key: key, file: file)
    }

    func importSkill(baseURL: String, key: String, kind: String, data: Data) async throws -> SkillPreview {
        var comps = URLComponents(string: PairingInput.normalizeAddress(baseURL))
        comps?.path = "/skills/import"
        comps?.queryItems = [URLQueryItem(name: "kind", value: kind)]
        guard let url = comps?.url else { throw SmidviError.invalidAddress }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        req.httpBody = data
        let (respData, response) = try await noRedirectSession.data(for: req)
        let http = try validateHTTP(response, data: respData, baseURL: baseURL)
        guard (200..<300).contains(http.statusCode) else {
            throw decodeError(status: http.statusCode, data: respData)
        }
        guard let preview = try? JSONDecoder().decode(SkillPreview.self, from: respData) else {
            throw SmidviError.invalidResponse
        }
        return preview
    }

    private func endpoint(_ baseURL: String, path: String) throws -> URL {
        let clean = PairingInput.normalizeAddress(baseURL)
        guard let base = URL(string: clean),
              let scheme = base.scheme, (scheme == "http" || scheme == "https"),
              base.host != nil,
              let url = URL(string: clean + path) else {
            throw SmidviError.invalidAddress
        }
        return url
    }

    private func validateHTTP(_ response: URLResponse, data: Data, baseURL: String) throws -> HTTPURLResponse {
        guard let http = response as? HTTPURLResponse else {
            throw SmidviError.invalidResponse
        }
        if (300..<400).contains(http.statusCode) {
            let location = http.value(forHTTPHeaderField: "Location") ?? ""
            let targetHost = URL(string: location)?.host ?? location
            throw SmidviError.proxyAuthRequired(host: targetHost.isEmpty ? baseURL : targetHost)
        }
        if http.statusCode == 401 {
            if let fault = try? JSONDecoder().decode(Fault.self, from: data) {
                throw SmidviError.serverFault(fault)
            }
            throw SmidviError.unauthorized
        }
        if http.statusCode == 429 {
            throw SmidviError.rateLimited
        }
        return http
    }

    private func decodeError(status: Int, data: Data) -> SmidviError {
        if let fault = try? JSONDecoder().decode(Fault.self, from: data) {
            return .serverFault(fault)
        }
        let text = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return .httpStatus(status, String(text.prefix(160)))
    }
}

struct FileExport: Identifiable {
    let url: URL
    var id: URL { url }
    private init(url: URL) { self.url = url }

    static func safeName(_ name: String) -> String {
        let clean = name.components(separatedBy: CharacterSet(charactersIn: "/\\").union(.controlCharacters))
            .joined(separator: "_").trimmingCharacters(in: .whitespacesAndNewlines)
        return ["", ".", ".."].contains(clean) ? "file" : clean
    }

    static func stage(file: SmidviFile, write: (URL) throws -> Void) throws -> FileExport {
        let fm = FileManager.default
        let folder = fm.temporaryDirectory.appendingPathComponent("smidvi-share-" + UUID().uuidString, isDirectory: true)
        try fm.createDirectory(at: folder, withIntermediateDirectories: false)
        var name = safeName(file.name)
        if let ext = SmidviHelpers.preferredVideoExtension(file) {
            name += "." + ext
        }
        let target = folder.appendingPathComponent(name)
        do {
            try write(target)
            let size = try target.resourceValues(forKeys: [.fileSizeKey]).fileSize
            guard let size, file.size == 0 || UInt64(size) == file.size else { throw SmidviError.invalidResponse }
            return FileExport(url: target)
        } catch {
            try? fm.removeItem(at: folder)
            throw error
        }
    }

    func cleanup() { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
}

actor SmidviSocket {
    private var task: URLSessionWebSocketTask?
    private let session: URLSession
    private var nextId: UInt32 = 1
    private var pending: [UInt32: CheckedContinuation<AnswerPayload, Error>] = [:]
    private var onEvent: (@Sendable (ServerEvent) async -> Void)?
    private var onDisconnect: (@Sendable (Bool) async -> Void)?
    private var receiveTask: Task<Void, Never>?
    private var pingTask: Task<Void, Never>?

    init() {
        let config = URLSessionConfiguration.default
        config.waitsForConnectivity = true
        session = URLSession(configuration: config)
    }

    func connect(
        baseURL: String,
        key: String,
        onEvent: @escaping @Sendable (ServerEvent) async -> Void,
        onDisconnect: @escaping @Sendable (Bool) async -> Void
    ) throws {
        disconnect(notify: false)
        let clean = PairingInput.normalizeAddress(baseURL)
        guard var comps = URLComponents(string: clean) else {
            throw SmidviError.invalidAddress
        }
        comps.scheme = comps.scheme?.lowercased() == "https" ? "wss" : "ws"
        comps.path = "/ws"
        guard let wsURL = comps.url else {
            throw SmidviError.invalidAddress
        }
        var req = URLRequest(url: wsURL)
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")

        let wsTask = session.webSocketTask(with: req)
        wsTask.maximumMessageSize = 4 * 1024 * 1024
        self.task = wsTask
        self.onEvent = onEvent
        self.onDisconnect = onDisconnect
        wsTask.resume()

        receiveTask = Task { [weak self] in
            await self?.readLoop(wsTask)
        }
        pingTask = Task { [weak self] in
            await self?.pingLoop(wsTask)
        }
    }

    func disconnect(notify: Bool = false) {
        receiveTask?.cancel()
        pingTask?.cancel()
        receiveTask = nil
        pingTask = nil
        let current = task
        task = nil
        current?.cancel(with: .normalClosure, reason: nil)
        let stale = pending
        pending.removeAll()
        for (_, cont) in stale {
            cont.resume(throwing: SmidviError.disconnected)
        }
        if notify, let cb = onDisconnect {
            Task { await cb(false) }
        }
    }

    func ask(_ payload: AskPayload) async throws -> AnswerPayload {
        guard let wsTask = task else {
            throw SmidviError.disconnected
        }
        let id = nextId
        nextId &+= 1
        if nextId == 0 { nextId = 1 }
        let frame = CallFrame(id: id, ask: payload)
        let data = try JSONEncoder().encode(frame)
        guard let text = String(data: data, encoding: .utf8) else {
            throw SmidviError.invalidResponse
        }
        return try await withCheckedThrowingContinuation { cont in
            pending[id] = cont
            Task {
                do {
                    try await wsTask.send(.string(text))
                } catch {
                    self.failPending(id: id, error: error)
                }
            }
        }
    }

    private func failPending(id: UInt32, error: Error) {
        if let cont = pending.removeValue(forKey: id) {
            cont.resume(throwing: error)
        }
    }

    private func pingLoop(_ wsTask: URLSessionWebSocketTask) async {
        while !Task.isCancelled {
            try? await Task.sleep(nanoseconds: 20_000_000_000)
            guard !Task.isCancelled, task === wsTask else { return }
            wsTask.sendPing { _ in }
        }
    }

    private func readLoop(_ wsTask: URLSessionWebSocketTask) async {
        while !Task.isCancelled {
            do {
                let message = try await wsTask.receive()
                let raw: Data?
                switch message {
                case .string(let text): raw = text.data(using: .utf8)
                case .data(let data): raw = data
                @unknown default: raw = nil
                }
                guard task === wsTask, !Task.isCancelled else { return }
                guard let raw else { throw SmidviError.invalidResponse }
                try await handleSaid(JSONDecoder().decode(SaidFrame.self, from: raw))
            } catch {
                guard task === wsTask else { return }
                let revoked = wsTask.closeCode == .policyViolation
                pingTask?.cancel()
                wsTask.cancel(with: .goingAway, reason: nil)
                let stale = pending
                pending.removeAll()
                for (_, cont) in stale {
                    cont.resume(throwing: revoked ? SmidviError.unauthorized : SmidviError.disconnected)
                }
                task = nil
                if let cb = onDisconnect {
                    await cb(revoked)
                }
                return
            }
        }
    }

    private func handleSaid(_ said: SaidFrame) async {
        switch said {
        case .invalidReply(let id):
            failPending(id: id, error: SmidviError.invalidResponse)
        case .answer(let id, let answer):
            if let cont = pending.removeValue(forKey: id) {
                cont.resume(returning: answer)
            }
        case .refused(let id, let fault):
            if let cont = pending.removeValue(forKey: id) {
                cont.resume(throwing: SmidviError.serverFault(fault))
            }
        case .event(let event):
            if let cb = onEvent {
                await cb(event)
            }
        }
    }
}

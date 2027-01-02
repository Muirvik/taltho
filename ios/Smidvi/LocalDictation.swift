import Foundation
import WebKit

// The web view never navigates. Its private scheme serves only bundled model files.
// No server connection, microphone access from JavaScript or persistent web storage.
private final class SpeechAssets: NSObject, WKURLSchemeHandler {
    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        guard let url = task.request.url, url.host == "model",
              ["pack", "wasm"].contains(url.pathExtension),
              let asset = Bundle.main.url(forResource: url.lastPathComponent, withExtension: nil, subdirectory: "TinyASR"),
              let data = try? Data(contentsOf: asset, options: .mappedIfSafe),
              let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil,
                headerFields: ["Content-Type": "application/octet-stream", "Access-Control-Allow-Origin": "*"]) else {
            task.didFailWithError(URLError(.fileDoesNotExist))
            return
        }
        task.didReceive(response)
        task.didReceive(data)
        task.didFinish()
    }
    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

@MainActor
enum LocalDictation {
    static func recognize(_ pcm: [Float], language: AppLanguage) async throws -> String {
        guard let source = Bundle.main.url(forResource: "recognizer", withExtension: "js", subdirectory: "TinyASR"),
              pcm.count <= 960000 else { throw URLError(.cannotDecodeContentData) }
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.setURLSchemeHandler(SpeechAssets(), forURLScheme: "tinyasr")
        let view = WKWebView(frame: .zero, configuration: config)
        let script = try String(contentsOf: source, encoding: .utf8) + """
        const recognize = await openTinyASR(lang, async name => {
          const res = await fetch('tinyasr://model/' + name);
          if (!res.ok) throw Error('asset');
          return res.arrayBuffer();
        });
        const bytes = Uint8Array.from(atob(audio), c => c.charCodeAt(0));
        return recognize(new Float32Array(bytes.buffer));
        """
        let data = pcm.withUnsafeBytes { Data($0).base64EncodedString() }
        let result = try await view.callAsyncJavaScript(script, arguments: ["lang": language.rawValue, "audio": data], in: nil, contentWorld: .page)
        guard let text = result as? String else { throw URLError(.cannotDecodeContentData) }
        return text
    }
}

// The audio tap runs off the main thread. Retain at most one minute, in memory.
final class MicrophoneBuffer: @unchecked Sendable {
    private let lock = NSLock()
    private var samples = [Float]()
    private let rate: Double

    init(rate: Double) { self.rate = rate }

    func append(_ channel: UnsafePointer<Float>, count: Int) {
        lock.lock()
        defer { lock.unlock() }
        let n = min(count, Int(rate * 60) - samples.count)
        if n > 0 { samples.append(contentsOf: UnsafeBufferPointer(start: channel, count: n)) }
    }

    func mono16k() -> [Float] {
        lock.lock()
        let input = samples
        lock.unlock()
        guard !input.isEmpty, rate > 0 else { return [] }
        let scale = rate / 16000
        return (0..<min(960000, Int(Double(input.count) / scale))).map { i in
            let a = min(input.count - 1, Int(Double(i) * scale))
            let b = min(input.count, max(a + 1, Int(Double(i + 1) * scale)))
            return input[a..<b].reduce(0, +) / Float(b - a)
        }
    }
}

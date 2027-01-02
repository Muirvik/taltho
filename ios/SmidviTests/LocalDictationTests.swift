import XCTest
@testable import Smidvi

final class LocalDictationTests: XCTestCase {
    @MainActor
    func testBundledSpeechModels() async throws {
        for language in AppLanguage.allCases {
            let silent = try await LocalDictation.recognize([Float](repeating: 0, count: 16000), language: language)
            XCTAssertEqual(silent, "", language.rawValue)
        }
    }

    func testResample() {
        let buffer = MicrophoneBuffer(rate: 48000)
        let values = [Float](repeating: 0.25, count: 48000)
        values.withUnsafeBufferPointer { buffer.append($0.baseAddress!, count: $0.count) }
        XCTAssertEqual(buffer.mono16k(), [Float](repeating: 0.25, count: 16000))
    }
}

// Local TinyASR (dictation) and AVSpeechSynthesizer (read aloud & local voice previews).

import AVFoundation
import Foundation

@MainActor
final class VoiceController: NSObject, ObservableObject, AVSpeechSynthesizerDelegate {
    @Published var isRecording: Bool = false
    @Published var isSpeaking: Bool = false
    @Published var transcript: String = ""
    @Published var statusMessage: String = ""

    private let synthesizer = AVSpeechSynthesizer()
    private var audioEngine: AVAudioEngine?
    @Published private(set) var processing = false
    private var capture: MicrophoneBuffer?
    private var limit: Task<Void, Never>?
    private var generation = 0

    override init() {
        super.init()
        synthesizer.delegate = self
    }

    static func localVoices() -> [AVSpeechSynthesisVoice] {
        AVSpeechSynthesisVoice.speechVoices()
            .sorted { ($0.language, $0.name) < ($1.language, $1.name) }
    }

    func speak(_ text: String, voiceName: String? = nil, language: AppLanguage) {
        stopSpeaking()
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }

        guard !isRecording, !processing else { return }
        // Dictation changes the shared audio session to record-only.
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .spokenAudio)
        try? session.setActive(true)
        let utterance = AVSpeechUtterance(string: trimmed)
        let voices = Self.localVoices()
        if let voiceName, !voiceName.isEmpty,
           let matched = voices.first(where: { $0.name == voiceName || $0.identifier == voiceName }) {
            utterance.voice = matched
        } else {
            let preferredPrefix = language.rawValue
            utterance.voice = voices.first { $0.language.lowercased().hasPrefix(preferredPrefix) }
                ?? AVSpeechSynthesisVoice(language: language.localeID)
        }
        isSpeaking = true
        synthesizer.speak(utterance)
    }

    func stopSpeaking() {
        if synthesizer.isSpeaking {
            synthesizer.stopSpeaking(at: .immediate)
        }
        isSpeaking = false
        spoken()
    }

    /// The end of a text can be reported after the next one or a recording began,
    /// and those need the audio session.
    private func spoken() {
        guard !synthesizer.isSpeaking else { return }
        isSpeaking = false
        guard !isRecording, !processing else { return }
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        Task { @MainActor in self.spoken() }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        Task { @MainActor in self.spoken() }
    }

    func startDictation(language: AppLanguage, l: L10n) async {
        guard !isRecording, !processing else { return }
        stopSpeaking()
        processing = true
        statusMessage = ""
        let ticket = generation
        let allowed = await AVAudioApplication.requestRecordPermission()
        guard ticket == generation else { return }
        processing = false
        guard allowed else {
            statusMessage = l.t("Microfoon heeft toestemming nodig in iOS-instellingen.", "Microphone needs permission in iOS Settings.")
            return
        }
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.record, mode: .measurement)
            try session.setActive(true)
            let engine = AVAudioEngine()
            let input = engine.inputNode
            let format = input.outputFormat(forBus: 0)
            guard format.sampleRate > 0, format.channelCount > 0 else { throw URLError(.notConnectedToInternet) }
            let buffer = MicrophoneBuffer(rate: format.sampleRate)
            input.installTap(onBus: 0, bufferSize: 2048, format: format) { frames, _ in
                if let channel = frames.floatChannelData?[0] { buffer.append(channel, count: Int(frames.frameLength)) }
            }
            audioEngine = engine
            capture = buffer
            try engine.start()
            isRecording = true
            statusMessage = l.t("Ik luister.", "Listening.")
            limit = Task { [weak self] in
                try? await Task.sleep(for: .seconds(60))
                if !Task.isCancelled { self?.finishDictation(language: language, l: l) }
            }
        } catch {
            stopDictation()
            statusMessage = l.t("Opnemen mislukt.", "Recording failed.")
        }
    }

    private var recognizeTask: Task<Void, Never>?

    func finishDictation(language: AppLanguage, l: L10n) {
        guard let buffer = capture, isRecording else { return }
        stopDictation()
        let ticket = generation
        processing = true
        statusMessage = l.t("Verwerken", "Processing")
        recognizeTask = Task {
            defer {
                if ticket == generation {
                    processing = false
                    recognizeTask = nil
                }
            }
            do {
                let samples = await Task.detached { buffer.mono16k() }.value
                guard !Task.isCancelled, ticket == generation else { return }
                let text = try await LocalDictation.recognize(samples, language: language)
                guard !Task.isCancelled, ticket == generation else { return }
                if text.isEmpty { statusMessage = l.t("Geen tekst herkend.", "No speech detected.") }
                else {
                    transcript += (transcript.isEmpty ? "" : " ") + text
                    statusMessage = l.t("Controleer de tekst.", "Check the transcript.")
                }
            } catch {
                if !Task.isCancelled, ticket == generation { statusMessage = l.t("TinyASR kon de opname niet verwerken.", "TinyASR could not process the recording.") }
            }
        }
    }

    func stopDictation() {
        generation += 1
        limit?.cancel()
        limit = nil
        recognizeTask?.cancel()
        recognizeTask = nil
        capture = nil
        processing = false
        statusMessage = ""
        audioEngine?.stop()
        audioEngine?.inputNode.removeTap(onBus: 0)
        audioEngine = nil
        isRecording = false
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}

// Native preview sheet for images (including animated GIFs), videos (AVPlayer), PDFs (PDFKit),
// text files (first 64 KB) and share/save to iOS Files.

import AVFoundation
import AVKit
import ImageIO
import PDFKit
import SwiftUI
import UIKit

// MARK: - Animated GIF Decoding & Playback

struct AnimatedImageResult {
    let frames: [UIImage]
    let firstFrame: UIImage
    let duration: TimeInterval
    var isAnimated: Bool { frames.count > 1 }
}

enum AnimatedImageDecoder {
    /// The size in pixels, without decoding a frame.
    static func pixelSize(of data: Data) -> CGSize? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? Double,
              let height = properties[kCGImagePropertyPixelHeight] as? Double,
              width > 0, height > 0 else { return nil }
        return CGSize(width: width, height: height)
    }

    /// The longest side and frame count that stay within `maxBytes` once decoded (4 bytes a pixel).
    /// Frames become smaller first, down to 320 pixels; after that frames are skipped.
    static func budget(size: CGSize, count: Int, maxFrames: Int, maxPixelSize: Int, maxBytes: Int) -> (side: Int, frames: Int) {
        let longest = max(size.width, size.height, 1)
        let area = { (side: Double) in
            max(1, (size.width * side / longest).rounded(.up) * (size.height * side / longest).rounded(.up)) * 4
        }
        let frames = max(1, min(count, max(1, maxFrames)))
        var side = min(Double(max(1, maxPixelSize)), longest)
        let needed = area(side) * Double(frames)
        if needed > Double(maxBytes) {
            side = max(min(side, 320), (side * (Double(maxBytes) / needed).squareRoot()).rounded(.down))
        }
        return (Int(side), max(1, min(frames, Int(Double(maxBytes) / area(side)))))
    }

    /// Decodes a single-frame or animated image (such as a GIF) with bounded memory and frame count.
    static func decode(data: Data, maxFrames: Int = 240, maxPixelSize: Int = 1200, maxBytes: Int = 64 << 20) -> AnimatedImageResult? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else {
            guard let img = UIImage(data: data) else { return nil }
            return AnimatedImageResult(frames: [img], firstFrame: img, duration: 0)
        }
        let count = CGImageSourceGetCount(source)
        guard count > 0 else { return nil }
        let size = pixelSize(of: data) ?? CGSize(width: maxPixelSize, height: maxPixelSize)
        if count == 1 {
            // Even a single-frame GIF can be enormous. Do not let UIImage decode the
            // original at full size and bypass the same memory budget as animations.
            let limit = budget(size: size, count: 1, maxFrames: 1, maxPixelSize: maxPixelSize, maxBytes: maxBytes)
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: limit.side,
                kCGImageSourceShouldCacheImmediately: true
            ]
            guard let cg = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
            let img = UIImage(cgImage: cg)
            return AnimatedImageResult(frames: [img], firstFrame: img, duration: 0)
        }

        let limit = budget(size: size,
                           count: count, maxFrames: maxFrames, maxPixelSize: maxPixelSize, maxBytes: maxBytes)
        let boundedMax = limit.frames
        let step = max(1, (count + boundedMax - 1) / boundedMax)
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: limit.side,
            kCGImageSourceShouldCacheImmediately: true
        ]

        var frames: [UIImage] = []
        frames.reserveCapacity(min(count, boundedMax))
        var totalDuration: TimeInterval = 0

        for index in stride(from: 0, to: count, by: step) {
            if Task.isCancelled { return nil }
            // No fallback to the full frame: that could go over the memory limit.
            guard let cg = CGImageSourceCreateThumbnailAtIndex(source, index, options as CFDictionary) else { continue }
            frames.append(UIImage(cgImage: cg))
            totalDuration += frameDelay(source: source, index: index) * Double(step)
        }

        guard let first = frames.first else {
            guard let img = UIImage(data: data) else { return nil }
            return AnimatedImageResult(frames: [img], firstFrame: img, duration: 0)
        }
        return AnimatedImageResult(frames: frames, firstFrame: first, duration: max(totalDuration, 0.1))
    }

    private static func frameDelay(source: CGImageSource, index: Int) -> TimeInterval {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any],
              let gif = properties[kCGImagePropertyGIFDictionary] as? [CFString: Any] else {
            return 0.1
        }
        let raw = (gif[kCGImagePropertyGIFUnclampedDelayTime] as? Double)
            ?? (gif[kCGImagePropertyGIFDelayTime] as? Double)
            ?? 0.1
        return raw < 0.02 ? 0.1 : raw
    }
}

struct AnimatedImageView: UIViewRepresentable {
    let data: Data
    var maxPixelSize: Int = 1200
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> UIImageView {
        let view = UIImageView()
        view.contentMode = .scaleAspectFit
        view.clipsToBounds = true
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        view.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        view.setContentHuggingPriority(.defaultLow, for: .vertical)
        apply(to: view, coordinator: context.coordinator)
        return view
    }

    func updateUIView(_ uiView: UIImageView, context: Context) {
        apply(to: uiView, coordinator: context.coordinator)
    }

    static func dismantleUIView(_ uiView: UIImageView, coordinator: Coordinator) {
        uiView.stopAnimating()
        uiView.animationImages = nil
        uiView.image = nil
        coordinator.work?.cancel()
        coordinator.work = nil
        coordinator.result = nil
    }

    private func apply(to view: UIImageView, coordinator: Coordinator) {
        let sig = Coordinator.signature(for: data)
        if coordinator.lastSignature != sig {
            coordinator.lastSignature = sig
            coordinator.result = nil
            coordinator.pixelSize = AnimatedImageDecoder.pixelSize(of: data)
            coordinator.work?.cancel()
            // A long GIF takes a moment to decode, so never on the main thread.
            let (data, maxPixelSize) = (data, maxPixelSize)
            let decoding = Task.detached(priority: .userInitiated) {
                AnimatedImageDecoder.decode(data: data, maxPixelSize: maxPixelSize)
            }
            coordinator.work = Task { @MainActor [weak view, weak coordinator] in
                let result = await withTaskCancellationHandler { await decoding.value } onCancel: { decoding.cancel() }
                guard !Task.isCancelled, let view, let coordinator else { return }
                coordinator.result = result
                show(in: view, coordinator: coordinator)
            }
        }
        show(in: view, coordinator: coordinator)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIImageView, context: Context) -> CGSize? {
        guard let size = context.coordinator.pixelSize else { return nil }
        let scale = min((proposal.width ?? .infinity) / size.width, (proposal.height ?? .infinity) / size.height)
        guard scale.isFinite, scale > 0 else { return size }
        return CGSize(width: size.width * scale, height: size.height * scale)
    }

    private func show(in view: UIImageView, coordinator: Coordinator) {
        guard let result = coordinator.result else {
            view.stopAnimating()
            view.animationImages = nil
            view.image = nil
            return
        }
        view.image = result.firstFrame
        if !reduceMotion && result.isAnimated {
            if view.animationImages?.count != result.frames.count {
                view.animationImages = result.frames
                view.animationDuration = result.duration
                view.animationRepeatCount = 0
            }
            if !view.isAnimating {
                view.startAnimating()
            }
        } else {
            if view.isAnimating { view.stopAnimating() }
            view.animationImages = nil
        }
    }

    final class Coordinator {
        var lastSignature: [Int]?
        var pixelSize: CGSize?
        var work: Task<Void, Never>?
        var result: AnimatedImageResult?

        static func signature(for data: Data) -> [Int] {
            let head = data.prefix(32).hashValue
            let tail = data.suffix(32).hashValue
            return [data.count, head, tail]
        }
    }
}

// MARK: - Native Video Player (AVPlayer with Managed Temp-File Cleanup)

struct SmidviVideoPlayerView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    let file: SmidviFile
    var compact: Bool = false
    var onCloseCompact: (() -> Void)? = nil

    @State private var player: AVPlayer?
    @State private var stagedExport: FileExport?
    @State private var loading: Bool = true
    @State private var errorMessage: String?
    @State private var notPlayable: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        ZStack {
            if loading {
                VStack(spacing: 10) {
                    ProgressView()
                    Text(l.t("Laden...", "Loading..."))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.soft)
                }
                .frame(maxWidth: .infinity, minHeight: compact ? 180 : 260)
                .background(compact ? SmidviPalette.surface2 : Color.clear)
            } else if notPlayable {
                VStack(spacing: 10) {
                    Image(systemName: "film")
                        .font(.system(size: compact ? 28 : 40))
                        .foregroundStyle(SmidviPalette.accent)
                    Text(l.t("Dit videoformaat kan iOS niet direct afspelen. Gebruik Deel / Bewaar om het te openen.",
                             "iOS cannot play this video format directly. Use Share / Save to open it."))
                        .font(.footnote)
                        .foregroundStyle(SmidviPalette.soft)
                        .multilineTextAlignment(.center)
                }
                .padding(16)
                .frame(maxWidth: .infinity, minHeight: compact ? 140 : 240)
                .background(compact ? SmidviPalette.surface2 : Color.clear)
            } else if let errorMessage {
                VStack(spacing: 10) {
                    Image(systemName: "exclamationmark.triangle")
                        .font(.title2)
                        .foregroundStyle(SmidviPalette.warn)
                    Text(errorMessage)
                        .font(.footnote)
                        .foregroundStyle(SmidviPalette.soft)
                        .multilineTextAlignment(.center)
                }
                .padding(16)
                .frame(maxWidth: .infinity, minHeight: compact ? 140 : 240)
                .background(compact ? SmidviPalette.surface2 : Color.clear)
            } else if let player {
                VideoPlayer(player: player)
                    .frame(maxWidth: .infinity)
                    .frame(height: compact ? 220 : nil)
                    .frame(minHeight: compact ? 220 : 280)
                    .overlay(alignment: .topTrailing) {
                        if compact, let onCloseCompact {
                            Button {
                                cleanup()
                                onCloseCompact()
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .font(.title3)
                                    .foregroundStyle(.white.opacity(0.9))
                                    .padding(10)
                            }
                            .accessibilityLabel(l.t("Video sluiten", "Close video"))
                        }
                    }
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: compact ? 16 : 0, style: .continuous))
        .task(id: file.id) {
            await prepareVideo()
        }
        .onDisappear {
            cleanup()
        }
    }

    private func prepareVideo() async {
        cleanup()
        loading = true
        errorMessage = nil
        notPlayable = false

        guard file.isNativeVideo else {
            notPlayable = true
            loading = false
            return
        }

        do {
            let exported = try await store.exportAttachment(file, preview: nil)
            if Task.isCancelled {
                exported.cleanup()
                return
            }
            let asset = AVURLAsset(url: exported.url)
            let playable = (try? await asset.load(.isPlayable)) ?? false
            if Task.isCancelled {
                exported.cleanup()
                return
            }
            guard playable else {
                exported.cleanup()
                notPlayable = true
                loading = false
                return
            }
            stagedExport = exported
            // Dictation leaves the audio session record-only, which would make the video silent.
            let session = AVAudioSession.sharedInstance()
            if session.category == .record {
                try? session.setCategory(.playback, mode: .moviePlayback)
            }
            let avPlayer = AVPlayer(playerItem: AVPlayerItem(asset: asset))
            player = avPlayer
            loading = false
            if !reduceMotion {
                avPlayer.play()
            }
        } catch is CancellationError {
            return
        } catch let err as SmidviError {
            errorMessage = err.localized(l)
            loading = false
        } catch {
            errorMessage = l.t("Deze video kon niet worden afgespeeld.", "Could not play this video.")
            loading = false
        }
    }

    private func cleanup() {
        player?.pause()
        player = nil
        stagedExport?.cleanup()
        stagedExport = nil
    }
}

// MARK: - File Preview Sheet

struct FilePreviewSheet: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss

    let file: SmidviFile
    var metaLine: String = ""
    var chatId: String? = nil
    var onOpenChat: ((String) -> Void)? = nil
    var onDelete: (() -> Void)? = nil

    @State private var loadedData: Data?
    @State private var loading: Bool = true
    @State private var loadError: String?
    @State private var export: FileExport?
    @State private var sharing = false
    @State private var shareError: String?
    @State private var confirmDelete: Bool = false

    private var l: L10n { store.l10n }
    private var kind: FileKind { SmidviHelpers.fileKind(of: file) }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if !metaLine.isEmpty {
                    Text(metaLine)
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 8)
                        .background(SmidviPalette.side)
                }

                ZStack {
                    SmidviPalette.bg.ignoresSafeArea()
                    if kind == .video {
                        SmidviVideoPlayerView(file: file, compact: false)
                    } else if loading {
                        ProgressView(l.t("Laden...", "Loading..."))
                    } else if let loadError {
                        VStack(spacing: 12) {
                            Image(systemName: "exclamationmark.triangle")
                                .font(.largeTitle)
                                .foregroundStyle(SmidviPalette.warn)
                            Text(loadError)
                                .font(.subheadline)
                                .foregroundStyle(SmidviPalette.soft)
                                .multilineTextAlignment(.center)
                        }
                        .padding(24)
                    } else if kind == .other {
                        unsupportedView
                    } else if let data = loadedData {
                        previewContent(data: data)
                    }
                }

                Divider().overlay(SmidviPalette.line)
                HStack(spacing: 12) {
                    if sharing {
                        ProgressView()
                    } else if kind == .video || (!loading && loadError == nil) {
                        Button { sharing = true } label: {
                            Label(l.t("Deel / Bewaar", "Share / Save"), systemImage: "square.and.arrow.up")
                                .font(.subheadline.weight(.medium))
                        }
                        .foregroundStyle(SmidviPalette.accent)
                    }
                    if let chatId, let onOpenChat {
                        Button {
                            dismiss()
                            onOpenChat(chatId)
                        } label: {
                            Label(l.t("Naar gesprek", "Go to chat"), systemImage: "bubble.left")
                                .font(.subheadline.weight(.medium))
                        }
                        .foregroundStyle(SmidviPalette.ink)
                    }
                    Spacer()
                    if onDelete != nil && !store.isMember {
                        Button(role: .destructive) {
                            confirmDelete = true
                        } label: {
                            Label(l.t("Verwijder", "Delete"), systemImage: "trash")
                                .font(.subheadline.weight(.medium))
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .background(SmidviPalette.side)
            }
            .navigationTitle(file.name.isEmpty ? l.t("Bestand zonder naam", "Unnamed file") : file.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
            }
            .task {
                await loadFile()
            }
            .task(id: sharing) {
                guard sharing else { return }
                defer { sharing = false }
                do {
                    export = try await store.exportAttachment(file, preview: loadedData)
                } catch is CancellationError {
                    return
                } catch {
                    shareError = (error as? SmidviError)?.localized(l) ?? error.localizedDescription
                }
            }
            .sheet(item: $export) { item in
                ShareFileView(url: item.url)
                    .onDisappear { item.cleanup() }
            }
            .alert(l.t("Delen mislukt", "Could not share"), isPresented: Binding(
                get: { shareError != nil }, set: { if !$0 { shareError = nil } }
            )) {
                Button("OK") { shareError = nil }
            } message: { Text(shareError ?? "") }
            .confirmationDialog(
                l.t("Bestand definitief verwijderen?", "Delete this file permanently?"),
                isPresented: $confirmDelete,
                titleVisibility: .visible
            ) {
                Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                    Task {
                        if await store.runAction(.deleteFile(id: file.id), successToast: l.t("Bestand verwijderd", "File deleted")) != nil {
                            onDelete?()
                            dismiss()
                        }
                    }
                }
                Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
            }
        }
    }

    @ViewBuilder
    private func previewContent(data: Data) -> some View {
        switch kind {
        case .image:
            if file.isGif {
                AnimatedImageView(data: data, maxPixelSize: 1600)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .padding(12)
            } else if let uiImage = UIImage(data: data) {
                ScrollView([.horizontal, .vertical]) {
                    Image(uiImage: uiImage)
                        .resizable()
                        .scaledToFit()
                        .padding(12)
                }
            } else {
                unsupportedView
            }
        case .pdf:
            PDFKitView(data: data)
        case .text:
            let text = String(decoding: data, as: UTF8.self)
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    if text.isEmpty {
                        Text(l.t("Dit bestand is leeg.", "This file is empty."))
                            .foregroundStyle(SmidviPalette.faint)
                    } else {
                        Text(text)
                            .font(.system(.footnote, design: .monospaced))
                            .foregroundStyle(SmidviPalette.ink)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    if file.size > 65536 {
                        Text(l.t("Alleen het begin van dit grote bestand is getoond.", "Only the beginning of this large file is shown."))
                            .font(.caption)
                            .foregroundStyle(SmidviPalette.faint)
                    }
                }
                .padding(16)
            }
        default:
            unsupportedView
        }
    }

    private var unsupportedView: some View {
        VStack(spacing: 12) {
            Image(systemName: "doc.fill")
                .font(.system(size: 40))
                .foregroundStyle(SmidviPalette.accent)
            Text(file.name)
                .font(.headline)
                .foregroundStyle(SmidviPalette.ink)
            Text(SmidviFormat.bytes(file.size))
                .font(.subheadline)
                .foregroundStyle(SmidviPalette.soft)
            Text(l.t("Voor dit soort bestand is geen voorbeeld. Gebruik Deel / Bewaar om het te openen.",
                     "There is no preview for this kind of file. Use Share / Save to open it."))
                .font(.footnote)
                .foregroundStyle(SmidviPalette.faint)
                .multilineTextAlignment(.center)
        }
        .padding(24)
    }

    private func loadFile() async {
        if kind == .video {
            loading = false
            return
        }
        loading = true
        loadError = nil
        do {
            let maxBytes: Int? = (kind == .text && file.size > 65536) ? 65536 : nil
            if kind != .other {
                loadedData = try await store.downloadAttachment(file, maxBytes: maxBytes)
            }
        } catch let err as SmidviError {
            loadError = err.localized(l)
        } catch {
            loadError = error.localizedDescription
        }
        loading = false
    }
}

private struct ShareFileView: UIViewControllerRepresentable {
    let url: URL

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [url], applicationActivities: nil)
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

private struct PDFKitView: UIViewRepresentable {
    let data: Data

    func makeUIView(context: Context) -> PDFView {
        let pdf = PDFView()
        pdf.autoScales = true
        pdf.document = PDFDocument(data: data)
        return pdf
    }

    func updateUIView(_ uiView: PDFView, context: Context) {
        if uiView.document == nil {
            uiView.document = PDFDocument(data: data)
        }
    }
}

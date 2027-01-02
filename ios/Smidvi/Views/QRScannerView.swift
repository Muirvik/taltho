// Camera QR scanner for pairing links plus native CoreImage QR code generator for pairing other devices.

import AVFoundation
import CoreImage.CIFilterBuiltins
import SwiftUI
import UIKit

struct QRCodeImageView: View {
    let text: String
    var size: CGFloat = 210

    private let context = CIContext()
    private let filter = CIFilter.qrCodeGenerator()

    var body: some View {
        if let image = generateQR(from: text) {
            Image(uiImage: image)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .frame(width: size, height: size)
                .padding(16)
                .background(Color.white)
                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
    }

    private func generateQR(from string: String) -> UIImage? {
        filter.message = Data(string.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let scaled = output.transformed(by: CGAffineTransform(scaleX: 10, y: 10))
        guard let cgImage = context.createCGImage(scaled, from: scaled.extent) else { return nil }
        return UIImage(cgImage: cgImage)
    }
}

struct QRScannerSheet: View {
    let language: AppLanguage
    let onScan: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var cameraUnavailable: Bool = false

    private var l: L10n { L10n(lang: language) }

    var body: some View {
        NavigationStack {
            ZStack {
                SmidviPalette.bg.ignoresSafeArea()
                if cameraUnavailable {
                    VStack(spacing: 16) {
                        Image(systemName: "camera.fill")
                            .font(.largeTitle)
                            .foregroundStyle(SmidviPalette.faint)
                        Text(l.t("Camera niet beschikbaar", "Camera unavailable"))
                            .font(.headline)
                            .foregroundStyle(SmidviPalette.ink)
                        Text(l.t("Typ het serveradres en de koppelcode handmatig in.",
                                 "Enter the server address and pairing code manually."))
                            .font(.subheadline)
                            .foregroundStyle(SmidviPalette.soft)
                            .multilineTextAlignment(.center)
                    }
                    .padding(24)
                } else {
                    QRScannerRepresentable(
                        onCode: { value in onScan(value) },
                        onUnavailable: { cameraUnavailable = true }
                    )
                    .ignoresSafeArea()

                    VStack {
                        Spacer()
                        Text(l.t("Richt op de QR-code in Smidvi > Instellingen > Apparaat koppelen",
                                 "Point at the QR code in Smidvi > Settings > Pair device"))
                            .font(.footnote.weight(.medium))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 16)
                            .padding(.vertical, 8)
                            .background(.black.opacity(0.65))
                            .clipShape(Capsule())
                            .padding(.bottom, 32)
                    }
                }
            }
            .navigationTitle(l.t("QR-code scannen", "Scan QR code"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l.t("Sluiten", "Close")) { dismiss() }
                }
            }
        }
    }
}

private struct QRScannerRepresentable: UIViewControllerRepresentable {
    let onCode: (String) -> Void
    let onUnavailable: () -> Void

    func makeUIViewController(context: Context) -> QRScannerController {
        let ctrl = QRScannerController()
        ctrl.onCode = onCode
        ctrl.onUnavailable = onUnavailable
        return ctrl
    }

    func updateUIViewController(_ uiViewController: QRScannerController, context: Context) {}
}

private final class QRScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    var onCode: ((String) -> Void)?
    var onUnavailable: (() -> Void)?

    private var session: AVCaptureSession?
    private var previewLayer: AVCaptureVideoPreviewLayer?
    private var handled = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black

        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            configureSession()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { [weak self] granted in
                DispatchQueue.main.async {
                    guard let self else { return }
                    if granted { self.configureSession() }
                    else { self.onUnavailable?() }
                }
            }
        default:
            DispatchQueue.main.async { [weak self] in self?.onUnavailable?() }
        }
    }

    private func configureSession() {
        guard session == nil else { return }
        let captureSession = AVCaptureSession()
        guard let device = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: device),
              captureSession.canAddInput(input) else {
            DispatchQueue.main.async { self.onUnavailable?() }
            return
        }
        captureSession.addInput(input)

        let output = AVCaptureMetadataOutput()
        guard captureSession.canAddOutput(output) else {
            DispatchQueue.main.async { self.onUnavailable?() }
            return
        }
        captureSession.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]

        let preview = AVCaptureVideoPreviewLayer(session: captureSession)
        preview.frame = view.layer.bounds
        preview.videoGravity = .resizeAspectFill
        view.layer.addSublayer(preview)

        self.session = captureSession
        self.previewLayer = preview

        DispatchQueue.global(qos: .userInitiated).async {
            captureSession.startRunning()
        }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        previewLayer?.frame = view.bounds
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        let runningSession = session
        DispatchQueue.global(qos: .userInitiated).async {
            runningSession?.stopRunning()
        }
    }

    func metadataOutput(
        _ output: AVCaptureMetadataOutput,
        didOutput metadataObjects: [AVMetadataObject],
        from connection: AVCaptureConnection
    ) {
        guard !handled,
              let readable = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
              let value = readable.stringValue,
              !value.isEmpty else { return }
        handled = true
        session?.stopRunning()
        onCode?(value)
    }
}

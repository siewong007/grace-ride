import AVFoundation
import CoreImage
import CoreImage.CIFilterBuiltins
import GraceRideKit
import SwiftUI
import UIKit
#if canImport(VisionKit) && os(iOS)
import VisionKit
#endif

private final class QrImageCacheBox: @unchecked Sendable {
    private let lock = NSLock()
    private let cache: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 32
        return c
    }()

    func get(_ key: NSString) -> UIImage? {
        lock.withLock { cache.object(forKey: key) }
    }

    func set(_ image: UIImage, forKey key: NSString) {
        lock.withLock { cache.setObject(image, forKey: key) }
    }
}

public enum QrGenerator {
    private static let context = CIContext()
    private static let imageCache = QrImageCacheBox()

    public static func makeUIImage(from string: String, size: CGFloat = 280) -> UIImage? {
        let key = "\(Int(size.rounded()))|\(string)" as NSString
        if let hit = imageCache.get(key) {
            return hit
        }

        let data = Data(string.utf8)
        let filter = CIFilter.qrCodeGenerator()
        filter.message = data
        filter.correctionLevel = "M"

        guard let outputImage = filter.outputImage else { return nil }
        let extent = outputImage.extent.integral
        guard extent.width > 0, extent.height > 0 else { return nil }
        let scale = max(1, floor(size / extent.width))
        let transformed = outputImage.transformed(by: CGAffineTransform(scaleX: scale, y: scale))
        guard let cgImage = context.createCGImage(transformed, from: transformed.extent) else { return nil }
        let image = UIImage(cgImage: cgImage)

        imageCache.set(image, forKey: key)
        return image
    }

    public static func generate(from string: String, size: CGFloat = 280) async -> UIImage? {
        await Task.detached(priority: .userInitiated) {
            makeUIImage(from: string, size: size)
        }.value
    }
}

public struct QrCodeView: View {
    public let payload: String
    public let size: CGFloat
    public let boostBrightness: Bool

    @Environment(\.scenePhase) private var scenePhase
    @State private var qrImage: UIImage?
    @State private var previousBrightness: CGFloat?

    public init(payload: String, size: CGFloat = 220, boostBrightness: Bool = false) {
        self.payload = payload
        self.size = size
        self.boostBrightness = boostBrightness
    }

    public var body: some View {
        Group {
            if let img = qrImage {
                Image(uiImage: img)
                    .interpolation(.none)
                    .resizable()
                    .scaledToFit()
                    .frame(width: size, height: size)
                    .padding(12)
                    .background(Color.white)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .stroke(GrColors.border, lineWidth: 1)
                    )
            } else {
                ProgressView().frame(width: size, height: size)
            }
        }
        .task(id: "\(payload)|\(size)") {
            qrImage = await QrGenerator.generate(from: payload, size: size * 2)
        }
        .onAppear { applyBrightnessBoostIfNeeded() }
        .onDisappear { restoreBrightnessIfNeeded() }
        .onChange(of: scenePhase) { _, phase in
            switch phase {
            case .active:
                applyBrightnessBoostIfNeeded()
            case .inactive, .background:
                restoreBrightnessIfNeeded()
            @unknown default:
                break
            }
        }
    }

    private func applyBrightnessBoostIfNeeded() {
        guard boostBrightness else { return }
        UIApplication.shared.isIdleTimerDisabled = true
        if previousBrightness == nil {
            previousBrightness = UIScreen.main.brightness
        }
        UIScreen.main.brightness = max(UIScreen.main.brightness, 0.92)
    }

    private func restoreBrightnessIfNeeded() {
        guard boostBrightness else { return }
        UIApplication.shared.isIdleTimerDisabled = false
        if let previous = previousBrightness {
            UIScreen.main.brightness = previous
            previousBrightness = nil
        }
    }
}

public struct QrScannerSheet: View {
    public let lang: String
    public let title: String
    public let onScanned: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var cameraStatus: AVAuthorizationStatus = AVCaptureDevice.authorizationStatus(for: .video)
    @State private var scannerError: String?
    @State private var manualInput: String = ""
    @State private var torchOn: Bool = false

    public init(lang: String, title: String, onScanned: @escaping (String) -> Void) {
        self.lang = lang
        self.title = title
        self.onScanned = onScanned
    }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 16) {
                switch cameraStatus {
                case .authorized:
                    qrCameraView
                        .frame(maxWidth: .infinity)
                        .frame(height: 300)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .stroke(GrColors.primary.opacity(0.6), lineWidth: 2)
                        )
                    if let scannerError {
                        Text(scannerError)
                            .font(GrTypography.caption)
                            .foregroundStyle(GrColors.danger)
                    }
                case .notDetermined:
                    ProgressView()
                        .task {
                            let granted = await AVCaptureDevice.requestAccess(for: .video)
                            cameraStatus = granted ? .authorized : .denied
                        }
                default:
                    VStack(spacing: 10) {
                        Image(systemName: "camera.fill")
                            .font(.largeTitle)
                            .foregroundStyle(GrColors.muted)
                        Text(L10n.tr("event_scanner_unavailable", lang: lang))
                            .font(GrTypography.body)
                            .foregroundStyle(GrColors.muted)
                            .multilineTextAlignment(.center)
                    }
                    .padding()
                    .frame(maxWidth: .infinity)
                    .grCard()
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text(L10n.tr("event_code_hint", lang: lang))
                        .font(GrTypography.caption)
                        .foregroundStyle(GrColors.muted)
                    HStack {
                        TextField(L10n.tr("event_enter_code", lang: lang), text: $manualInput)
                            .textFieldStyle(.roundedBorder)
                            .autocorrectionDisabled()
                            .textInputAutocapitalization(.never)
                        Button(L10n.tr("common_confirm", lang: lang)) {
                            let trimmed = manualInput.trimmingCharacters(in: .whitespacesAndNewlines)
                            guard !trimmed.isEmpty else { return }
                            onScanned(trimmed)
                            dismiss()
                        }
                        .buttonStyle(GrPrimaryButtonStyle())
                    }
                }
                Spacer()
            }
            .padding()
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("common_cancel", lang: lang)) { dismiss() }
                }
                if cameraStatus == .authorized {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button {
                            torchOn.toggle()
                            Self.setTorch(enabled: torchOn)
                        } label: {
                            Image(systemName: torchOn ? "flashlight.on.fill" : "flashlight.off.fill")
                        }
                    }
                }
            }
            .onDisappear {
                if torchOn {
                    Self.setTorch(enabled: false)
                }
            }
        }
    }

    @ViewBuilder
    private var qrCameraView: some View {
        #if canImport(VisionKit) && os(iOS)
        if DataScannerViewController.isSupported && DataScannerViewController.isAvailable {
            VisionKitQrScannerView { code in
                Haptics.success()
                onScanned(code)
                dismiss()
            } onError: { err in
                scannerError = err
            }
        } else {
            CameraQrPreviewView { code in
                Haptics.success()
                onScanned(code)
                dismiss()
            } onError: { err in
                scannerError = err
            }
        }
        #else
        CameraQrPreviewView { code in
            Haptics.success()
            onScanned(code)
            dismiss()
        } onError: { err in
            scannerError = err
        }
        #endif
    }

    private static func setTorch(enabled: Bool) {
        guard let device = AVCaptureDevice.default(for: .video), device.hasTorch else { return }
        try? device.lockForConfiguration()
        device.torchMode = enabled ? .on : .off
        device.unlockForConfiguration()
    }
}

#if canImport(VisionKit) && os(iOS)
@MainActor
private struct VisionKitQrScannerView: UIViewControllerRepresentable {
    let onScanned: (String) -> Void
    let onError: (String) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onScanned: onScanned)
    }

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let vc = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])],
            qualityLevel: .balanced,
            recognizesMultipleItems: false,
            isPinchToZoomEnabled: true,
            isGuidanceEnabled: false,
            isHighlightingEnabled: true
        )
        vc.delegate = context.coordinator
        do {
            try vc.startScanning()
        } catch {
            onError(error.localizedDescription)
        }
        return vc
    }

    func updateUIViewController(_ uiViewController: DataScannerViewController, context: Context) {}

    static func dismantleUIViewController(_ uiViewController: DataScannerViewController, coordinator: Coordinator) {
        uiViewController.stopScanning()
    }

    @MainActor
    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let onScanned: (String) -> Void
        private var didEmit = false

        init(onScanned: @escaping (String) -> Void) {
            self.onScanned = onScanned
        }

        func dataScanner(_ dataScanner: DataScannerViewController, didAdd addedItems: [RecognizedItem], allItems: [RecognizedItem]) {
            guard !didEmit else { return }
            for item in addedItems {
                if case .barcode(let code) = item,
                   let payload = code.payloadStringValue,
                   !payload.isEmpty {
                    didEmit = true
                    dataScanner.stopScanning()
                    onScanned(payload)
                    return
                }
            }
        }
    }
}
#endif

private struct CameraQrPreviewView: UIViewControllerRepresentable {
    let onScanned: (String) -> Void
    let onError: (String) -> Void

    func makeUIViewController(context: Context) -> ScannerViewController {
        let vc = ScannerViewController()
        vc.onScanned = onScanned
        vc.onError = onError
        return vc
    }

    func updateUIViewController(_ uiViewController: ScannerViewController, context: Context) {}

    final class ScannerViewController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
        var onScanned: ((String) -> Void)?
        var onError: ((String) -> Void)?

        private let session = AVCaptureSession()
        private let sessionQueue = DispatchQueue(label: "org.pjstatecm.graceride.qr-session", qos: .userInitiated)
        private var previewLayer: AVCaptureVideoPreviewLayer?
        private var didEmit = false

        override func viewDidLoad() {
            super.viewDidLoad()
            view.backgroundColor = .black

            guard let device = AVCaptureDevice.default(for: .video),
                  let input = try? AVCaptureDeviceInput(device: device),
                  session.canAddInput(input) else {
                onError?("Camera unavailable")
                return
            }
            session.addInput(input)

            let output = AVCaptureMetadataOutput()
            guard session.canAddOutput(output) else {
                onError?("QR metadata output unavailable")
                return
            }
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self, queue: .main)
            output.metadataObjectTypes = [.qr]

            let layer = AVCaptureVideoPreviewLayer(session: session)
            layer.videoGravity = .resizeAspectFill
            layer.frame = view.bounds
            view.layer.addSublayer(layer)
            previewLayer = layer

            sessionQueue.async { [weak session] in
                session?.startRunning()
            }
        }

        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            previewLayer?.frame = view.bounds
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            sessionQueue.async { [weak session] in
                if session?.isRunning == true {
                    session?.stopRunning()
                }
            }
        }

        nonisolated func metadataOutput(
            _ output: AVCaptureMetadataOutput,
            didOutput metadataObjects: [AVMetadataObject],
            from connection: AVCaptureConnection
        ) {
            guard let obj = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
                  obj.type == .qr,
                  let raw = obj.stringValue,
                  !raw.isEmpty else {
                return
            }
            MainActor.assumeIsolated {
                guard !didEmit else { return }
                didEmit = true
                let cap = session
                sessionQueue.async {
                    cap.stopRunning()
                }
                onScanned?(raw)
            }
        }
    }
}

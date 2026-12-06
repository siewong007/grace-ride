import Foundation

/// Thread-safe native facade over `graceride-ffi` (UniFFI static XCFramework).
///
/// Mirrors every helper exposed by the web WASM packages (`qr`, `studio`, `member`, `admin`)
/// so iOS and macOS targets execute the exact same Rust core logic locally.
public enum GraceRideCoreBridge {
    // MARK: - QR Coding & Decoding

    public static func decodeQrRgba(rgba: Data, width: UInt32, height: UInt32) -> String? {
        graceride_ffi_decodeQrRgba(rgba: rgba, width: width, height: height)
    }

    public static func encodeQrSvg(payload: String, margin: UInt32 = 4) throws -> String {
        try graceride_ffi_encodeQrSvg(payload: payload, margin: margin)
    }

    public static func encodeQrModules(payload: String) throws -> FfiQrModules {
        try graceride_ffi_encodeQrModules(payload: payload)
    }

    // MARK: - GrokBot Studio Vector Synthesis

    public static func buildGrokbotSvg(
        shape: String,
        face: String,
        color: String,
        size: UInt32 = 512
    ) throws -> String {
        try graceride_ffi_buildGrokbotSvg(shape: shape, face: face, color: color, size: size)
    }

    // MARK: - Member Security & Media

    public static func validatePassword(
        password: String,
        email: String = "",
        name: String = "",
        phone: String = ""
    ) -> FfiPasswordVerdict {
        graceride_ffi_validatePassword(
            password: password.precomposedStringWithCanonicalMapping,
            email: email.precomposedStringWithCanonicalMapping,
            name: name.precomposedStringWithCanonicalMapping,
            phone: phone.precomposedStringWithCanonicalMapping
        )
    }

    public static func extractReceiptRef(
        bytes: Data,
        originalName: String = "receipt.pdf",
        extraText: String? = nil
    ) -> FfiReceiptExtraction {
        graceride_ffi_extractReceiptRef(
            bytes: bytes,
            originalName: originalName,
            extraText: extraText
        )
    }

    public static func stripImageMetadata(bytes: Data) throws -> FfiStrippedImage {
        try graceride_ffi_stripImageMetadata(bytes: bytes)
    }

    // MARK: - Admin Planning & Documents

    public static func arrangeEventPlanJson(_ inputJson: String) throws -> String {
        try graceride_ffi_arrangeEventPlanJson(inputJson: inputJson)
    }

    public static func arrangeEventPlanScenariosJson(_ inputJson: String) throws -> String {
        try graceride_ffi_arrangeEventPlanScenariosJson(inputJson: inputJson)
    }

    public static func optimizeStopOrderJson(_ inputJson: String) throws -> String {
        try graceride_ffi_optimizeStopOrderJson(inputJson: inputJson)
    }

    public static func parseFareFileJson(
        bytes: Data,
        fileName: String,
        areasJson: String,
        existingFaresJson: String = "[]"
    ) throws -> String {
        try graceride_ffi_parseFareFileJson(
            bytes: bytes,
            fileName: fileName,
            areasJson: areasJson,
            existingFaresJson: existingFaresJson
        )
    }

    public static func readXlsxWorkbookJson(bytes: Data) throws -> String {
        try graceride_ffi_readXlsxWorkbookJson(bytes: bytes)
    }

    public static func buildXlsxWorkbookBytes(specJson: String) throws -> Data {
        try graceride_ffi_buildXlsxWorkbookBytes(specJson: specJson)
    }

    public static func routeErConnectorsJson(_ geomJson: String) throws -> String {
        try graceride_ffi_routeErConnectorsJson(geomJson: geomJson)
    }
}

// Forward directly to UniFFI-generated top-level Swift bindings in `Generated/graceride_ffi.swift`
// (named explicitly here to avoid shadowing by `GraceRideCoreBridge` static methods of the same name).
private func graceride_ffi_decodeQrRgba(rgba: Data, width: UInt32, height: UInt32) -> String? {
    decodeQrRgba(rgba: rgba, width: width, height: height)
}

private func graceride_ffi_encodeQrSvg(payload: String, margin: UInt32) throws -> String {
    try encodeQrSvg(payload: payload, margin: margin)
}

private func graceride_ffi_encodeQrModules(payload: String) throws -> FfiQrModules {
    try encodeQrModules(payload: payload)
}

private func graceride_ffi_buildGrokbotSvg(
    shape: String,
    face: String,
    color: String,
    size: UInt32
) throws -> String {
    try buildGrokbotSvg(shape: shape, face: face, color: color, size: size)
}

private func graceride_ffi_validatePassword(
    password: String,
    email: String,
    name: String,
    phone: String
) -> FfiPasswordVerdict {
    validatePassword(password: password, email: email, name: name, phone: phone)
}

private func graceride_ffi_extractReceiptRef(
    bytes: Data,
    originalName: String,
    extraText: String?
) -> FfiReceiptExtraction {
    extractReceiptRef(bytes: bytes, originalName: originalName, extraText: extraText)
}

private func graceride_ffi_stripImageMetadata(bytes: Data) throws -> FfiStrippedImage {
    try stripImageMetadata(bytes: bytes)
}

private func graceride_ffi_arrangeEventPlanJson(inputJson: String) throws -> String {
    try arrangeEventPlanJson(inputJson: inputJson)
}

private func graceride_ffi_arrangeEventPlanScenariosJson(inputJson: String) throws -> String {
    try arrangeEventPlanScenariosJson(inputJson: inputJson)
}

private func graceride_ffi_optimizeStopOrderJson(inputJson: String) throws -> String {
    try optimizeStopOrderJson(inputJson: inputJson)
}

private func graceride_ffi_parseFareFileJson(
    bytes: Data,
    fileName: String,
    areasJson: String,
    existingFaresJson: String
) throws -> String {
    try parseFareFileJson(
        bytes: bytes,
        fileName: fileName,
        areasJson: areasJson,
        existingFaresJson: existingFaresJson
    )
}

private func graceride_ffi_readXlsxWorkbookJson(bytes: Data) throws -> String {
    try readXlsxWorkbookJson(bytes: bytes)
}

private func graceride_ffi_buildXlsxWorkbookBytes(specJson: String) throws -> Data {
    try buildXlsxWorkbookBytes(specJson: specJson)
}

private func graceride_ffi_routeErConnectorsJson(geomJson: String) throws -> String {
    try routeErConnectorsJson(geomJson: geomJson)
}

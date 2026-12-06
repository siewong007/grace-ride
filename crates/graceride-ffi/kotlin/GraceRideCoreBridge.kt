package com.graceride.ffi

import java.text.Normalizer
import uniffi.graceride_ffi.CoreFfiException
import uniffi.graceride_ffi.FfiPasswordVerdict
import uniffi.graceride_ffi.FfiQrModules
import uniffi.graceride_ffi.FfiReceiptExtraction
import uniffi.graceride_ffi.FfiStrippedImage
import uniffi.graceride_ffi.arrangeEventPlanJson as ffiArrangeEventPlanJson
import uniffi.graceride_ffi.arrangeEventPlanScenariosJson as ffiArrangeEventPlanScenariosJson
import uniffi.graceride_ffi.buildGrokbotSvg as ffiBuildGrokbotSvg
import uniffi.graceride_ffi.buildXlsxWorkbookBytes as ffiBuildXlsxWorkbookBytes
import uniffi.graceride_ffi.decodeQrRgba as ffiDecodeQrRgba
import uniffi.graceride_ffi.encodeQrModules as ffiEncodeQrModules
import uniffi.graceride_ffi.encodeQrSvg as ffiEncodeQrSvg
import uniffi.graceride_ffi.extractReceiptRef as ffiExtractReceiptRef
import uniffi.graceride_ffi.optimizeStopOrderJson as ffiOptimizeStopOrderJson
import uniffi.graceride_ffi.parseFareFileJson as ffiParseFareFileJson
import uniffi.graceride_ffi.readXlsxWorkbookJson as ffiReadXlsxWorkbookJson
import uniffi.graceride_ffi.routeErConnectorsJson as ffiRouteErConnectorsJson
import uniffi.graceride_ffi.stripImageMetadata as ffiStripImageMetadata
import uniffi.graceride_ffi.validatePassword as ffiValidatePassword

/**
 * Idiomatic Kotlin facade over UniFFI `graceride_ffi` native bindings.
 *
 * Ensures Unicode NFC normalization for NIST SP 800-63B password validation and provides
 * default arguments mirroring Grace Ride's web WASM and Swift adapters.
 */
object GraceRideCoreBridge {
    private fun nfc(value: String): String =
        Normalizer.normalize(value, Normalizer.Form.NFC)

    // --- QR Coding & Decoding ---

    fun decodeQrRgba(rgba: ByteArray, width: Int, height: Int): String? {
        require(width >= 0 && height >= 0) { "Image dimensions must be non-negative" }
        return ffiDecodeQrRgba(rgba, width.toUInt(), height.toUInt())
    }

    @Throws(CoreFfiException::class)
    fun encodeQrSvg(payload: String, margin: Int = 4): String {
        require(margin >= 0) { "QR margin must be non-negative" }
        return ffiEncodeQrSvg(payload, margin.toUInt())
    }

    @Throws(CoreFfiException::class)
    fun encodeQrModules(payload: String): FfiQrModules =
        ffiEncodeQrModules(payload)

    // --- GrokBot Studio Vector Synthesis ---

    @Throws(CoreFfiException::class)
    fun buildGrokbotSvg(
        shape: String,
        face: String,
        color: String,
        size: Int = 512,
    ): String {
        require(size > 0) { "SVG size must be positive" }
        return ffiBuildGrokbotSvg(shape, face, color, size.toUInt())
    }

    // --- Member Security & Media ---

    fun validatePassword(
        password: String,
        email: String = "",
        name: String = "",
        phone: String = "",
    ): FfiPasswordVerdict =
        ffiValidatePassword(
            password = nfc(password),
            email = nfc(email),
            name = nfc(name),
            phone = nfc(phone),
        )

    fun extractReceiptRef(
        bytes: ByteArray,
        originalName: String = "receipt.pdf",
        extraText: String? = null,
    ): FfiReceiptExtraction =
        ffiExtractReceiptRef(bytes, originalName, extraText)

    @Throws(CoreFfiException::class)
    fun stripImageMetadata(bytes: ByteArray): FfiStrippedImage =
        ffiStripImageMetadata(bytes)

    // --- Admin Planning & Documents ---

    @Throws(CoreFfiException::class)
    fun arrangeEventPlanJson(inputJson: String): String =
        ffiArrangeEventPlanJson(inputJson)

    @Throws(CoreFfiException::class)
    fun arrangeEventPlanScenariosJson(inputJson: String): String =
        ffiArrangeEventPlanScenariosJson(inputJson)

    @Throws(CoreFfiException::class)
    fun optimizeStopOrderJson(inputJson: String): String =
        ffiOptimizeStopOrderJson(inputJson)

    @Throws(CoreFfiException::class)
    fun parseFareFileJson(
        bytes: ByteArray,
        fileName: String,
        areasJson: String,
        existingFaresJson: String = "[]",
    ): String =
        ffiParseFareFileJson(bytes, fileName, areasJson, existingFaresJson)

    @Throws(CoreFfiException::class)
    fun readXlsxWorkbookJson(bytes: ByteArray): String =
        ffiReadXlsxWorkbookJson(bytes)

    @Throws(CoreFfiException::class)
    fun buildXlsxWorkbookBytes(specJson: String): ByteArray =
        ffiBuildXlsxWorkbookBytes(specJson)

    @Throws(CoreFfiException::class)
    fun routeErConnectorsJson(geomJson: String): String =
        ffiRouteErConnectorsJson(geomJson)
}

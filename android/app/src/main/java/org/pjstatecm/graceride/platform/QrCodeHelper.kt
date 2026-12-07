package org.pjstatecm.graceride.platform

import android.content.Context
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

sealed interface CheckinParseResult {
    data class Code(val value: String) : CheckinParseResult
    data object WrongEvent : CheckinParseResult
    data object Invalid : CheckinParseResult
}

private val CHECKIN_EVENT_PATH_RE = Regex("/events/(\\d+)/checkin", RegexOption.IGNORE_CASE)
private val GRPASS_RE = Regex("^grpass:(\\d*):(.+)$", RegexOption.IGNORE_CASE)

private fun decodePercentComponent(encoded: String): String {
    if ('%' !in encoded) return encoded
    val out = ArrayList<Byte>(encoded.length)
    var i = 0
    while (i < encoded.length) {
        val ch = encoded[i]
        if (ch == '%' && i + 2 < encoded.length) {
            val hi = encoded[i + 1].digitToIntOrNull(16)
            val lo = encoded[i + 2].digitToIntOrNull(16)
            if (hi != null && lo != null) {
                out.add(((hi shl 4) or lo).toByte())
                i += 3
                continue
            }
        }
        for (b in ch.toString().encodeToByteArray()) out.add(b)
        i++
    }
    return out.toByteArray().decodeToString()
}

private fun parseQueryParams(rawQuery: String?): Map<String, String> {
    val q = rawQuery?.trim()?.takeIf { it.isNotEmpty() } ?: return emptyMap()
    val out = LinkedHashMap<String, String>()
    for (pair in q.split('&')) {
        val idx = pair.indexOf('=')
        if (idx <= 0) continue
        val key = decodePercentComponent(pair.substring(0, idx))
        val value = decodePercentComponent(pair.substring(idx + 1))
        out[key] = value
    }
    return out
}

/**
 * Normalizes a scanned or pasted venue check-in code or URL, detecting wrong-event QR codes and
 * rejecting `GRPASS:` member passes in self-check-in mode.
 */
fun parseCheckinInput(raw: String, currentEventId: Long): CheckinParseResult {
    val trimmed = raw.trim()
    if (trimmed.isEmpty() || trimmed.length > MAX_QR_PAYLOAD_LEN) return CheckinParseResult.Invalid
    if (GRPASS_RE.matches(trimmed)) return CheckinParseResult.Invalid
    val looksLikeUrl = trimmed.startsWith("http://", ignoreCase = true) ||
        trimmed.startsWith("https://", ignoreCase = true) ||
        trimmed.startsWith("graceride://", ignoreCase = true) ||
        trimmed.startsWith("/events/", ignoreCase = true) ||
        trimmed.contains("code=", ignoreCase = true)
    if (!looksLikeUrl) return CheckinParseResult.Code(trimmed)

    val uri = runCatching {
        java.net.URI(if (trimmed.startsWith("code=", ignoreCase = true)) "https://local/?$trimmed" else trimmed)
    }.getOrNull()
    val path = uri?.path ?: trimmed.substringBefore('?').substringBefore('#')
    val pathEventId = CHECKIN_EVENT_PATH_RE.find(path)?.groupValues?.get(1)?.toLongOrNull()
    if (pathEventId != null && pathEventId != currentEventId) {
        return CheckinParseResult.WrongEvent
    }
    val rawQuery = uri?.rawQuery ?: trimmed.substringAfter('?', "").substringBefore('#')
    val params = parseQueryParams(rawQuery)
    val code = params.entries.firstOrNull { it.key.equals("code", ignoreCase = true) }?.value?.trim()
    if (!code.isNullOrEmpty()) return CheckinParseResult.Code(code)
    if (pathEventId != null) return CheckinParseResult.Code("")
    return CheckinParseResult.Invalid
}

/** Normalizes a scanned or manually entered member pass (`GRPASS:{eventId}:{code}`). */
fun parseMemberPassInput(raw: String, currentEventId: Long): CheckinParseResult {
    val trimmed = raw.trim()
    if (trimmed.isEmpty() || trimmed.length > MAX_QR_PAYLOAD_LEN) return CheckinParseResult.Invalid
    val m = GRPASS_RE.matchEntire(trimmed) ?: return CheckinParseResult.Code(trimmed)
    val eventPart = m.groupValues[1]
    val pass = m.groupValues[2].trim()
    if (pass.isEmpty()) return CheckinParseResult.Invalid
    if (eventPart.isNotEmpty() && eventPart.toLongOrNull() != currentEventId) {
        return CheckinParseResult.WrongEvent
    }
    return CheckinParseResult.Code(pass)
}

/**
 * Launches Google Play Services native QR Code Scanner (zero `CAMERA` permission required).
 */
fun launchNativeQrScanner(
    context: Context,
    onResult: (String) -> Unit,
    onUnavailable: () -> Unit,
) {
    try {
        val options = GmsBarcodeScannerOptions.Builder()
            .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
            .enableAutoZoom()
            .build()
        GmsBarcodeScanning.getClient(context, options)
            .startScan()
            .addOnSuccessListener { barcode ->
                val raw = barcode.rawValue?.trim()
                if (!raw.isNullOrEmpty()) onResult(raw) else onUnavailable()
            }
            .addOnCanceledListener {
                onUnavailable()
            }
            .addOnFailureListener {
                onUnavailable()
            }
    } catch (_: Exception) {
        onUnavailable()
    }
}

/** Suspending wrapper over Play Services native QR scanner for [GraceRideWebShell]. */
suspend fun scanQrCode(context: Context): String? = suspendCancellableCoroutine { cont ->
    launchNativeQrScanner(
        context = context,
        onResult = { value -> if (cont.isActive) cont.resume(value) },
        onUnavailable = { if (cont.isActive) cont.resume(null) },
    )
}

private const val MAX_QR_PAYLOAD_LEN = 2048

package org.pjstatecm.graceride.ui

/**
 * Minimal route constants and path sanitizer retained for notifications, widgets, App Links, and
 * [org.pjstatecm.graceride.ui.shell.GraceRideWebShell].
 */
object Routes {
    const val HOME = "/"
    const val RIDES = "/rides"
    const val EVENTS = "/events"
    const val NOTIFICATIONS = "/notifications"
    const val DRIVE_HUB = "/drive"

    private val PUBLIC_PREFIXES = listOf("/invite/", "/visit/", "/care/", "/reset-passkey", "/terms", "/licenses", "/licences")

    fun isPublicPath(path: String): Boolean {
        val clean = sanitizeCleanPath(path) ?: return false
        return PUBLIC_PREFIXES.any { prefix ->
            if (prefix.endsWith('/')) clean.startsWith(prefix) || clean == prefix.dropLast(1)
            else clean == prefix || clean.startsWith("$prefix/")
        }
    }

    /**
     * Canonicalizes an internal path candidate and rejects open redirects (`//evil.com`),
     * backslashes, CRLF/control chars, scheme prefixes (`javascript:`, `https:`), dot-traversal,
     * percent-encoded traversal/separators, and `/api` endpoints.
     */
    fun sanitizeCleanPath(raw: String?): String? {
        val trimmed = raw?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        if (!trimmed.startsWith("/") || trimmed.startsWith("//")) return null
        if (trimmed.contains('\\') || trimmed.any { it.isISOControl() }) return null
        val clean = trimmed.substringBefore('?').substringBefore('#').trimEnd('/').ifEmpty { "/" }
        if (clean == "/api" || clean.startsWith("/api/") || clean.contains(':')) return null
        val lower = clean.lowercase()
        if (lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c")) return null
        if (clean != "/" && clean.split('/').drop(1).any { it == "." || it == ".." }) return null
        return clean
    }

    /** Preserves sanitized query/fragment parameters on a validated internal path. */
    fun sanitizePathWithQuery(raw: String?): String? {
        val trimmed = raw?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        val clean = sanitizeCleanPath(trimmed) ?: return null
        val suffix = buildString {
            val qIdx = trimmed.indexOf('?')
            val hIdx = trimmed.indexOf('#')
            when {
                qIdx >= 0 && hIdx > qIdx -> {
                    append(trimmed.substring(qIdx, hIdx))
                    append(trimmed.substring(hIdx))
                }
                qIdx >= 0 -> append(trimmed.substring(qIdx))
                hIdx >= 0 -> append(trimmed.substring(hIdx))
            }
        }
        return if (clean == "/" && suffix.isNotEmpty() && !suffix.startsWith('?')) "/$suffix" else "$clean$suffix"
    }
}

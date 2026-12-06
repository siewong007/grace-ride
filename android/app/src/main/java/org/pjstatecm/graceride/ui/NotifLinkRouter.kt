package org.pjstatecm.graceride.ui

import java.net.URI

sealed class NotifDestination {
    data class Web(val path: String) : NotifDestination()
    data object None : NotifDestination()
}

object NotifLinkRouter {
    private val rideDetailRe = Regex("^/rides/(\\d+)$")
    private val adminRideDetailRe = Regex("^/admin/rides/(\\d+)$")
    private val trustedHosts = setOf("graceride.saliminn.my")

    fun extractRideId(link: String?): Long? {
        val clean = link?.trim()?.substringBefore('?')?.substringBefore('#')?.trimEnd('/') ?: return null
        return (rideDetailRe.find(clean) ?: adminRideDetailRe.find(clean))?.groupValues?.get(1)?.toLongOrNull()
    }

    /**
     * Converts verified HTTPS App Links (`https://graceride.saliminn.my/rides/12`) and
     * internal shortcut URIs (`graceride://open/drive`) into a normalized internal path,
     * rejecting untrusted external hosts or embedded userinfo.
     */
    fun extractPathFromIntentUri(uriString: String?, extraTrustedHosts: Set<String> = emptySet()): String? {
        val raw = uriString?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        val uri = runCatching { URI(raw) }.getOrNull() ?: return null
        if (!uri.rawUserInfo.isNullOrEmpty()) return null
        val scheme = uri.scheme?.lowercase() ?: return null
        val host = uri.host?.lowercase() ?: return null
        val rawPath = uri.rawPath.orEmpty().ifEmpty { "/" }
        val query = uri.rawQuery?.takeIf { it.isNotBlank() }?.let { "?$it" }.orEmpty()
        val fragment = uri.rawFragment?.takeIf { it.isNotBlank() }?.let { "#$it" }.orEmpty()
        val candidate = rawPath + query + fragment
        if (Routes.sanitizeCleanPath(candidate) == null) return null
        return when {
            scheme == "graceride" && host == "open" -> candidate
            scheme == "https" && (host in trustedHosts || host in extraTrustedHosts) -> candidate
            else -> null
        }
    }

    fun resolve(link: String?): NotifDestination {
        val clean = Routes.sanitizePathWithQuery(link) ?: return NotifDestination.None
        return NotifDestination.Web(clean)
    }
}

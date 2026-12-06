package org.pjstatecm.graceride.ui

import java.net.URI

sealed class NotifDestination {
    data class Native(val route: String) : NotifDestination()
    data class Web(val path: String) : NotifDestination()
    data object None : NotifDestination()
}

object NotifLinkRouter {
    private val rideDetailRe = Regex("^/rides/(\\d+)$")
    private val adminRideDetailRe = Regex("^/admin/rides/(\\d+)$")
    private val planTransportRe = Regex("^/admin/events/(\\d+)/plan$")
    private val eventDetailRe = Regex("^/events/(\\d+)$")
    private val eventEditRe = Regex("^/events/(\\d+)/edit$")
    private val eventCheckinRe = Regex("^/events/(\\d+)/checkin$")
    private val inviteTokenRe = Regex("^/invite/([^/]+)$")
    private val resetPasskeyTokenRe = Regex("^/reset-passkey/([^/]+)$")
    private val visitTokenRe = Regex("^/visit/([^/]+)$")
    private val careTokenRe = Regex("^/care/([^/]+)$")
    private val settlementDetailRe = Regex("^/settlements/(\\d+)$")
    private val settlementEditRe = Regex("^/settlements/(\\d+)/edit$")
    private val eventSettleRe = Regex("^/events/(\\d+)/settle$")
    private val reimbDetailRe = Regex("^/reimbursements/(\\d+)$")
    private val helpDetailRe = Regex("^/help/(\\d+)$")
    private val helpGuideEditRe = Regex("^/help/guides/([^/]+)/edit$")
    private val helpGuideDetailRe = Regex("^/help/guides/([^/]+)$")
    private val trustedHosts = setOf("graceride.saliminn.my")

    fun extractRideId(link: String?): Long? {
        val clean = link?.trim()?.substringBefore('?')?.substringBefore('#')?.trimEnd('/') ?: return null
        return (rideDetailRe.find(clean) ?: adminRideDetailRe.find(clean))?.groupValues?.get(1)?.toLongOrNull()
    }

    /**
     * Converts verified HTTPS App Links (`https://graceride.saliminn.my/rides/12`) and
     * internal shortcut URIs (`graceride://open/drive`) into a normalized internal path
     * suitable for [resolve], rejecting untrusted external hosts.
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
        val raw = link?.trim() ?: return NotifDestination.None
        val clean = Routes.sanitizeCleanPath(raw) ?: return NotifDestination.None
        val beforeHash = raw.substringBefore('#')
        val query = beforeHash.substringAfter('?', "")
        val params = if (query.isBlank()) {
            emptyMap()
        } else {
            query.split('&').mapNotNull { kv ->
                val idx = kv.indexOf('=')
                if (idx <= 0) null else kv.substring(0, idx) to decodeQueryValue(kv.substring(idx + 1))
            }.toMap()
        }

        rideDetailRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.rideDetail(id))
        }
        adminRideDetailRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.rideDetail(id))
        }
        planTransportRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.planTransport(id, draftId = params["draft"]?.toLongOrNull()))
        }
        eventCheckinRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            val code = params["code"]?.trim()?.takeIf { c -> c.isNotEmpty() }
            return NotifDestination.Native(Routes.eventDetail(id, checkinCode = code, openCheckin = code == null))
        }
        eventEditRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.eventEdit(id))
        }
        eventDetailRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.eventDetail(id))
        }
        inviteTokenRe.find(clean)?.let {
            return NotifDestination.Native(Routes.invite(decodeQueryValue(it.groupValues[1], plusAsSpace = false)))
        }
        visitTokenRe.find(clean)?.let {
            return NotifDestination.Native(Routes.visit(decodeQueryValue(it.groupValues[1], plusAsSpace = false)))
        }
        careTokenRe.find(clean)?.let {
            return NotifDestination.Native(Routes.carePass(decodeQueryValue(it.groupValues[1], plusAsSpace = false)))
        }
        settlementEditRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.settlementForm(settlementId = id))
        }
        settlementDetailRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.settlementDetail(id))
        }
        eventSettleRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.settlementForm(eventId = id))
        }
        reimbDetailRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.reimbursementDetail(id))
        }
        helpDetailRe.find(clean)?.let {
            val id = it.groupValues[1].toLongOrNull() ?: return NotifDestination.None
            return NotifDestination.Native(Routes.helpDetail(id))
        }
        helpGuideEditRe.find(clean)?.let {
            return NotifDestination.Native(Routes.helpGuideEditor(it.groupValues[1]))
        }
        helpGuideDetailRe.find(clean)?.let {
            val key = it.groupValues[1]
            return if (key == "new") {
                NotifDestination.Native(Routes.helpGuideEditor(null))
            } else {
                NotifDestination.Native(Routes.helpGuideDetail(key))
            }
        }

        return when {
            clean == "/" -> NotifDestination.Native(Routes.HOME)
            clean == "/events/new" -> NotifDestination.Native(Routes.eventNew(params["duplicate"]?.toLongOrNull()))
            clean == "/terms" -> NotifDestination.Native(Routes.TERMS_PUBLIC)
            clean == "/licences" || clean == "/licenses" -> NotifDestination.Native(Routes.LICENSES)
            clean == "/me/family" -> NotifDestination.Native(Routes.FAMILY)
            clean == "/rides" -> NotifDestination.Native(Routes.RIDES)
            clean == "/ride-new" || clean == "/rides/new" -> NotifDestination.Native(
                Routes.rideNew(
                    eventId = params["event"]?.toLongOrNull(),
                    proxy = params["proxy"] == "1" || params["proxy"].equals("true", ignoreCase = true),
                ),
            )
            clean == "/events" -> NotifDestination.Native(Routes.EVENTS)
            clean == "/costs" -> NotifDestination.Native(Routes.COSTS)
            clean == "/history" -> NotifDestination.Native(Routes.HISTORY)
            clean == "/me" || clean == "/profile" -> NotifDestination.Native(Routes.PROFILE)
            clean == "/notifications" -> NotifDestination.Native(Routes.NOTIFICATIONS)
            clean == "/drive" -> NotifDestination.Native(Routes.DRIVE_HUB)
            clean == "/driver" -> NotifDestination.Native(Routes.DRIVER_SETTINGS)
            clean == "/admin/traffic" -> NotifDestination.Native(
                Routes.traffic(
                    tab = params["tab"]?.takeIf { it in setOf("plans", "rides", "live", "areas") } ?: "plans",
                    view = params["view"]?.takeIf { it in setOf("rides", "drafts") } ?: "rides",
                    areaTab = params["areaTab"]?.takeIf { it in setOf("photos", "fares", "areas") } ?: "photos",
                    planFilter = params["planFilter"]?.takeIf { it.isNotBlank() },
                ),
            )
            clean == "/admin/live" -> NotifDestination.Native(Routes.traffic(tab = "live"))
            clean == "/admin/rides" -> NotifDestination.Native(
                Routes.traffic(
                    tab = "rides",
                    view = params["view"]?.takeIf { it in setOf("rides", "drafts") } ?: "rides",
                    status = params["status"]?.takeIf { it.isNotBlank() },
                    attention = params["attention"] == "1" || params["attention"].equals("true", ignoreCase = true),
                ),
            )
            clean == "/studio" -> NotifDestination.Native(
                Routes.studio(
                    shape = params["shape"],
                    color = params["color"],
                    face = params["face"],
                ),
            )
            clean == "/admin/members" -> NotifDestination.Native(
                Routes.adminMembers(
                    tab = params["tab"]?.takeIf { it in setOf("members", "invites", "recovery") } ?: "members",
                    status = params["status"]?.takeIf { it.isNotBlank() },
                ),
            )
            clean == "/admin/announcements" -> NotifDestination.Native(Routes.announcements(manage = true))
            clean == "/announcements" -> NotifDestination.Native(Routes.announcements(manage = false))
            clean == "/settlements" -> NotifDestination.Native(Routes.SETTLEMENTS)
            clean == "/reimbursements" -> NotifDestination.Native(Routes.REIMBURSEMENTS)
            clean == "/reimbursements/new" -> NotifDestination.Native(
                Routes.reimbursementForm(editId = params["edit"]?.toLongOrNull()),
            )
            clean == "/admin/reimbursements" -> NotifDestination.Native(
                Routes.adminReimbursements(
                    tab = params["tab"]?.takeIf { it in setOf("review", "payout", "batches") } ?: "review",
                ),
            )
            clean == "/help" -> NotifDestination.Native(
                Routes.help(
                    rideId = params["ride"]?.toLongOrNull(),
                    tab = params["tab"]?.takeIf { it in setOf("guides", "tickets") },
                ),
            )
            clean == "/help/guides/new" -> NotifDestination.Native(Routes.helpGuideEditor(null))
            clean == "/report" -> NotifDestination.Native(Routes.REPORT)
            clean == "/admin/reports" -> NotifDestination.Native(
                Routes.adminReports(tab = params["tab"]?.takeIf { it.isNotBlank() }),
            )
            clean == "/admin" || clean == "/admin/menu" || clean == "/admin/dashboard" ->
                NotifDestination.Native(Routes.ADMIN_CONSOLE)
            clean == "/admin/roles" -> NotifDestination.Native(Routes.ADMIN_ROLES)
            clean == "/admin/audit" -> NotifDestination.Native(Routes.ADMIN_AUDIT)
            clean == "/admin/fares" -> NotifDestination.Native(
                Routes.traffic(tab = "areas", areaTab = "fares"),
            )
            clean == "/admin/areas" -> NotifDestination.Native(
                Routes.traffic(tab = "areas", areaTab = "areas"),
            )
            clean == "/admin/groups" -> NotifDestination.Native(Routes.adminSettings(tab = "groups"))
            clean == "/admin/settings" -> when (params["tab"]) {
                "fares" -> NotifDestination.Native(Routes.traffic(tab = "areas", areaTab = "fares"))
                "photos" -> NotifDestination.Native(Routes.traffic(tab = "areas", areaTab = "photos"))
                "org", "groups" -> NotifDestination.Native(Routes.adminSettings(tab = "groups"))
                "alerts" -> NotifDestination.Native(Routes.adminSettings(tab = "alerts"))
                "rates", "system" -> NotifDestination.Native(Routes.adminSettings(tab = "system"))
                else -> NotifDestination.Native(Routes.adminSettings(tab = null))
            }
            else -> NotifDestination.Web(raw)
        }
    }

    private val settlementWebRe = Regex("^/settlements(?:/\\d+)?$")

    fun resolvePublic(link: String?): AppRoute? {
        val raw = link?.trim() ?: return null
        val clean = Routes.sanitizeCleanPath(raw) ?: return null
        inviteTokenRe.find(clean)?.let {
            return AppRoute.Invite(decodeQueryValue(it.groupValues[1], plusAsSpace = false))
        }
        resetPasskeyTokenRe.find(clean)?.let {
            return AppRoute.ResetPasskey(decodeQueryValue(it.groupValues[1], plusAsSpace = false))
        }
        if (clean == "/reset-passkey") {
            val fragmentToken = raw.substringAfter('#', "").trim().takeIf { it.isNotEmpty() }
            val queryPart = raw.substringBefore('#').substringAfter('?', "")
            val queryToken = if (queryPart.isBlank()) {
                null
            } else {
                queryPart.split('&').firstNotNullOfOrNull { kv ->
                    val idx = kv.indexOf('=')
                    if (idx > 0 && kv.substring(0, idx) == "token") {
                        decodeQueryValue(kv.substring(idx + 1)).trim().takeIf { it.isNotEmpty() }
                    } else {
                        null
                    }
                }
            }
            val token = fragmentToken ?: queryToken
            if (!token.isNullOrBlank()) {
                return AppRoute.ResetPasskey(token)
            }
        }
        visitTokenRe.find(clean)?.let {
            return AppRoute.Visit(decodeQueryValue(it.groupValues[1], plusAsSpace = false))
        }
        careTokenRe.find(clean)?.let {
            return AppRoute.CarePass(decodeQueryValue(it.groupValues[1], plusAsSpace = false))
        }
        return when (clean) {
            "/terms" -> AppRoute.TermsPublic
            "/licences", "/licenses" -> AppRoute.Licenses
            else -> null
        }
    }

    /**
     * Resolves a notification link in the context of [me], routing members smoothly to native
     * Costs/Frequent riders where possible and suppressing unpermitted admin/web redirects.
     */
    fun resolveFor(link: String?, me: org.pjstatecm.graceride.data.api.Me): NotifDestination =
        when (val dest = resolve(link)) {
            is NotifDestination.Native -> {
                val cleanRoute = dest.route.substringBefore('?')
                if ((cleanRoute == Routes.SETTLEMENTS || cleanRoute.startsWith("settlement/")) &&
                    !Routes.canManageSettlements(me) && me.can("costs")
                ) {
                    NotifDestination.Native(Routes.COSTS)
                } else if (Routes.isLegacyRoutePermitted(dest.route, me)) {
                    dest
                } else {
                    NotifDestination.None
                }
            }
            is NotifDestination.Web -> {
                val clean = dest.path.substringBefore('?').substringBefore('#').trimEnd('/')
                when {
                    settlementWebRe.matches(clean) && !Routes.canManageSettlements(me) && me.can("costs") ->
                        NotifDestination.Native(Routes.COSTS)
                    Routes.isWebPathPermitted(dest.path, me) -> dest
                    else -> NotifDestination.None
                }
            }
            NotifDestination.None -> NotifDestination.None
        }

    private fun decodeQueryValue(raw: String, plusAsSpace: Boolean = true): String {
        val source = if (plusAsSpace && '+' in raw) raw.replace('+', ' ') else raw
        if ('%' !in source) return source
        val out = ArrayList<Byte>(source.length)
        var i = 0
        while (i < source.length) {
            val ch = source[i]
            if (ch == '%' && i + 2 < source.length) {
                val hi = source[i + 1].digitToIntOrNull(16)
                val lo = source[i + 2].digitToIntOrNull(16)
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
}

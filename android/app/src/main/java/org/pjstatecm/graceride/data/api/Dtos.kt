package org.pjstatecm.graceride.data.api

import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

object NullableNonBlankStringSerializer : KSerializer<String?> {
    override val descriptor: SerialDescriptor =
        PrimitiveSerialDescriptor("NullableNonBlankString", PrimitiveKind.STRING)

    override fun deserialize(decoder: Decoder): String? {
        val jsonDecoder = decoder as? JsonDecoder
        if (jsonDecoder != null) {
            return when (val el = jsonDecoder.decodeJsonElement()) {
                is JsonNull -> null
                is JsonPrimitive -> el.contentOrNull?.takeIf { it.isNotBlank() }
                else -> null
            }
        }
        return decoder.decodeString().takeIf { it.isNotBlank() }
    }

    override fun serialize(encoder: Encoder, value: String?) {
        val jsonEncoder = encoder as? JsonEncoder
        if (jsonEncoder != null) {
            jsonEncoder.encodeJsonElement(if (value == null) JsonNull else JsonPrimitive(value))
        } else if (value != null) {
            encoder.encodeString(value)
        }
    }
}

@Serializable
data class OkResponse(val ok: Boolean = true)

@Serializable
data class GroupRef(val id: Long, val name: String = "")

@Serializable
data class Me(
    val id: Long,
    val name: String,
    val email: String,
    val phone: String = "",
    val roles: List<String> = emptyList(),
    val permissions: List<String> = emptyList(),
    val status: String = "active",
    val lang: String = "zh",
    @SerialName("terms_accepted") val termsAccepted: Boolean = true,
    @SerialName("mfa_ok") val mfaOk: Boolean = false,
    @SerialName("totp_enabled") val totpEnabled: Boolean = false,
    @SerialName("has_password") val hasPassword: Boolean = false,
    @SerialName("passkey_count") val passkeyCount: Int = 0,
    @SerialName("biometric_count") val biometricCount: Int = 0,
    @SerialName("auto_lock_mins") val autoLockMins: Int = 0,
    @SerialName("session_timeout_mins") val sessionTimeoutMins: Int = 0,
    val locked: Boolean = false,
    val privileged: Boolean = false,
    val unread: Int = 0,
    val groups: List<GroupRef> = emptyList(),
    @SerialName("dev_mode") val devMode: Boolean = false,
    @SerialName("push_opt_in") val pushOptIn: Boolean = true,
) {
    fun can(page: String, act: String = "view"): Boolean = permissions.contains("$page.$act")
}

@Serializable
data class DevUser(val name: String, val email: String, val roles: String = "")

@Serializable
data class TurnstileConfigDto(
    val enabled: Boolean = false,
    @SerialName("site_key") val siteKey: String? = null,
)

@Serializable
data class RecoveryRequestIn(
    val email: String,
    val reason: String = "",
    val turnstile_token: String? = null,
)

@Serializable
data class PasskeyStartReq(val email: String, val turnstile_token: String? = null)

@Serializable
data class PasswordLoginReq(
    val email: String,
    val password: String,
    val code: String? = null,
    val turnstile_token: String? = null,
)

@Serializable
data class PasskeyStart(val challenge_id: String, val options: JsonObject)

@Serializable
data class PasskeyFinishReq(
    val challenge_id: String,
    val credential: JsonElement,
    val label: String? = null,
)

@Serializable
data class BiometricEnrollment(
    val id: Long,
    val credentialId: String,
    val userId: Long,
    val email: String,
    val userName: String,
    val label: String = "",
    val enrolledAtMs: Long = 0L,
)

@Serializable
data class BiometricChallengeRes(val challenge_id: String, val challenge: String)

@Serializable
data class BiometricRegisterFinishReq(
    val challenge_id: String,
    val public_key: String,
    val signature: String,
    val label: String? = null,
    val attestation_chain: List<String>? = null,
)

@Serializable
data class BiometricRegisterFinishRes(
    val ok: Boolean = true,
    val id: Long = 0L,
    val credential_id: String = "",
    val label: String = "",
)

@Serializable
data class BiometricLoginStartReq(val credential_id: String, val turnstile_token: String? = null)

@Serializable
data class BiometricReauthStartReq(val credential_id: String)

@Serializable
data class BiometricFinishReq(
    val challenge_id: String,
    val credential_id: String,
    val signature: String,
)

@Serializable
data class UnlockReq(
    val totp_code: String? = null,
    val backup_code: String? = null,
    val dev_unlock: Boolean? = null,
)

@Serializable
data class TermsReq(val accepted: Boolean)

@Serializable
data class GoogleConfigDto(val enabled: Boolean = false)

@Serializable
data class GoogleStartReq(
    val purpose: String = "login",
    val email: String? = null,
    val client: String? = null,
    val redirect: String? = null,
    val turnstile_token: String? = null,
)

@Serializable
data class GoogleStartResp(
    val url: String = "",
    @SerialName("native_verifier") val nativeVerifier: String? = null,
)

@Serializable
data class GoogleNativeExchangeReq(
    val exchange: String,
    val native_verifier: String,
)

@Serializable
data class GoogleNativeExchangeResp(
    val ok: Boolean = true,
    @SerialName("mfa_required") val mfaRequired: Boolean = false,
    @SerialName("challenge_id") val challengeId: String? = null,
    val linked: Boolean = false,
    @SerialName("google_email") val googleEmail: String? = null,
    val mode: String? = null,
)

@Serializable
data class GoogleTotpCompleteReq(
    val code: String,
    val challenge_id: String? = null,
)

@Serializable
data class PasswordResetStatusDto(
    val valid: Boolean = false,
    val email: String? = null,
)

@Serializable
data class PasswordResetCompleteReq(
    val new_password: String,
    val turnstile_token: String? = null,
)

@Serializable
data class LogoutReq(
    val push_endpoint: String? = null,
    val mobile_token: String? = null,
)

@Serializable
data class Area(
    val id: Long,
    val name: String,
    val active: Boolean = true,
)

@Serializable
data class RideArea(val id: Long, val name: String = "")

@Serializable
data class RideEvent(
    val id: Long? = null,
    val title: String? = null,
)

@Serializable
data class RidePassenger(val id: Long, val name: String, val phone: String? = null)

@Serializable
data class RideViewer(
    @SerialName("is_passenger") val isPassenger: Boolean = false,
    @SerialName("is_driver") val isDriver: Boolean = false,
    @SerialName("is_staff") val isStaff: Boolean = false,
)

@Serializable
data class Ride(
    val id: Long,
    val status: String,
    @SerialName("pickup_at") val pickupAt: String,
    val area: RideArea,
    val destination: String = "",
    val event: RideEvent? = null,
    @SerialName("readiness_status") val readinessStatus: String = "unconfirmed",
    @SerialName("arrived_at_gate_at") val arrivedAtGateAt: String? = null,
    @SerialName("picked_up_at") val pickedUpAt: String? = null,
    val passenger: RidePassenger,
    val viewer: RideViewer = RideViewer(),
)

@Serializable
data class ReadinessReq(val status: String, val notes: String? = null)

@Serializable
data class EventItem(
    val id: Long,
    val title: String,
    @SerialName("starts_at") val startsAt: String,
    val location: String = "",
)

@Serializable
data class NotificationItem(
    val id: Long,
    val title: String,
    val body: String = "",
    @Serializable(with = NullableNonBlankStringSerializer::class) val link: String? = null,
    val read: Boolean = false,
    @SerialName("created_at") val createdAt: String = "",
    val category: String = "general",
    @SerialName("event_type") val eventType: String = "general",
    val priority: String = "normal",
    @SerialName("entity_type") val entityType: String = "",
    @SerialName("entity_id") val entityId: Long? = null,
)

@Serializable
data class NotificationPageDto(
    val items: List<NotificationItem> = emptyList(),
    @SerialName("next_before") val nextBefore: Long? = null,
    val unread: Int = 0,
)

@Serializable
data class NotificationActionResp(
    val ok: Boolean = true,
    val unread: Int = 0,
)

@Serializable
data class ReadAllReq(val category: String? = null)

@Serializable
data class ReadPathReq(val path: String)

@Serializable
data class ReadPathResp(
    val ok: Boolean = true,
    val changed: Boolean = false,
    val unread: Int = 0,
)

@Serializable
data class NotificationPrefsDto(
    @SerialName("push_opt_in") val pushOptIn: Boolean = true,
    @SerialName("muted_categories") val mutedCategories: List<String> = emptyList(),
    @SerialName("quiet_hours_start") val quietHoursStart: String = "",
    @SerialName("quiet_hours_end") val quietHoursEnd: String = "",
    @SerialName("hide_lock_details") val hideLockDetails: Boolean = false,
)

@Serializable
data class MobilePushTokenReq(
    val platform: String = "android",
    val provider: String = "unifiedpush",
    val token: String,
    val device_label: String = "",
)

@Serializable
data class MobilePushTokenDel(val token: String)

@Serializable
data class PostMessageReq(val body: String)

@Serializable
data class PostMessageRes(val ok: Boolean = true, val id: Long = 0)

@Serializable
data class RouteOriginDto(
    val lat: Double,
    val lng: Double,
    val heading: Double? = null,
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class RouteStopDto(
    @SerialName("ride_id") val rideId: Long,
    val passenger: String = "",
    val address: String = "",
    @SerialName("pickup_at") val pickupAt: String = "",
    val seats: Long = 1,
    val started: Boolean = false,
    val lat: Double? = null,
    val lng: Double? = null,
    val location: String? = null,
)

@Serializable
data class RouteDestinationDto(
    val name: String = "",
    val lat: Double? = null,
    val lng: Double? = null,
    val approx: Boolean = false,
)

@Serializable
data class TripRouteDto(
    @SerialName("trip_id") val tripId: Long,
    val live: Boolean = false,
    val origin: RouteOriginDto? = null,
    val stops: List<RouteStopDto> = emptyList(),
    val onboard: Long = 0,
    val destination: RouteDestinationDto = RouteDestinationDto(),
)

@Serializable
data class DriverRouteResp(val route: TripRouteDto? = null)

@Serializable
data class DriverLocationReq(val lat: Double, val lng: Double, val heading: Double? = null)

@Serializable
data class LocationShareResp(val ok: Boolean = true, val sharing: Boolean = false)

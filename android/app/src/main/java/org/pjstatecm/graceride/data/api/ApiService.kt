package org.pjstatecm.graceride.data.api

import retrofit2.http.Body
import retrofit2.http.GET
import retrofit2.http.Header
import retrofit2.http.HTTP
import retrofit2.http.POST
import retrofit2.http.Path
import retrofit2.http.Query

/**
 * Slim Retrofit surface for the thin native shell and background OS services (auth/biometric/passkey,
 * push registration, SSE notification sync, foreground driver GPS, and home-screen widget data).
 */
interface ApiService {

    // ---- auth & session ----
    @GET("api/auth/me") suspend fun me(): Me
    @GET("api/auth/dev-users") suspend fun devUsers(): List<DevUser>
    @POST("api/auth/dev-login") suspend fun devLogin(@Body body: Map<String, String>): OkResponse
    @POST("api/auth/logout") suspend fun logout(@Body body: LogoutReq = LogoutReq()): OkResponse
    @POST("api/auth/logout-all") suspend fun logoutAll(): OkResponse
    @POST("api/auth/unlock") suspend fun unlock(@Body body: UnlockReq): OkResponse
    @POST("api/auth/terms") suspend fun acceptTerms(@Body body: TermsReq): OkResponse
    @POST("api/auth/recovery-request") suspend fun recoveryRequest(@Body body: RecoveryRequestIn): OkResponse
    @GET("api/auth/password-reset/status") suspend fun passwordResetStatus(): PasswordResetStatusDto
    @POST("api/auth/password-reset/complete") suspend fun passwordResetComplete(@Body body: PasswordResetCompleteReq): OkResponse
    @GET("api/auth/turnstile") suspend fun turnstileConfig(): TurnstileConfigDto
    @POST("api/auth/login") suspend fun passwordLogin(@Body body: PasswordLoginReq): OkResponse
    @GET("api/auth/google/config") suspend fun googleConfig(): GoogleConfigDto
    @POST("api/auth/google/start") suspend fun googleStart(@Body body: GoogleStartReq): GoogleStartResp
    @POST("api/auth/google/native/exchange") suspend fun googleNativeExchange(@Body body: GoogleNativeExchangeReq): GoogleNativeExchangeResp
    @POST("api/auth/google/totp/complete") suspend fun googleTotpComplete(@Body body: GoogleTotpCompleteReq): OkResponse
    @POST("api/auth/passkey/login/start") suspend fun passkeyLoginStart(@Body body: PasskeyStartReq): PasskeyStart
    @POST("api/auth/passkey/login/finish") suspend fun passkeyLoginFinish(@Body body: PasskeyFinishReq): OkResponse
    @POST("api/auth/passkey/reauth/start") suspend fun passkeyReauthStart(): PasskeyStart
    @POST("api/auth/passkey/reauth/finish") suspend fun passkeyReauthFinish(@Body body: PasskeyFinishReq): OkResponse
    @POST("api/auth/biometric/register/start") suspend fun biometricRegisterStart(): BiometricChallengeRes
    @POST("api/auth/biometric/register/finish") suspend fun biometricRegisterFinish(@Body body: BiometricRegisterFinishReq): BiometricRegisterFinishRes
    @POST("api/auth/biometric/login/start") suspend fun biometricLoginStart(@Body body: BiometricLoginStartReq): BiometricChallengeRes
    @POST("api/auth/biometric/login/finish") suspend fun biometricLoginFinish(@Body body: BiometricFinishReq): OkResponse
    @POST("api/auth/biometric/reauth/start") suspend fun biometricReauthStart(@Body body: BiometricReauthStartReq): BiometricChallengeRes
    @POST("api/auth/biometric/reauth/finish") suspend fun biometricReauthFinish(@Body body: BiometricFinishReq): OkResponse

    // ---- notifications & push ----
    @GET("api/notifications") suspend fun notificationsPage(
        @Query("before") before: Long? = null,
        @Query("limit") limit: Int = 30,
        @Query("unread_only") unreadOnly: Boolean? = null,
        @Query("category") category: String? = null,
        @Header("X-Passive-Poll") passivePoll: String? = null,
    ): NotificationPageDto
    @POST("api/notifications/read-all") suspend fun readAllNotifications(@Body body: ReadAllReq = ReadAllReq()): NotificationActionResp
    @POST("api/notifications/read-path") suspend fun readPath(@Body body: ReadPathReq): ReadPathResp
    @POST("api/notifications/{id}/read") suspend fun readNotification(@Path("id") id: Long): NotificationActionResp
    @GET("api/notifications/preferences") suspend fun notificationPrefs(
        @Header("X-Passive-Poll") passivePoll: String? = null,
    ): NotificationPrefsDto
    @POST("api/push/mobile-token") suspend fun registerMobileToken(@Body body: MobilePushTokenReq): OkResponse
    @HTTP(method = "DELETE", path = "api/push/mobile-token", hasBody = true)
    suspend fun unregisterMobileToken(@Body body: MobilePushTokenDel): OkResponse

    // ---- background rides / events / live GPS ----
    @GET("api/rides") suspend fun myRides(
        @Query("scope") scope: String? = null,
        @Header("X-Passive-Poll") passivePoll: String? = null,
    ): List<Ride>
    @GET("api/rides/{id}") suspend fun ride(@Path("id") id: Long): Ride
    @POST("api/rides/{id}/readiness") suspend fun readiness(@Path("id") id: Long, @Body body: ReadinessReq): OkResponse
    @POST("api/rides/{id}/arrived-gate") suspend fun arrivedGate(@Path("id") id: Long): OkResponse
    @GET("api/driver/route") suspend fun driverRoute(): DriverRouteResp
    @POST("api/driver/location") suspend fun postDriverLocation(@Body body: DriverLocationReq): LocationShareResp
    @POST("api/rides/{id}/messages") suspend fun postRideMessage(@Path("id") id: Long, @Body body: PostMessageReq): PostMessageRes
    @HTTP(method = "DELETE", path = "api/driver/location") suspend fun stopDriverLocation(): OkResponse
    @GET("api/events") suspend fun events(
        @Query("scope") scope: String? = null,
        @Header("X-Passive-Poll") passivePoll: String? = null,
    ): List<EventItem>
}

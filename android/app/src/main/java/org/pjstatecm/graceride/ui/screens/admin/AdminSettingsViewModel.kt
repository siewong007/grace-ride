package org.pjstatecm.graceride.ui.screens.admin

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.data.api.AdminCodeGroupDto
import org.pjstatecm.graceride.data.api.AdminCodeItemDto
import org.pjstatecm.graceride.data.api.AdminCreateCodeItemReq
import org.pjstatecm.graceride.data.api.AdminFeatureFlagDto
import org.pjstatecm.graceride.data.api.AdminUpdateCodeItemReq
import org.pjstatecm.graceride.data.api.AdminUserDto
import org.pjstatecm.graceride.data.api.AlertSettingsDto
import org.pjstatecm.graceride.data.api.GroupDto
import org.pjstatecm.graceride.data.api.SystemSettingsDto
import org.pjstatecm.graceride.data.api.TestWebhookRespDto
import org.pjstatecm.graceride.data.api.UpdateAlertSettingsReq
import org.pjstatecm.graceride.data.api.UpdateSystemSettingsReq
import org.pjstatecm.graceride.di.AppContainer

data class AdminSettingsUiState(
    val tab: String = "system",
    val loading: Boolean = true,
    val busy: Boolean = false,
    val error: String? = null,
    val message: String? = null,

    // System tab
    val systemSettings: SystemSettingsDto? = null,
    val auditDaysText: String = "",
    val chatDaysText: String = "",
    val maxDriversText: String = "",
    val sessionTimeoutText: String = "",
    val inactiveAccountDaysText: String = "0",
    val rideHistoryDaysText: String = "0",
    val seasonalTheme: String = "normal",

    // Alerts tab
    val alertSettings: AlertSettingsDto? = null,
    val tgTokenInput: String = "",
    val tgUsernameInput: String = "",
    val clearTgToken: Boolean = false,
    val webhookUrlInput: String = "",
    val clearWebhookUrl: Boolean = false,
    val webhookSecretInput: String = "",
    val clearWebhookSecret: Boolean = false,
    val mobileWebhookUrlInput: String = "",
    val clearMobileWebhookUrl: Boolean = false,
    val fcmJsonInput: String = "",
    val clearFcmJson: Boolean = false,
    val apnsKeyP8Input: String = "",
    val apnsKeyIdInput: String = "",
    val apnsTeamIdInput: String = "",
    val apnsBundleIdInput: String = "",
    val apnsSandboxInput: Boolean = false,
    val clearApns: Boolean = false,
    val vapidPubInput: String = "",
    val vapidPrivInput: String = "",
    val rotateVapidKeys: Boolean = false,
    val testingWebhook: Boolean = false,
    val lastWebhookTest: TestWebhookRespDto? = null,

    // Groups tab
    val groups: List<GroupDto> = emptyList(),
    val activeUsers: List<AdminUserDto> = emptyList(),
    val editingGroupMembersIds: Set<Long> = emptySet(),
    val groupMembersTarget: GroupDto? = null,
    val groupMembersLoading: Boolean = false,

    // Codes & Flags tab
    val codeGroups: List<AdminCodeGroupDto> = emptyList(),
    val codeItems: Map<String, List<AdminCodeItemDto>> = emptyMap(),
    val featureFlags: List<AdminFeatureFlagDto> = emptyList(),
)

class AdminSettingsViewModel(
    private val container: AppContainer,
    initialTab: String? = null,
) : ViewModel() {

    private val _state = MutableStateFlow(
        AdminSettingsUiState(tab = resolveInitialTab(initialTab, container.auth.me)),
    )
    val state: StateFlow<AdminSettingsUiState> = _state.asStateFlow()

    init {
        refresh()
    }

    fun setTab(tab: String) {
        _state.update { it.copy(tab = tab, error = null) }
    }

    fun refresh() {
        val me = container.auth.me
        viewModelScope.launch {
            _state.update { it.copy(loading = true, error = null) }
            coroutineScope {
                val sysDef = if (me?.can("admin_settings") == true) async { container.admin.systemSettings() } else null
                val alertDef = if (me?.can("admin_settings") == true) async { container.admin.alertSettings() } else null
                val grpDef = if (me?.can("admin_groups") == true) async { container.admin.groups() } else null
                val codesDef = if (me?.can("admin_settings") == true) async { container.admin.adminCodes() } else null
                val flagsDef = if (me?.can("admin_settings") == true) async { container.admin.adminFeatures() } else null

                val sys = sysDef?.await()?.getOrNull()
                val alerts = alertDef?.await()?.getOrNull()
                val groups = grpDef?.await()?.getOrNull()
                val codes = codesDef?.await()?.getOrNull()
                val flags = flagsDef?.await()?.getOrNull()

                _state.update { cur ->
                    cur.copy(
                        loading = false,
                        systemSettings = sys ?: cur.systemSettings,
                        auditDaysText = sys?.auditRetentionDays?.toString() ?: cur.auditDaysText,
                        chatDaysText = sys?.chatRetentionDays?.toString() ?: cur.chatDaysText,
                        maxDriversText = sys?.maxLiveDrivers?.toString() ?: cur.maxDriversText,
                        sessionTimeoutText = sys?.sessionTimeoutMins?.toString() ?: cur.sessionTimeoutText,
                        inactiveAccountDaysText = sys?.inactiveAccountRetentionDays?.toString() ?: cur.inactiveAccountDaysText,
                        rideHistoryDaysText = sys?.rideHistoryRetentionDays?.toString() ?: cur.rideHistoryDaysText,
                        seasonalTheme = sys?.seasonalTheme ?: container.serverSeasonalTheme.value,
                        alertSettings = alerts ?: cur.alertSettings,
                        tgUsernameInput = alerts?.telegramBotUsername ?: cur.tgUsernameInput,
                        vapidPubInput = alerts?.vapidPublicKey ?: cur.vapidPubInput,
                        apnsKeyIdInput = alerts?.apnsKeyId ?: cur.apnsKeyIdInput,
                        apnsTeamIdInput = alerts?.apnsTeamId ?: cur.apnsTeamIdInput,
                        apnsBundleIdInput = alerts?.apnsBundleId ?: cur.apnsBundleIdInput,
                        apnsSandboxInput = alerts?.apnsUseSandbox ?: cur.apnsSandboxInput,
                        groups = groups ?: cur.groups,
                        codeGroups = codes?.groups ?: cur.codeGroups,
                        codeItems = codes?.items ?: cur.codeItems,
                        featureFlags = flags?.flags ?: cur.featureFlags,
                    )
                }
            }
        }
    }

    fun setAuditDays(v: String) = _state.update { it.copy(auditDaysText = v) }
    fun setChatDays(v: String) = _state.update { it.copy(chatDaysText = v) }
    fun setMaxDrivers(v: String) = _state.update { it.copy(maxDriversText = v) }
    fun setSessionTimeout(v: String) = _state.update { it.copy(sessionTimeoutText = v) }
    fun setInactiveAccountDays(v: String) = _state.update { it.copy(inactiveAccountDaysText = v) }
    fun setRideHistoryDays(v: String) = _state.update { it.copy(rideHistoryDaysText = v) }

    fun updateSeasonalTheme(themeKey: String, savedMsg: String) {
        val cur = _state.value
        if (cur.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.updateSeasonalTheme(themeKey)
                .onSuccess {
                    container.setServerSeasonalTheme(themeKey)
                    _state.update { it.copy(busy = false, seasonalTheme = themeKey, message = savedMsg) }
                }
                .onFailure { err ->
                    _state.update { it.copy(busy = false, error = err.message) }
                }
        }
    }

    fun saveSystemSettings(savedMsg: String) {
        val cur = _state.value
        val audit = cur.auditDaysText.trim().toIntOrNull() ?: return
        val chat = cur.chatDaysText.trim().toIntOrNull() ?: return
        val drivers = cur.maxDriversText.trim().toIntOrNull() ?: return
        val timeout = cur.sessionTimeoutText.trim().toIntOrNull() ?: return
        val inactiveDays = cur.inactiveAccountDaysText.trim().toIntOrNull() ?: return
        val rideHistDays = cur.rideHistoryDaysText.trim().toIntOrNull() ?: return
        if (audit !in 30..3650 || chat !in 7..3650 || drivers !in 1..100 || timeout !in 0..1440) return
        if ((inactiveDays != 0 && inactiveDays !in 90..3650) || (rideHistDays != 0 && rideHistDays !in 90..3650)) return
        if (cur.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.updateSystemSettings(
                UpdateSystemSettingsReq(
                    auditRetentionDays = audit,
                    chatRetentionDays = chat,
                    maxLiveDrivers = drivers,
                    sessionTimeoutMins = timeout,
                    inactiveAccountRetentionDays = inactiveDays,
                    rideHistoryRetentionDays = rideHistDays,
                ),
            ).onSuccess {
                _state.update { it.copy(busy = false, message = savedMsg) }
                refresh()
            }.onFailure { err ->
                _state.update { it.copy(busy = false, error = err.message) }
            }
        }
    }

    fun setTgToken(v: String) = _state.update { it.copy(tgTokenInput = v, clearTgToken = false) }
    fun setClearTgToken(v: Boolean) = _state.update { it.copy(clearTgToken = v, tgTokenInput = if (v) "" else it.tgTokenInput) }
    fun setTgUsername(v: String) = _state.update { it.copy(tgUsernameInput = v) }
    fun setWebhookUrl(v: String) = _state.update { it.copy(webhookUrlInput = v, clearWebhookUrl = false) }
    fun setClearWebhookUrl(v: Boolean) = _state.update { it.copy(clearWebhookUrl = v, webhookUrlInput = if (v) "" else it.webhookUrlInput) }
    fun setWebhookSecret(v: String) = _state.update { it.copy(webhookSecretInput = v, clearWebhookSecret = false) }
    fun setClearWebhookSecret(v: Boolean) = _state.update { it.copy(clearWebhookSecret = v, webhookSecretInput = if (v) "" else it.webhookSecretInput) }
    fun setMobileWebhookUrl(v: String) = _state.update { it.copy(mobileWebhookUrlInput = v, clearMobileWebhookUrl = false) }
    fun setClearMobileWebhookUrl(v: Boolean) = _state.update { it.copy(clearMobileWebhookUrl = v, mobileWebhookUrlInput = if (v) "" else it.mobileWebhookUrlInput) }
    fun setFcmJson(v: String) = _state.update { it.copy(fcmJsonInput = v, clearFcmJson = false) }
    fun setClearFcmJson(v: Boolean) = _state.update { it.copy(clearFcmJson = v, fcmJsonInput = if (v) "" else it.fcmJsonInput) }
    fun setApnsKeyP8(v: String) = _state.update { it.copy(apnsKeyP8Input = v, clearApns = false) }
    fun setApnsKeyId(v: String) = _state.update { it.copy(apnsKeyIdInput = v, clearApns = false) }
    fun setApnsTeamId(v: String) = _state.update { it.copy(apnsTeamIdInput = v, clearApns = false) }
    fun setApnsBundleId(v: String) = _state.update { it.copy(apnsBundleIdInput = v, clearApns = false) }
    fun setApnsSandbox(v: Boolean) = _state.update { it.copy(apnsSandboxInput = v, clearApns = false) }
    fun setClearApns(v: Boolean) = _state.update { it.copy(clearApns = v, apnsKeyP8Input = if (v) "" else it.apnsKeyP8Input) }
    fun setVapidPub(v: String) = _state.update { it.copy(vapidPubInput = v) }
    fun setVapidPriv(v: String) = _state.update { it.copy(vapidPrivInput = v) }
    fun setRotateVapidKeys(v: Boolean) = _state.update { it.copy(rotateVapidKeys = v) }

    fun saveAlertSettings(savedMsg: String) {
        val cur = _state.value
        if (cur.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            val req = UpdateAlertSettingsReq(
                telegramBotToken = cur.tgTokenInput.trim().takeIf { it.isNotEmpty() },
                clearTelegramBotToken = cur.clearTgToken.takeIf { it },
                telegramBotUsername = cur.tgUsernameInput.trim().takeIf { it != (cur.alertSettings?.telegramBotUsername ?: "") },
                alertWebhookUrl = cur.webhookUrlInput.trim().takeIf { it.isNotEmpty() },
                clearAlertWebhookUrl = cur.clearWebhookUrl.takeIf { it },
                alertWebhookSecret = cur.webhookSecretInput.trim().takeIf { it.isNotEmpty() },
                clearAlertWebhookSecret = cur.clearWebhookSecret.takeIf { it },
                mobilePushWebhookUrl = cur.mobileWebhookUrlInput.trim().takeIf { it.isNotEmpty() },
                clearMobilePushWebhookUrl = cur.clearMobileWebhookUrl.takeIf { it },
                fcmServiceAccountJson = cur.fcmJsonInput.trim().takeIf { it.isNotEmpty() },
                clearFcmServiceAccountJson = cur.clearFcmJson.takeIf { it },
                apnsKeyP8 = cur.apnsKeyP8Input.trim().takeIf { it.isNotEmpty() },
                apnsKeyId = cur.apnsKeyIdInput.trim().takeIf { it != (cur.alertSettings?.apnsKeyId ?: "") },
                apnsTeamId = cur.apnsTeamIdInput.trim().takeIf { it != (cur.alertSettings?.apnsTeamId ?: "") },
                apnsBundleId = cur.apnsBundleIdInput.trim().takeIf { it != (cur.alertSettings?.apnsBundleId ?: "") },
                apnsUseSandbox = cur.apnsSandboxInput.takeIf { it != (cur.alertSettings?.apnsUseSandbox ?: false) },
                clearApns = cur.clearApns.takeIf { it },
                vapidPublicKey = cur.vapidPubInput.trim().takeIf { it.isNotEmpty() && !cur.rotateVapidKeys },
                vapidPrivateKey = cur.vapidPrivInput.trim().takeIf { it.isNotEmpty() && !cur.rotateVapidKeys },
                rotateVapidKeys = cur.rotateVapidKeys.takeIf { it },
            )
            container.admin.updateAlertSettings(req)
                .onSuccess {
                    _state.update {
                        it.copy(
                            busy = false,
                            tgTokenInput = "",
                            clearTgToken = false,
                            webhookUrlInput = "",
                            clearWebhookUrl = false,
                            webhookSecretInput = "",
                            clearWebhookSecret = false,
                            mobileWebhookUrlInput = "",
                            clearMobileWebhookUrl = false,
                            fcmJsonInput = "",
                            clearFcmJson = false,
                            apnsKeyP8Input = "",
                            clearApns = false,
                            vapidPrivInput = "",
                            rotateVapidKeys = false,
                            message = savedMsg,
                        )
                    }
                    refresh()
                }
                .onFailure { err ->
                    _state.update { it.copy(busy = false, error = err.message) }
                }
        }
    }

    fun testWebhook() {
        if (_state.value.testingWebhook) return
        _state.update { it.copy(testingWebhook = true, lastWebhookTest = null, error = null) }
        viewModelScope.launch {
            container.admin.testAlertWebhook()
                .onSuccess { resp -> _state.update { it.copy(testingWebhook = false, lastWebhookTest = resp) } }
                .onFailure { err -> _state.update { it.copy(testingWebhook = false, error = err.message) } }
        }
    }

    fun createGroup(name: String, description: String, parentId: Long?, addedMsg: String) {
        if (_state.value.busy || name.isBlank()) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.createGroup(name.trim(), description.trim(), parentId)
                .onSuccess {
                    _state.update { it.copy(busy = false, message = addedMsg) }
                    refresh()
                }
                .onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    fun updateGroup(id: Long, name: String, description: String, parentId: Long?, savedMsg: String) {
        if (_state.value.busy || name.isBlank()) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.updateGroup(id, name.trim(), description.trim(), parentId)
                .onSuccess {
                    _state.update { it.copy(busy = false, message = savedMsg) }
                    refresh()
                }
                .onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    fun deleteGroup(id: Long, deletedMsg: String) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.deleteGroup(id)
                .onSuccess {
                    _state.update { it.copy(busy = false, message = deletedMsg) }
                    refresh()
                }
                .onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    fun openGroupMembers(group: GroupDto) {
        _state.update { it.copy(groupMembersTarget = group, groupMembersLoading = true, error = null) }
        viewModelScope.launch {
            coroutineScope {
                val membersDef = async { container.admin.groupMembers(group.id) }
                val usersDef = if (_state.value.activeUsers.isEmpty()) {
                    async {
                        val collected = mutableListOf<AdminUserDto>()
                        var page = 1
                        var fetchErr: Throwable? = null
                        while (page <= 20) {
                            val res = container.admin.users(status = "active", page = page, limit = 100)
                            val body = res.getOrElse { err ->
                                fetchErr = err
                                break
                            }
                            collected.addAll(body.items)
                            if (page >= body.totalPages || body.items.isEmpty()) break
                            page++
                        }
                        if (collected.isEmpty() && fetchErr != null) Result.failure(fetchErr!!)
                        else Result.success(collected.toList())
                    }
                } else null
                val membersRes = membersDef.await()
                val usersRes = usersDef?.await()
                membersRes.onFailure { err ->
                    _state.update {
                        it.copy(
                            groupMembersTarget = null,
                            groupMembersLoading = false,
                            error = err.message,
                        )
                    }
                    return@coroutineScope
                }
                val members = membersRes.getOrDefault(emptyList())
                val users = usersRes?.getOrNull() ?: _state.value.activeUsers
                _state.update {
                    it.copy(
                        groupMembersLoading = false,
                        editingGroupMembersIds = members.map { m -> m.id }.toSet(),
                        activeUsers = users,
                    )
                }
            }
        }
    }

    fun toggleGroupMember(userId: Long) {
        _state.update { cur ->
            val next = cur.editingGroupMembersIds.toMutableSet()
            if (!next.add(userId)) next.remove(userId)
            cur.copy(editingGroupMembersIds = next)
        }
    }

    fun setAllGroupMembers(ids: Set<Long>) {
        _state.update { cur -> cur.copy(editingGroupMembersIds = ids) }
    }

    fun closeGroupMembers() {
        _state.update { it.copy(groupMembersTarget = null, groupMembersLoading = false) }
    }

    fun saveGroupMembers(savedMsg: String) {
        val target = _state.value.groupMembersTarget ?: return
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.setGroupMembers(target.id, _state.value.editingGroupMembersIds.toList())
                .onSuccess {
                    _state.update { it.copy(busy = false, groupMembersTarget = null, message = savedMsg) }
                    refresh()
                }
                .onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    fun clearMessage() {
        _state.update { it.copy(message = null, error = null) }
    }

    fun toggleFeatureFlag(flagKey: String, enabled: Boolean, rolloutGroupIds: List<Long>? = null, savedMsg: String) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.updateAdminFeature(flagKey, enabled, rolloutGroupIds)
                .onSuccess {
                    container.refreshCodesAndFeatures()
                    _state.update { it.copy(busy = false, message = savedMsg) }
                    refresh()
                }
                .onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    fun toggleCodeActive(groupKey: String, item: AdminCodeItemDto, savedMsg: String) {
        if (_state.value.busy || item.isSystem) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.updateAdminCode(
                groupKey,
                item.code,
                AdminUpdateCodeItemReq(
                    label_en = item.labelEn,
                    label_zh = item.labelZh,
                    description_en = item.descriptionEn.takeIf { it.isNotBlank() },
                    description_zh = item.descriptionZh.takeIf { it.isNotBlank() },
                    sort_order = item.sortOrder,
                    is_active = !item.isActive,
                ),
            ).onSuccess {
                container.refreshCodesAndFeatures()
                _state.update { it.copy(busy = false, message = savedMsg) }
                refresh()
            }.onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    fun createCodeItem(groupKey: String, code: String, labelEn: String, labelZh: String, savedMsg: String) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            container.admin.createAdminCode(
                groupKey,
                AdminCreateCodeItemReq(
                    code = code.trim().lowercase(),
                    label_en = labelEn.trim(),
                    label_zh = labelZh.trim(),
                ),
            ).onSuccess {
                container.refreshCodesAndFeatures()
                _state.update { it.copy(busy = false, message = savedMsg) }
                refresh()
            }.onFailure { err -> _state.update { it.copy(busy = false, error = err.message) } }
        }
    }

    companion object {
        private fun resolveInitialTab(requested: String?, me: org.pjstatecm.graceride.data.api.Me?): String =
            when {
                requested == "alerts" && me?.can("admin_settings") == true -> "alerts"
                requested == "codes" && me?.can("admin_settings") == true -> "codes"
                requested == "groups" && me?.can("admin_groups") == true -> "groups"
                me?.can("admin_settings") == true -> "system"
                me?.can("admin_groups") == true -> "groups"
                else -> "system"
            }

        fun factory(container: AppContainer, initialTab: String?): ViewModelProvider.Factory = viewModelFactory {
            initializer { AdminSettingsViewModel(container, initialTab) }
        }
    }
}

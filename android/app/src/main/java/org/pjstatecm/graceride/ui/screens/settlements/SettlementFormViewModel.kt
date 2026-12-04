package org.pjstatecm.graceride.ui.screens.settlements

import android.content.Context
import android.net.Uri
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.data.api.EventItem
import org.pjstatecm.graceride.data.api.SettlementInReq
import org.pjstatecm.graceride.data.api.SettlementItemInReq
import org.pjstatecm.graceride.data.api.SettlementParticipantInReq
import org.pjstatecm.graceride.data.api.runSuspendCatching
import org.pjstatecm.graceride.data.media.prepareImageUpload
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.Money

data class SettlementLineDraft(
    val key: Long,
    val label: String = "",
    val amountText: String = "",
    val receiptFileId: Long? = null,
)

data class SettlementParticipantOpt(
    val userId: Long,
    val name: String,
    val attended: Boolean = false,
    val selected: Boolean = false,
    val customAmountText: String = "",
)

data class SettlementFormUiState(
    val loading: Boolean = true,
    val uploadingQr: Boolean = false,
    val submitting: Boolean = false,
    val editingId: Long? = null,
    val existingStatus: String = "draft",
    val events: List<EventItem> = emptyList(),
    val selectedEventId: Long? = null,
    val title: String = "",
    val splitMode: String = "equal",
    val subsidyText: String = "",
    val payeeName: String = "",
    val payeeAccount: String = "",
    val payeeQrFileId: Long? = null,
    val dueDate: String = "",
    val revisionReason: String = "",
    val items: List<SettlementLineDraft> = listOf(SettlementLineDraft(key = 1L)),
    val participants: List<SettlementParticipantOpt> = emptyList(),
    val error: String? = null,
    val savedId: Long? = null,
) {
    val grossCents: Long get() = items.sumOf { Money.parseCentsStrict(it.amountText) ?: 0L }
    val subsidyCents: Long get() = Money.parseCentsStrict(subsidyText) ?: 0L
    val subsidyExceedsGross: Boolean get() = grossCents > 0L && subsidyCents > grossCents
    val netTotalCents: Long get() = (grossCents - subsidyCents).coerceAtLeast(0L)
    val selectedParticipants: List<SettlementParticipantOpt> get() = participants.filter { it.selected }
    val equalShareAmounts: List<Long> get() = Money.equalSplit(netTotalCents, selectedParticipants.size)
    val customTotalCents: Long get() = selectedParticipants.sumOf { Money.parseCentsStrict(it.customAmountText) ?: 0L }
    val customAmountsValid: Boolean
        get() = splitMode != "custom" || selectedParticipants.all { Money.parseCentsStrict(it.customAmountText) != null }
    val isCustomBalanced: Boolean
        get() = splitMode != "custom" || (customAmountsValid && netTotalCents > 0L && customTotalCents == netTotalCents)
}

class SettlementFormViewModel(
    private val container: AppContainer,
    private val initialSettlementId: Long?,
    private val initialEventId: Long?,
) : ViewModel() {
    private val _state = MutableStateFlow(SettlementFormUiState(editingId = initialSettlementId, selectedEventId = initialEventId))
    val state: StateFlow<SettlementFormUiState> = _state.asStateFlow()
    private var nextLineKey = 2L
    private var createdDraftId: Long? = initialSettlementId
    private var selectEventJob: Job? = null

    init {
        load()
    }

    fun load() {
        _state.value = _state.value.copy(loading = true, error = null)
        viewModelScope.launch {
            try {
                if (initialSettlementId != null) {
                    val (detail, signups) = coroutineScope {
                        val dDef = async { container.finance.settlementDetail(initialSettlementId) }
                        val detailRes = dDef.await()
                        val sDef = async {
                            runSuspendCatching { container.events.signups(detailRes.event.id) }.getOrDefault(emptyList())
                        }
                        detailRes to sDef.await()
                    }
                    val existingMap = detail.shares.associateBy { it.userId }
                    val signupList = signups.filter { it.status == "going" }
                    val signupUserIds = signupList.map { it.userId }.toSet()
                    val participants = if (signupList.isNotEmpty()) {
                        val fromSignups = signupList.map { su ->
                            val ex = existingMap[su.userId]
                            SettlementParticipantOpt(
                                userId = su.userId,
                                name = su.name,
                                attended = (su.attended ?: 0L) == 1L,
                                selected = ex != null,
                                customAmountText = ex?.let { Money.plainDecimal(it.amountCents) } ?: "",
                            )
                        }
                        val missingExisting = detail.shares
                            .filter { it.userId !in signupUserIds }
                            .map { sh ->
                                SettlementParticipantOpt(
                                    userId = sh.userId,
                                    name = sh.name,
                                    attended = false,
                                    selected = true,
                                    customAmountText = Money.plainDecimal(sh.amountCents),
                                )
                            }
                        fromSignups + missingExisting
                    } else {
                        detail.shares.map { sh ->
                            SettlementParticipantOpt(
                                userId = sh.userId,
                                name = sh.name,
                                selected = true,
                                customAmountText = Money.plainDecimal(sh.amountCents),
                            )
                        }
                    }
                    val lines = detail.items.mapIndexed { idx, it ->
                        SettlementLineDraft(
                            key = (idx + 1).toLong(),
                            label = it.label,
                            amountText = Money.plainDecimal(it.amountCents),
                            receiptFileId = it.receiptFileId,
                        )
                    }.ifEmpty { listOf(SettlementLineDraft(key = 1L)) }
                    nextLineKey = (lines.maxOfOrNull { it.key } ?: 1L) + 1L
                    createdDraftId = detail.id
                    _state.value = _state.value.copy(
                        loading = false,
                        editingId = detail.id,
                        existingStatus = detail.status,
                        selectedEventId = detail.event.id,
                        title = detail.title,
                        splitMode = detail.splitMode,
                        subsidyText = if (detail.subsidyCents > 0) Money.plainDecimal(detail.subsidyCents) else "",
                        payeeName = detail.payeeName,
                        payeeAccount = detail.payeeAccount,
                        payeeQrFileId = detail.payeeQrFileId,
                        dueDate = detail.dueDate.orEmpty(),
                        items = lines,
                        participants = participants,
                    )
                } else {
                    val (upcomingEvents, pastEvents) = coroutineScope {
                        val uDef = async { container.events.upcoming() }
                        val pDef = async { runSuspendCatching { container.events.past() }.getOrDefault(emptyList()) }
                        uDef.await() to pDef.await()
                    }
                    val events = (upcomingEvents + pastEvents)
                        .distinctBy { it.id }
                        .sortedByDescending { it.startsAt }
                    val evId = initialEventId ?: upcomingEvents.minByOrNull { it.startsAt }?.id ?: events.firstOrNull()?.id
                    val signups = if (evId != null) {
                        runSuspendCatching { container.events.signups(evId) }.getOrDefault(emptyList())
                    } else {
                        emptyList()
                    }
                    val me = container.auth.me
                    val ev = events.firstOrNull { it.id == evId }
                    _state.value = _state.value.copy(
                        loading = false,
                        events = events,
                        selectedEventId = evId,
                        title = ev?.title.orEmpty(),
                        payeeName = me?.name.orEmpty(),
                        payeeAccount = me?.phone.orEmpty(),
                        participants = signups.filter { it.status == "going" }.map { su ->
                            SettlementParticipantOpt(
                                userId = su.userId,
                                name = su.name,
                                attended = (su.attended ?: 0L) == 1L,
                                selected = (su.attended ?: 0L) == 1L,
                            )
                        },
                    )
                }
            } catch (e: ApiException) {
                _state.value = _state.value.copy(loading = false, error = e.message)
            } catch (e: CancellationException) {
                throw e
            }
        }
    }

    fun selectEvent(eventId: Long) {
        val ev = _state.value.events.firstOrNull { it.id == eventId }
        _state.value = _state.value.copy(
            selectedEventId = eventId,
            title = if (_state.value.title.isBlank()) ev?.title.orEmpty() else _state.value.title,
        )
        selectEventJob?.cancel()
        selectEventJob = viewModelScope.launch {
            val signups = runSuspendCatching { container.events.signups(eventId) }.getOrDefault(emptyList())
            if (_state.value.selectedEventId != eventId) return@launch
            _state.value = _state.value.copy(
                participants = signups.filter { it.status == "going" }.map { su ->
                    SettlementParticipantOpt(
                        userId = su.userId,
                        name = su.name,
                        attended = (su.attended ?: 0L) == 1L,
                        selected = (su.attended ?: 0L) == 1L,
                    )
                },
            )
        }
    }

    fun update(block: (SettlementFormUiState) -> SettlementFormUiState) {
        _state.value = block(_state.value).copy(error = null)
    }

    fun addItem() {
        val key = nextLineKey++
        _state.value = _state.value.copy(items = _state.value.items + SettlementLineDraft(key = key))
    }

    fun removeItem(key: Long) {
        if (_state.value.items.size <= 1) return
        _state.value = _state.value.copy(items = _state.value.items.filterNot { it.key == key })
    }

    fun updateItem(key: Long, label: String? = null, amount: String? = null, receiptFileId: Long? = null) {
        _state.value = _state.value.copy(
            error = null,
            items = _state.value.items.map { item ->
                if (item.key != key) item
                else item.copy(
                    label = label ?: item.label,
                    amountText = amount ?: item.amountText,
                    receiptFileId = receiptFileId ?: item.receiptFileId,
                )
            },
        )
    }

    fun toggleParticipant(userId: Long) {
        _state.value = _state.value.copy(
            error = null,
            participants = _state.value.participants.map { p ->
                if (p.userId == userId) p.copy(selected = !p.selected) else p
            },
        )
    }

    fun selectParticipants(userIds: Set<Long>, selected: Boolean) {
        _state.value = _state.value.copy(
            error = null,
            participants = _state.value.participants.map { p ->
                if (p.userId in userIds) p.copy(selected = selected) else p
            },
        )
    }

    fun setParticipantAmount(userId: Long, amount: String) {
        _state.value = _state.value.copy(
            error = null,
            participants = _state.value.participants.map { p ->
                if (p.userId == userId) p.copy(customAmountText = amount) else p
            },
        )
    }

    fun uploadQr(context: Context, uri: Uri) {
        _state.value = _state.value.copy(uploadingQr = true, error = null)
        viewModelScope.launch {
            try {
                val prepared = withContext(Dispatchers.IO) {
                    prepareImageUpload(context, uri, prefix = "payee-qr", maxDimensionPx = 1200, quality = 85)
                }
                val fileRef = container.finance.uploadFile(prepared.bytes, prepared.filename, prepared.mime)
                _state.value = _state.value.copy(uploadingQr = false, payeeQrFileId = fileRef.id)
            } catch (e: CancellationException) {
                _state.value = _state.value.copy(uploadingQr = false)
                throw e
            } catch (e: Exception) {
                _state.value = _state.value.copy(uploadingQr = false, error = e.message)
            }
        }
    }

    fun submit(publishAfterSave: Boolean, fallbackErr: String, unbalancedErr: String = fallbackErr) {
        val s = _state.value
        if (s.submitting || s.uploadingQr) return
        val eventId = s.selectedEventId
        if (eventId == null) {
            _state.value = s.copy(error = fallbackErr)
            return
        }
        val items = mutableListOf<SettlementItemInReq>()
        for (line in s.items) {
            val label = line.label.trim()
            val rawAmt = line.amountText.trim()
            if (label.isEmpty() && rawAmt.isEmpty()) continue
            val cents = Money.parseCentsStrict(rawAmt)
            if (label.isEmpty() || cents == null || cents <= 0L) {
                _state.value = s.copy(error = fallbackErr)
                return
            }
            items += SettlementItemInReq(label, cents, line.receiptFileId)
        }
        val selected = s.selectedParticipants
        val gross = items.sumOf { it.amount_cents }
        val subsidy = Money.parseCentsStrict(s.subsidyText) ?: 0L
        if (s.title.isBlank() || items.isEmpty() || selected.isEmpty() || subsidy > gross) {
            _state.value = s.copy(error = fallbackErr)
            return
        }
        if (!s.isCustomBalanced) {
            _state.value = s.copy(error = unbalancedErr)
            return
        }
        val participantsReq = if (s.splitMode == "custom") {
            selected.map { p ->
                SettlementParticipantInReq(p.userId, Money.parseCentsStrict(p.customAmountText) ?: 0L)
            }
        } else {
            selected.map { SettlementParticipantInReq(it.userId) }
        }
        val req = SettlementInReq(
            title = s.title.trim(),
            items = items,
            subsidy_cents = subsidy.takeIf { it > 0L },
            split_mode = s.splitMode,
            participants = participantsReq,
            payee_name = s.payeeName.trim(),
            payee_account = s.payeeAccount.trim(),
            payee_qr_file_id = s.payeeQrFileId,
            due_date = s.dueDate.trim().ifBlank { null },
            reason = if (s.existingStatus == "published") s.revisionReason.trim().ifBlank { null } else null,
        )
        _state.value = s.copy(submitting = true, error = null)
        viewModelScope.launch {
            try {
                val targetId = createdDraftId?.let { id ->
                    container.finance.updateSettlement(id, req)
                    id
                } ?: container.finance.createSettlement(eventId, req).id.also { newId ->
                    createdDraftId = newId
                }
                if (publishAfterSave && s.existingStatus != "published") {
                    container.finance.publishSettlement(targetId)
                }
                _state.value = _state.value.copy(submitting = false, editingId = targetId, savedId = targetId)
            } catch (e: ApiException) {
                _state.value = _state.value.copy(submitting = false, editingId = createdDraftId ?: s.editingId, error = e.message)
            } catch (e: CancellationException) {
                _state.value = _state.value.copy(submitting = false, editingId = createdDraftId ?: s.editingId)
                throw e
            }
        }
    }

    companion object {
        fun factory(container: AppContainer, settlementId: Long?, eventId: Long?) = viewModelFactory {
            initializer { SettlementFormViewModel(container, settlementId, eventId) }
        }
    }
}

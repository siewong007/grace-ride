package org.pjstatecm.graceride.ui.screens.reimbursements

import android.content.Context
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.data.api.CreatePayoutBatchReq
import org.pjstatecm.graceride.data.api.Me
import org.pjstatecm.graceride.data.api.PayoutBatchDto
import org.pjstatecm.graceride.data.api.ReimbursementDto
import org.pjstatecm.graceride.data.repo.AuthState
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.KlTime
import org.pjstatecm.graceride.domain.Money
import org.pjstatecm.graceride.platform.CsvBuilder
import org.pjstatecm.graceride.platform.ExportShare

data class AdminReimbursementsUiState(
    val tab: String = "review",
    val loading: Boolean = true,
    val refreshing: Boolean = false,
    val busy: Boolean = false,
    val claims: List<ReimbursementDto> = emptyList(),
    val batches: List<PayoutBatchDto> = emptyList(),
    val statusFilter: String = "pending",
    val query: String = "",
    val page: Int = 1,
    val totalPages: Int = 1,
    val error: String? = null,
    val message: String? = null,
    val exportedBatchCsv: Pair<String, ByteArray>? = null,
) {
    private fun canUpdatePayouts(me: Me?): Boolean =
        !loading && !refreshing && error == null && me?.can("admin_reimb_pay", "update") == true

    fun canCancel(batch: PayoutBatchDto, me: Me?): Boolean =
        tab == "batches" && batch.status == "open" && canUpdatePayouts(me)

    fun canPay(batch: PayoutBatchDto, me: Me?): Boolean = canCancel(batch, me) && batch.canPay

    fun canReview(claim: ReimbursementDto, me: Me?): Boolean =
        tab == "review" && !loading && !refreshing && error == null &&
            me?.can("admin_reimb_review", "update") == true &&
            claim.status == "pending" && !claim.needsMakerCheckerBlock(me)

    fun canPay(claim: ReimbursementDto, me: Me?): Boolean =
        tab == "payout" && me != null && canUpdatePayouts(me) && claim.status == "approved" &&
            claim.batchId == null && !claim.needsMakerCheckerBlock(me)
}

class AdminReimbursementsViewModel(
    private val container: AppContainer,
    initialTab: String = "review",
) : ViewModel() {
    private val _state = MutableStateFlow(
        AdminReimbursementsUiState(
            tab = initialTab,
            statusFilter = if (initialTab == "payout") "approved" else "pending",
        ),
    )
    val state: StateFlow<AdminReimbursementsUiState> = _state.asStateFlow()
    private var loadJob: Job? = null
    private var searchJob: Job? = null
    private val operatorId = container.auth.userIdOf()
    private val currentOperator: Me?
        get() = (container.auth.state.value as? AuthState.SignedIn)?.me?.takeIf { it.id == operatorId }

    init {
        load(first = true)
    }

    fun selectTab(tab: String) {
        if (_state.value.tab == tab) return
        _state.value = _state.value.copy(
            tab = tab,
            statusFilter = when (tab) {
                "payout" -> "approved"
                "review" -> "pending"
                else -> "all"
            },
            page = 1,
        )
        load(first = false)
    }

    fun setStatusFilter(status: String) {
        _state.value = _state.value.copy(statusFilter = status, page = 1)
        load(first = false)
    }

    fun setQuery(q: String) {
        _state.value = _state.value.copy(query = q, page = 1)
        searchJob?.cancel()
        searchJob = viewModelScope.launch {
            delay(300)
            load(first = false)
        }
    }

    fun loadPage(page: Int) {
        _state.value = _state.value.copy(page = page.coerceAtLeast(1))
        load(first = false)
    }

    fun refresh() = load(first = false)

    private fun load(first: Boolean) {
        loadJob?.cancel()
        val s = _state.value
        loadJob = viewModelScope.launch {
            _state.value = _state.value.copy(
                loading = first && _state.value.claims.isEmpty() && _state.value.batches.isEmpty(),
                refreshing = !first,
                error = null,
            )
            try {
                if (s.tab == "batches") {
                    val batches = container.finance.listPayoutBatches()
                    _state.value = _state.value.copy(loading = false, refreshing = false, batches = batches)
                } else {
                    val scope = if (s.tab == "payout") "payout" else "review"
                    val res = container.finance.listReimbursements(
                        scope = scope,
                        q = s.query,
                        status = s.statusFilter,
                        page = s.page,
                        limit = 25,
                    )
                    _state.value = _state.value.copy(
                        loading = false,
                        refreshing = false,
                        claims = res.items,
                        page = res.page,
                        totalPages = res.totalPages.coerceAtLeast(1),
                    )
                }
            } catch (e: ApiException) {
                _state.value = _state.value.copy(loading = false, refreshing = false, error = e.message)
            }
        }
    }

    fun review(id: Long, action: String, note: String?, onSuccess: () -> Unit = {}) {
        val s = _state.value
        val target = s.claims.find { it.id == id } ?: return
        if (!s.canReview(target, currentOperator)) return
        if (action == "return" && (target.kind == "mileage" || target.batchId != null)) return
        act(onSuccess) {
            container.finance.reviewReimbursement(id, action, note)
        }
    }

    fun pay(id: Long, payeeVerified: Boolean, paidRef: String, onSuccess: () -> Unit = {}) {
        val s = _state.value
        if (s.claims.none { it.id == id && s.canPay(it, currentOperator) }) return
        act(onSuccess) { container.finance.payReimbursement(id, payeeVerified, paidRef) }
    }

    fun createBatch(month: String = KlTime.today().take(7)) = act {
        container.finance.createPayoutBatch(CreatePayoutBatchReq(month = month))
    }

    fun cancelBatch(batchId: Long) {
        val s = _state.value
        if (s.batches.none { it.id == batchId && s.canCancel(it, currentOperator) }) return
        act { container.finance.cancelPayoutBatch(batchId) }
    }

    fun payBatch(batchId: Long, payeeVerified: Boolean, paidRef: String, onSuccess: () -> Unit = {}) {
        val s = _state.value
        if (s.batches.none { it.id == batchId && s.canPay(it, currentOperator) }) return
        act(onSuccess) { container.finance.payPayoutBatch(batchId, payeeVerified, paidRef) }
    }

    fun exportEligiblePayoutCsv(context: Context, me: Me?) {
        if (_state.value.busy) return
        val s = _state.value
        _state.value = s.copy(busy = true, message = null)
        viewModelScope.launch {
            try {
                val collected = mutableListOf<ReimbursementDto>()
                var page = 1
                var totalPages = 1
                while (page <= totalPages && page <= 50) {
                    val res = container.finance.listReimbursements(
                        scope = "payout",
                        q = s.query,
                        status = "approved",
                        page = page,
                        limit = 100,
                        eligibleOnly = true,
                    )
                    collected += res.items
                    totalPages = res.totalPages.coerceAtLeast(1)
                    page++
                }
                val eligible = collected.filter {
                    it.status == "approved" && it.batchId == null && !it.needsMakerCheckerBlock(me)
                }
                if (eligible.isEmpty()) {
                    _state.value = _state.value.copy(
                        busy = false,
                        message = context.getString(R.string.reimb_export_empty),
                    )
                    return@launch
                }
                val bytes = withContext(Dispatchers.Default) {
                    val headers = listOf(
                        "ID", "Claimant", "Kind", "Amount (MYR)", "Payee", "Phone", "Status", "Created",
                    )
                    val rows = eligible.map { r ->
                        listOf(
                            r.id.toString(),
                            r.user.name,
                            r.kind,
                            Money.plainDecimal(r.amountCents),
                            r.payeeName.orEmpty(),
                            r.payeePhone.orEmpty(),
                            r.status,
                            r.createdAt,
                        )
                    }
                    CsvBuilder.buildBytes(headers, rows)
                }
                val shared = ExportShare.writeAndShareFile(
                    context = context,
                    filename = "duitnow-eligible-${KlTime.today()}.csv",
                    mimeType = "text/csv",
                    bytes = bytes,
                    chooserTitle = context.getString(R.string.reimb_export_eligible),
                )
                _state.value = _state.value.copy(
                    busy = false,
                    message = if (!shared) context.getString(R.string.reimb_export_failed) else null,
                )
            } catch (e: CancellationException) {
                _state.value = _state.value.copy(busy = false)
                throw e
            } catch (e: ApiException) {
                _state.value = _state.value.copy(busy = false, message = e.message)
            } catch (e: Exception) {
                _state.value = _state.value.copy(
                    busy = false,
                    message = e.message ?: context.getString(R.string.reimb_export_failed),
                )
            }
        }
    }

    fun downloadBatchCsv(batch: PayoutBatchDto) {
        if (_state.value.busy) return
        _state.value = _state.value.copy(busy = true, message = null)
        viewModelScope.launch {
            try {
                val bytes = container.finance.downloadBatchCsv(batch.id)
                _state.value = _state.value.copy(
                    busy = false,
                    exportedBatchCsv = "payout-batch-${batch.month}-${batch.id}.csv" to bytes,
                )
            } catch (e: ApiException) {
                _state.value = _state.value.copy(busy = false, message = e.message)
            }
        }
    }

    fun clearExportedBatchCsv() {
        _state.value = _state.value.copy(exportedBatchCsv = null)
    }

    fun clearMessage() {
        _state.value = _state.value.copy(message = null)
    }

    fun setMessage(msg: String) {
        _state.value = _state.value.copy(message = msg)
    }

    private fun act(onSuccess: () -> Unit = {}, block: suspend () -> Unit) {
        if (_state.value.busy) return
        _state.value = _state.value.copy(busy = true, message = null)
        viewModelScope.launch {
            try {
                block()
                _state.value = _state.value.copy(busy = false)
                onSuccess()
                load(first = false)
            } catch (e: CancellationException) {
                _state.value = _state.value.copy(busy = false)
                throw e
            } catch (e: ApiException) {
                _state.value = _state.value.copy(busy = false, message = e.message)
            }
        }
    }

    companion object {
        fun factory(container: AppContainer, initialTab: String) = viewModelFactory {
            initializer { AdminReimbursementsViewModel(container, initialTab) }
        }
    }
}

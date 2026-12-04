package org.pjstatecm.graceride.ui.screens.public

import androidx.annotation.StringRes
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.data.api.CareStatusDto
import org.pjstatecm.graceride.di.AppContainer

data class CarePassUiState(
    val loading: Boolean = true,
    val isRefreshing: Boolean = false,
    val staleWarning: Boolean = false,
    val status: CareStatusDto? = null,
    val updating: Boolean = false,
    val closedError: Boolean = false,
    val loadError: String? = null,
    val actionError: String? = null,
    @param:StringRes @get:StringRes val toastRes: Int? = null,
)

class CarePassViewModel(
    private val container: AppContainer,
    private val token: String,
) : ViewModel() {
    private val _state = MutableStateFlow(CarePassUiState())
    val state: StateFlow<CarePassUiState> = _state.asStateFlow()

    init {
        refresh(initial = true)
    }

    fun refresh(initial: Boolean = true, userInitiated: Boolean = false) {
        val hasStatus = _state.value.status != null
        if (initial && !hasStatus) {
            _state.value = CarePassUiState(loading = true)
        } else if (userInitiated) {
            _state.value = _state.value.copy(isRefreshing = true)
        }
        viewModelScope.launch {
            try {
                val dto = container.publicFlow.careStatus(token)
                _state.value = _state.value.copy(
                    loading = false,
                    isRefreshing = false,
                    staleWarning = false,
                    status = dto,
                    closedError = false,
                    loadError = null,
                )
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                if (e.status == 404 || e.status == 410) {
                    _state.value = CarePassUiState(loading = false, closedError = true, loadError = e.message)
                } else if (_state.value.status != null) {
                    // Bug #19: keep loaded pass visible & keep 15s polling alive on transient errors.
                    _state.value = _state.value.copy(
                        loading = false,
                        isRefreshing = false,
                        staleWarning = true,
                        actionError = if (userInitiated) e.message else _state.value.actionError,
                    )
                } else {
                    _state.value = _state.value.copy(loading = false, isRefreshing = false, loadError = e.message)
                }
            } catch (e: Exception) {
                if (_state.value.status != null) {
                    _state.value = _state.value.copy(
                        loading = false,
                        isRefreshing = false,
                        staleWarning = true,
                        actionError = if (userInitiated) e.message else _state.value.actionError,
                    )
                } else {
                    _state.value = _state.value.copy(loading = false, isRefreshing = false, loadError = e.message)
                }
            }
        }
    }

    fun sendReadiness(status: String) {
        if (_state.value.updating) return
        _state.value = _state.value.copy(updating = true, actionError = null)
        viewModelScope.launch {
            try {
                container.publicFlow.careReadiness(token, status)
                val updated = container.publicFlow.careStatus(token)
                _state.value = _state.value.copy(
                    updating = false,
                    status = updated,
                    toastRes = if (status == "ready") R.string.visit_ready_sent else R.string.visit_late_sent,
                )
            } catch (e: ApiException) {
                _state.value = _state.value.copy(updating = false, actionError = e.message)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.value = _state.value.copy(updating = false, actionError = e.message)
            }
        }
    }

    fun clearToast() {
        _state.value = _state.value.copy(toastRes = null)
    }

    fun clearActionError() {
        _state.value = _state.value.copy(actionError = null)
    }

    companion object {
        fun factory(container: AppContainer, token: String) = viewModelFactory {
            initializer { CarePassViewModel(container, token) }
        }
    }
}

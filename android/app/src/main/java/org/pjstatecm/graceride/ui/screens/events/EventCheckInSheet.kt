package org.pjstatecm.graceride.ui.screens.events

import android.app.Activity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogWindowProvider
import org.pjstatecm.graceride.ui.theme.LocalStatusColors
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.platform.CheckinParseResult
import org.pjstatecm.graceride.platform.QrCodeCanvas
import org.pjstatecm.graceride.platform.launchNativeQrScanner
import org.pjstatecm.graceride.platform.parseCheckinInput
import org.pjstatecm.graceride.platform.parseMemberPassInput
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.CalloutBanner
import org.pjstatecm.graceride.ui.components.InlineButtonSpinner
import org.pjstatecm.graceride.ui.theme.Spacing

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventPassQrSheet(
    eventId: Long,
    passCode: String,
    eventTitle: String,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        org.pjstatecm.graceride.ui.SecureModalSheetEffect()
        val view = LocalView.current
        val context = LocalContext.current
        DisposableEffect(view, context) {
            val win = (view.parent as? DialogWindowProvider)?.window ?: (context as? Activity)?.window
            val prevBrightness = win?.attributes?.screenBrightness ?: -1f
            if (win != null) {
                win.attributes = win.attributes.apply { screenBrightness = 1.0f }
            }
            onDispose {
                if (win != null) {
                    win.attributes = win.attributes.apply { screenBrightness = prevBrightness }
                }
            }
        }
        Column(
            Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Spacing.md)
                .padding(bottom = Spacing.lg),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Spacing.sm),
        ) {
            Text(eventTitle, style = MaterialTheme.typography.titleLarge)
            Text(stringResource(R.string.event_pass_label), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
            QrCodeCanvas(
                content = "GRPASS:$eventId:$passCode",
                modifier = Modifier.size(220.dp),
            )
            Text(passCode, style = MaterialTheme.typography.headlineSmall)
            Text(
                stringResource(R.string.event_pass_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedButton(
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth().height(48.dp),
            ) {
                Text(stringResource(R.string.common_close))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventCheckInSheet(
    eventId: Long,
    busy: Boolean,
    error: String? = null,
    scannerModeForOrganiser: Boolean,
    initialCode: String = "",
    lastSuccessText: String? = null,
    continuousScan: Boolean = false,
    onContinuousScanChange: ((Boolean) -> Unit)? = null,
    onSelfCheckin: (String?) -> Unit,
    onScanMemberPass: (String) -> Unit,
    onClearError: () -> Unit = {},
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val view = LocalView.current
    val statusColors = LocalStatusColors.current
    var code by remember(initialCode) { mutableStateOf(initialCode) }
    var scannerUnavailable by remember { mutableStateOf(false) }
    var localError by remember { mutableStateOf<String?>(null) }
    val wrongEventMsg = stringResource(R.string.event_checkin_wrong_event)
    val invalidCodeMsg = stringResource(R.string.event_invalid_qr)
    val canDismiss by androidx.compose.runtime.rememberUpdatedState(!busy)
    val sheetState = rememberModalBottomSheetState(
        skipPartiallyExpanded = true,
        confirmValueChange = { canDismiss },
    )

    LaunchedEffect(lastSuccessText) {
        if (lastSuccessText != null) {
            code = ""
            localError = null
        }
    }

    fun submitRaw(raw: String) {
        val parsed = if (scannerModeForOrganiser) {
            parseMemberPassInput(raw, eventId)
        } else {
            parseCheckinInput(raw, eventId)
        }
        when (parsed) {
            is CheckinParseResult.Code -> {
                localError = null
                if (scannerModeForOrganiser) {
                    onScanMemberPass(parsed.value)
                } else {
                    onSelfCheckin(parsed.value)
                }
            }
            CheckinParseResult.WrongEvent -> localError = wrongEventMsg
            CheckinParseResult.Invalid -> localError = invalidCodeMsg
        }
    }

    ModalBottomSheet(onDismissRequest = { if (!busy) onDismiss() }, sheetState = sheetState) {
        org.pjstatecm.graceride.ui.SecureModalSheetEffect()
        Column(
            Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Spacing.md)
                .padding(bottom = Spacing.md),
            verticalArrangement = Arrangement.spacedBy(Spacing.sm),
        ) {
            Text(
                stringResource(if (scannerModeForOrganiser) R.string.event_scan_member_btn else R.string.event_checkin_btn),
                style = MaterialTheme.typography.titleLarge,
            )
            if (scannerModeForOrganiser && onContinuousScanChange != null) {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.event_continuous_scan), style = MaterialTheme.typography.bodyMedium)
                    Switch(
                        checked = continuousScan,
                        onCheckedChange = onContinuousScanChange,
                        enabled = !busy,
                    )
                }
            }
            if (lastSuccessText != null && scannerModeForOrganiser) {
                CalloutBanner(
                    icon = Icons.Outlined.CheckCircle,
                    text = "$lastSuccessText · ${stringResource(R.string.event_scan_next)}",
                    containerColor = statusColors.successSoft,
                    contentColor = statusColors.success,
                )
            }
            (localError ?: error)?.let { errMsg ->
                CalloutBanner(
                    icon = Icons.Outlined.QrCodeScanner,
                    text = errMsg,
                    containerColor = MaterialTheme.colorScheme.errorContainer,
                    contentColor = MaterialTheme.colorScheme.onErrorContainer,
                )
            }
            Button(
                enabled = !busy,
                onClick = {
                    UiHaptics.tick(view)
                    localError = null
                    onClearError()
                    launchNativeQrScanner(
                        context = context,
                        onResult = ::submitRaw,
                        onUnavailable = { scannerUnavailable = true },
                    )
                },
                modifier = Modifier.fillMaxWidth().height(52.dp),
            ) {
                Icon(Icons.Outlined.QrCodeScanner, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(Modifier.width(Spacing.xs))
                Text(stringResource(R.string.event_scan_qr))
            }
            if (scannerUnavailable) {
                Text(
                    stringResource(R.string.event_scanner_unavailable),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            OutlinedTextField(
                value = code,
                onValueChange = {
                    code = it
                    localError = null
                    onClearError()
                },
                label = {
                    Text(
                        stringResource(
                            if (scannerModeForOrganiser) R.string.event_member_code_hint else R.string.event_code_hint,
                        ),
                    )
                },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            if (!scannerModeForOrganiser && code.isBlank()) {
                TextButton(
                    onClick = {
                        UiHaptics.confirm(view)
                        localError = null
                        onClearError()
                        onSelfCheckin(null)
                    },
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                ) {
                    Text(stringResource(R.string.event_checkin_no_code_btn))
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Spacing.xs)) {
                OutlinedButton(
                    onClick = { if (!busy) onDismiss() },
                    enabled = !busy,
                    modifier = Modifier.weight(1f).height(48.dp),
                ) {
                    Text(stringResource(R.string.common_cancel))
                }
                Button(
                    enabled = !busy && code.isNotBlank(),
                    onClick = {
                        UiHaptics.confirm(view)
                        submitRaw(code)
                    },
                    modifier = Modifier.weight(1f).height(48.dp),
                ) {
                    if (busy) {
                        InlineButtonSpinner(color = MaterialTheme.colorScheme.onPrimary)
                    } else {
                        Text(stringResource(R.string.common_confirm))
                    }
                }
            }
        }
    }
}

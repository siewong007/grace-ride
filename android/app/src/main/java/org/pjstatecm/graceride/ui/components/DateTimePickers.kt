package org.pjstatecm.graceride.ui.components

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerLayoutType
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.domain.DatePickerUtc
import org.pjstatecm.graceride.ui.theme.Spacing
import java.time.LocalDate

/** Reusable Material 3 DatePickerDialog operating in KL-aligned UTC midnight millis. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GraceRideDatePickerDialog(
    initialDate: LocalDate,
    minDate: LocalDate? = null,
    onConfirm: (LocalDate) -> Unit,
    onDismiss: () -> Unit,
) {
    val minMillis = minDate?.let(DatePickerUtc::toPickerMillis)
    val pickerState = rememberDatePickerState(
        initialSelectedDateMillis = DatePickerUtc.toPickerMillis(initialDate),
        selectableDates = object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long): Boolean =
                minMillis == null || utcTimeMillis >= minMillis
        },
    )
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            TextButton(
                onClick = {
                    val picked = pickerState.selectedDateMillis?.let(DatePickerUtc::fromPickerMillis)
                    if (picked != null) onConfirm(picked) else onDismiss()
                },
            ) {
                Text(stringResource(R.string.common_confirm))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.common_cancel))
            }
        },
    ) {
        DatePicker(
            state = pickerState,
            modifier = Modifier.verticalScroll(rememberScrollState()),
        )
    }
}

/** Reusable Material 3 24-hour TimePickerDialog adapting cleanly between compact and wide displays. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GraceRideTimePickerDialog(
    title: String,
    initialHour: Int,
    initialMinute: Int,
    onConfirm: (Int, Int) -> Unit,
    onDismiss: () -> Unit,
) {
    val state = rememberTimePickerState(
        initialHour = initialHour.coerceIn(0, 23),
        initialMinute = initialMinute.coerceIn(0, 59),
        is24Hour = true,
    )
    AlertDialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
        modifier = Modifier
            .padding(horizontal = Spacing.md)
            .widthIn(max = 600.dp),
        title = { Text(title) },
        text = {
            BoxWithConstraints(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                contentAlignment = Alignment.Center,
            ) {
                TimePicker(
                    state = state,
                    layoutType = if (maxWidth < 520.dp) TimePickerLayoutType.Vertical else TimePickerLayoutType.Horizontal,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(state.hour, state.minute) }) {
                Text(stringResource(R.string.common_confirm))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.common_cancel))
            }
        },
    )
}

package org.pjstatecm.graceride.ui.screens.login

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Email
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.Key
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.BrandMarkMode
import org.pjstatecm.graceride.ui.components.CalloutBanner
import org.pjstatecm.graceride.ui.components.GraceRideBrandMark
import org.pjstatecm.graceride.ui.components.GraceRideWordmark
import org.pjstatecm.graceride.ui.components.InlineButtonSpinner
import org.pjstatecm.graceride.ui.components.TurnstileDialog
import org.pjstatecm.graceride.ui.theme.Spacing
import org.pjstatecm.graceride.ui.theme.graceRidePrimaryButtonColors

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun LoginScreen(
    container: AppContainer,
    onOpenTerms: () -> Unit = {},
    onOpenLicenses: () -> Unit = {},
) {
    org.pjstatecm.graceride.ui.SecureScreenEffect()
    val vm: LoginViewModel = viewModel(factory = LoginViewModel.factory(container))
    val state by vm.state.collectAsStateWithLifecycle()
    val biometricEnrollment by vm.biometricEnrollment.collectAsStateWithLifecycle()
    val keyInvalidatedNotice by vm.keyInvalidatedNotice.collectAsStateWithLifecycle()
    val pendingGoogle by container.pendingGoogleCallback.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val view = LocalView.current
    var serverField by rememberSaveable(state.serverUrl) { mutableStateOf(state.serverUrl) }
    var passwordVisible by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(Unit) { vm.loadTurnstileConfig() }
    LaunchedEffect(pendingGoogle) {
        if (pendingGoogle != null) {
            val cb = container.consumeGoogleCallback() ?: return@LaunchedEffect
            vm.handleGoogleCallback(cb.exchange, cb.error)
        }
    }

    Surface(
        color = MaterialTheme.colorScheme.background,
        modifier = Modifier.fillMaxSize(),
    ) {
        Column(
            Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .displayCutoutPadding()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Spacing.md, vertical = Spacing.md),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
        Column(
            Modifier.widthIn(max = 560.dp).fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
        GraceRideBrandMark(
            modifier = Modifier.size(104.dp),
            mode = BrandMarkMode.IDLE_HOP,
        )
        GraceRideWordmark(
            fontSize = 32.sp,
            modifier = Modifier.padding(top = Spacing.xs),
        )
        Text(
            stringResource(R.string.login_subtitle),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = Spacing.xs, bottom = Spacing.md),
        )

        OutlinedCard(Modifier.fillMaxWidth()) {
            Column(
                Modifier.padding(Spacing.sm),
                verticalArrangement = Arrangement.spacedBy(Spacing.sm),
            ) {
                if (keyInvalidatedNotice) {
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Spacing.xxs),
                    ) {
                        CalloutBanner(
                            icon = Icons.Outlined.WarningAmber,
                            text = stringResource(R.string.biometric_invalidated_notice),
                            containerColor = MaterialTheme.colorScheme.errorContainer,
                            contentColor = MaterialTheme.colorScheme.onErrorContainer,
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(onClick = { vm.dismissKeyInvalidatedNotice() }) {
                            Icon(Icons.Outlined.Close, contentDescription = stringResource(R.string.common_close))
                        }
                    }
                }
                biometricEnrollment?.let { enrolled ->
                    val displayAccount = enrolled.userName.ifBlank { enrolled.email }
                    Column(
                        Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                        ) {
                            Icon(
                                Icons.Outlined.Fingerprint,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                stringResource(R.string.login_biometric_saved_for, displayAccount),
                                style = MaterialTheme.typography.titleSmall,
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                        }
                        if (enrolled.email.isNotBlank() && enrolled.userName.isNotBlank()) {
                            Text(
                                enrolled.email,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Button(
                            onClick = {
                                UiHaptics.confirm(view)
                                vm.signInWithBiometrics(context)
                            },
                            enabled = !state.signingIn,
                            colors = graceRidePrimaryButtonColors(),
                            modifier = Modifier.fillMaxWidth().height(52.dp),
                        ) {
                            if (state.signingIn) {
                                InlineButtonSpinner()
                            } else {
                                Icon(Icons.Outlined.Fingerprint, contentDescription = null, modifier = Modifier.size(20.dp))
                                Spacer(Modifier.width(Spacing.xs))
                                Text(stringResource(R.string.login_biometric_btn))
                            }
                        }
                        TextButton(
                            onClick = { vm.forgetBiometricOnDevice() },
                            enabled = !state.signingIn,
                            modifier = Modifier.defaultMinSize(minHeight = 48.dp),
                        ) {
                            Text(stringResource(R.string.login_biometric_forget))
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        Text(
                            stringResource(R.string.login_or_passkey),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                OutlinedTextField(
                    value = state.email,
                    onValueChange = vm::setEmail,
                    label = { Text(stringResource(R.string.login_email)) },
                    leadingIcon = { Icon(Icons.Outlined.Email, contentDescription = null) },
                    trailingIcon = if (state.email.isNotEmpty()) {
                        {
                            IconButton(onClick = { vm.setEmail("") }) {
                                Icon(Icons.Outlined.Close, contentDescription = stringResource(R.string.a11y_clear))
                            }
                        }
                    } else {
                        null
                    },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Email,
                        imeAction = if (state.passwordMode) ImeAction.Next else ImeAction.Done,
                    ),
                    keyboardActions = KeyboardActions(
                        onDone = {
                            if (state.passwordMode) vm.signInWithPassword() else vm.signInWithPasskey(context)
                        },
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                if (state.passwordMode) {
                    OutlinedTextField(
                        value = state.password,
                        onValueChange = vm::setPassword,
                        label = { Text(stringResource(R.string.login_password_label)) },
                        visualTransformation = if (passwordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            IconButton(onClick = { passwordVisible = !passwordVisible }) {
                                Icon(
                                    if (passwordVisible) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility,
                                    contentDescription = stringResource(
                                        if (passwordVisible) R.string.a11y_hide_password else R.string.a11y_show_password,
                                    ),
                                )
                            }
                        },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Password,
                            imeAction = if (state.needsTotp) ImeAction.Next else ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(onDone = { vm.signInWithPassword() }),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (state.needsTotp) {
                        OutlinedTextField(
                            value = state.totpCode,
                            onValueChange = vm::setTotpCode,
                            label = { Text(stringResource(R.string.login_totp_label)) },
                            supportingText = { Text(stringResource(R.string.login_totp_hint)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Done),
                            keyboardActions = KeyboardActions(onDone = { vm.signInWithPassword() }),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                Button(
                    onClick = {
                        UiHaptics.confirm(view)
                        if (state.passwordMode) vm.signInWithPassword() else vm.signInWithPasskey(context)
                    },
                    enabled = !state.signingIn,
                    colors = graceRidePrimaryButtonColors(),
                    modifier = Modifier.fillMaxWidth().height(52.dp),
                ) {
                    if (state.signingIn) {
                        InlineButtonSpinner()
                    } else if (state.passwordMode) {
                        Text(stringResource(R.string.login_submit))
                    } else {
                        Icon(Icons.Outlined.Key, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(Spacing.xs))
                        Text(stringResource(R.string.login_passkey))
                    }
                }
                if (state.googleEnabled && !state.googleTotpRequired) {
                    OutlinedButton(
                        onClick = {
                            UiHaptics.confirm(view)
                            vm.startGoogleSignIn(context)
                        },
                        enabled = !state.signingIn,
                        modifier = Modifier.fillMaxWidth().height(50.dp),
                    ) {
                        Text(stringResource(R.string.login_google_btn))
                    }
                    if (state.passwordMode) {
                        TextButton(
                            onClick = { vm.startGooglePasswordReset(context) },
                            enabled = !state.signingIn,
                            modifier = Modifier.align(Alignment.CenterHorizontally).defaultMinSize(minHeight = 48.dp),
                        ) {
                            Text(stringResource(R.string.login_google_reset_btn))
                        }
                    }
                }
                state.googleResetDoneMessage?.let { resId ->
                    CalloutBanner(
                        icon = Icons.Outlined.Key,
                        text = stringResource(resId),
                        containerColor = MaterialTheme.colorScheme.primaryContainer,
                        contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                }
                if (state.noPasskeyHint && !state.passwordMode) {
                    Text(
                        stringResource(R.string.login_no_passkey),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                    )
                }
                val errText = state.error ?: state.errorRes?.let { stringResource(it) }
                errText?.let {
                    CalloutBanner(
                        icon = Icons.Outlined.WarningAmber,
                        text = it,
                        containerColor = MaterialTheme.colorScheme.errorContainer,
                        contentColor = MaterialTheme.colorScheme.onErrorContainer,
                    )
                }
                TextButton(
                    onClick = vm::openRecovery,
                    modifier = Modifier.align(Alignment.CenterHorizontally).defaultMinSize(minHeight = 48.dp),
                ) {
                    Text(stringResource(R.string.login_recovery_link))
                }
            }
        }

        TextButton(
            onClick = { if (state.passwordMode) vm.showPasskeyForm() else vm.showPasswordForm() },
            enabled = !state.signingIn,
            colors = ButtonDefaults.textButtonColors(
                contentColor = MaterialTheme.colorScheme.onSurfaceVariant,
            ),
            modifier = Modifier.defaultMinSize(minHeight = 48.dp),
        ) {
            Text(
                stringResource(
                    if (state.passwordMode) R.string.login_use_passkey else R.string.login_redirect_continue,
                ),
                style = MaterialTheme.typography.bodySmall,
                fontWeight = FontWeight.Normal,
                textAlign = TextAlign.Center,
            )
        }
        Spacer(Modifier.height(Spacing.sm))
        Row(
            horizontalArrangement = Arrangement.spacedBy(Spacing.sm),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onOpenTerms, modifier = Modifier.defaultMinSize(minHeight = 48.dp)) {
                Text(stringResource(R.string.login_terms_link))
            }
            Text("·", color = MaterialTheme.colorScheme.onSurfaceVariant)
            TextButton(onClick = onOpenLicenses, modifier = Modifier.defaultMinSize(minHeight = 48.dp)) {
                Text(stringResource(R.string.login_licenses_link))
            }
        }

        if (state.devAvailable) {
            var devQuery by rememberSaveable { mutableStateOf("") }
            val trimmedDevQuery = devQuery.trim()
            val filteredDevUsers = if (trimmedDevQuery.isEmpty()) {
                state.devUsers
            } else {
                state.devUsers.filter { u ->
                    u.name.contains(trimmedDevQuery, ignoreCase = true) ||
                        u.email.contains(trimmedDevQuery, ignoreCase = true) ||
                        u.roles.contains(trimmedDevQuery, ignoreCase = true)
                }
            }
            val displayCap = if (trimmedDevQuery.isEmpty()) 20 else 30
            val shownDevUsers = filteredDevUsers.take(displayCap)
            HorizontalDivider(Modifier.padding(vertical = Spacing.md), color = MaterialTheme.colorScheme.outlineVariant)
            OutlinedCard(Modifier.fillMaxWidth()) {
                Column(
                    Modifier.padding(Spacing.sm),
                    verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                ) {
                    Text(
                        stringResource(R.string.login_dev_title),
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    OutlinedTextField(
                        value = serverField,
                        onValueChange = { serverField = it },
                        label = { Text(stringResource(R.string.login_server_url)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedButton(
                        onClick = { vm.applyServer(serverField) },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(stringResource(R.string.login_apply_server)) }
                    if (state.devUsers.size > 8) {
                        OutlinedTextField(
                            value = devQuery,
                            onValueChange = { devQuery = it },
                            label = { Text(stringResource(R.string.login_dev_search)) },
                            singleLine = true,
                            trailingIcon = if (devQuery.isNotEmpty()) {
                                {
                                    IconButton(onClick = { devQuery = "" }) {
                                        Icon(Icons.Outlined.Close, contentDescription = stringResource(R.string.a11y_clear))
                                    }
                                }
                            } else {
                                null
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    if (filteredDevUsers.size > shownDevUsers.size) {
                        Text(
                            stringResource(R.string.login_dev_showing, shownDevUsers.size, filteredDevUsers.size),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    shownDevUsers.forEach { user ->
                        OutlinedButton(
                            onClick = { vm.devLogin(user.email) },
                            enabled = !state.signingIn,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(user.name + "  ·  " + user.email)
                        }
                    }
                }
            }
        }
        }
        }
    }

    if (state.recoveryOpen) {
        val presets = listOf(
            stringResource(R.string.login_recovery_preset_new_phone),
            stringResource(R.string.login_recovery_preset_lost),
            stringResource(R.string.login_recovery_preset_browser),
        )
        val recErr = state.recoveryError ?: state.recoveryErrorRes?.let { stringResource(it) }
        AlertDialog(
            onDismissRequest = vm::closeRecovery,
            properties = DialogProperties(usePlatformDefaultWidth = false),
            modifier = Modifier
                .imePadding()
                .padding(horizontal = Spacing.md)
                .widthIn(max = 460.dp),
            title = {
                Text(
                    if (state.recoverySent) {
                        stringResource(R.string.login_recovery_sent_title)
                    } else {
                        stringResource(R.string.login_recovery_title)
                    },
                )
            },
            text = {
                if (state.recoverySent) {
                    Text(
                        stringResource(R.string.login_recovery_sent_body),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                } else {
                    Column(
                        Modifier.verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                    ) {
                        Text(
                            stringResource(R.string.login_recovery_hint),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        OutlinedTextField(
                            value = state.recoveryEmail,
                            onValueChange = vm::setRecoveryEmail,
                            label = { Text(stringResource(R.string.login_email)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(
                                keyboardType = KeyboardType.Email,
                                imeAction = ImeAction.Next,
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(Spacing.xs),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            presets.forEach { preset ->
                                FilterChip(
                                    selected = state.recoveryReason.trim() == preset,
                                    onClick = { vm.setRecoveryReason(preset) },
                                    label = { Text(preset) },
                                )
                            }
                        }
                        OutlinedTextField(
                            value = state.recoveryReason,
                            onValueChange = vm::setRecoveryReason,
                            label = { Text(stringResource(R.string.login_recovery_reason_label)) },
                            placeholder = { Text(stringResource(R.string.login_recovery_reason_hint)) },
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                            keyboardActions = KeyboardActions(onDone = { vm.submitRecovery() }),
                            maxLines = 3,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        recErr?.let {
                            Text(
                                it,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.error,
                            )
                        }
                    }
                }
            },
            confirmButton = {
                if (state.recoverySent) {
                    TextButton(onClick = vm::closeRecovery) {
                        Text(stringResource(R.string.login_recovery_done))
                    }
                } else {
                    Button(
                        onClick = { vm.submitRecovery() },
                        enabled = !state.recoverySubmitting,
                        colors = graceRidePrimaryButtonColors(),
                    ) {
                        if (state.recoverySubmitting) {
                            InlineButtonSpinner()
                        } else {
                            Text(stringResource(R.string.login_recovery_submit))
                        }
                    }
                }
            },
            dismissButton = {
                if (!state.recoverySent) {
                    TextButton(onClick = vm::closeRecovery) {
                        Text(stringResource(R.string.common_cancel))
                    }
                }
            },
        )
    }

    if (state.googleTotpRequired) {
        AlertDialog(
            onDismissRequest = vm::cancelGoogleTotp,
            properties = org.pjstatecm.graceride.ui.secureDialogProperties(),
            title = { Text(stringResource(R.string.login_google_totp_title)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(Spacing.sm)) {
                    Text(
                        stringResource(R.string.login_google_totp_desc),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    if (!state.error.isNullOrBlank()) {
                        Text(
                            state.error!!,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                    OutlinedTextField(
                        value = state.totpCode,
                        onValueChange = vm::setTotpCode,
                        label = { Text(stringResource(R.string.login_totp_label)) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { vm.completeGoogleTotp() }),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = { vm.completeGoogleTotp() },
                    enabled = !state.signingIn,
                    colors = graceRidePrimaryButtonColors(),
                ) {
                    if (state.signingIn) InlineButtonSpinner() else Text(stringResource(R.string.login_google_totp_submit))
                }
            },
            dismissButton = {
                TextButton(onClick = vm::cancelGoogleTotp, enabled = !state.signingIn) {
                    Text(stringResource(R.string.common_cancel))
                }
            },
        )
    }

    if (state.googleResetPasswordOpen) {
        var newPw by rememberSaveable { mutableStateOf("") }
        var confirmPw by rememberSaveable { mutableStateOf("") }
        var localErr by remember { mutableStateOf<Int?>(null) }
        AlertDialog(
            onDismissRequest = vm::cancelGooglePasswordReset,
            properties = org.pjstatecm.graceride.ui.secureDialogProperties(),
            title = { Text(stringResource(R.string.login_google_reset_title)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(Spacing.xs)) {
                    state.googleResetEmail?.takeIf { it.isNotBlank() }?.let { email ->
                        Text(
                            email,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    OutlinedTextField(
                        value = newPw,
                        onValueChange = { newPw = it; localErr = null },
                        label = { Text(stringResource(R.string.profile_new_password_label)) },
                        supportingText = { Text(stringResource(R.string.password_min_length_hint)) },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = confirmPw,
                        onValueChange = { confirmPw = it; localErr = null },
                        label = { Text(stringResource(R.string.profile_confirm_password_label)) },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    val msg = localErr?.let { stringResource(it) } ?: state.googleResetError
                    msg?.let {
                        Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        when {
                            newPw.codePointCount(0, newPw.length) < 15 -> localErr = R.string.password_too_short_local
                            newPw != confirmPw -> localErr = R.string.password_mismatch_local
                            else -> vm.submitGooglePasswordReset(newPw)
                        }
                    },
                    enabled = !state.signingIn,
                    colors = graceRidePrimaryButtonColors(),
                ) {
                    if (state.signingIn) InlineButtonSpinner() else Text(stringResource(R.string.common_save))
                }
            },
            dismissButton = {
                TextButton(onClick = vm::cancelGooglePasswordReset, enabled = !state.signingIn) {
                    Text(stringResource(R.string.common_cancel))
                }
            },
        )
    }

    if (state.turnstilePrompted && !state.turnstileSiteKey.isNullOrBlank()) {
        TurnstileDialog(
            siteKey = state.turnstileSiteKey!!,
            baseUrl = container.baseUrl,
            action = state.turnstileAction,
            onToken = { token ->
                when (state.turnstileAction) {
                    "biometric_login" -> vm.signInWithBiometrics(context, token)
                    "recovery_request" -> vm.submitRecovery(token)
                    "password_login" -> vm.signInWithPassword(token)
                    "password_reset" -> vm.startGooglePasswordReset(context, token)
                    else -> vm.signInWithPasskey(context, token)
                }
            },
            onDismiss = vm::dismissTurnstile,
        )
    }
}

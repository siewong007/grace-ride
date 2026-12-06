package org.pjstatecm.graceride.ui.screens.public

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Key
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.credentials.CreatePublicKeyCredentialRequest
import androidx.credentials.CreatePublicKeyCredentialResponse
import androidx.credentials.CredentialManager
import androidx.credentials.exceptions.CreateCredentialCancellationException
import androidx.credentials.exceptions.CreateCredentialException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.ApiException
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.domain.PasskeyOptions
import org.pjstatecm.graceride.ui.SecureScreenEffect
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.CalloutBanner
import org.pjstatecm.graceride.ui.components.GraceRideWordmark
import org.pjstatecm.graceride.ui.components.InlineButtonSpinner
import org.pjstatecm.graceride.ui.theme.Spacing
import org.pjstatecm.graceride.ui.theme.graceRidePrimaryButtonColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ResetPasskeyScreen(
    container: AppContainer,
    token: String,
    onBackToLogin: () -> Unit,
) {
    SecureScreenEffect()
    val context = LocalContext.current
    val resources = LocalResources.current
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var done by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.reset_passkey_title)) },
                navigationIcon = {
                    IconButton(onClick = onBackToLogin) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.common_back),
                        )
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
            )
        },
        containerColor = MaterialTheme.colorScheme.background,
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Spacing.md, vertical = Spacing.md),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = 560.dp).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(Spacing.sm),
            ) {
                GraceRideWordmark()
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column(
                        Modifier.padding(Spacing.sm),
                        verticalArrangement = Arrangement.spacedBy(Spacing.sm),
                    ) {
                        if (done) {
                            CalloutBanner(
                                icon = Icons.Outlined.CheckCircle,
                                text = stringResource(R.string.reset_passkey_done_desc),
                                containerColor = MaterialTheme.colorScheme.primaryContainer,
                                contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                            )
                            Button(
                                onClick = onBackToLogin,
                                colors = graceRidePrimaryButtonColors(),
                                modifier = Modifier.fillMaxWidth().height(50.dp),
                            ) {
                                Text(stringResource(R.string.reset_passkey_go_login))
                            }
                        } else {
                            Text(
                                stringResource(R.string.reset_passkey_heading),
                                style = MaterialTheme.typography.titleMedium,
                            )
                            Text(
                                stringResource(R.string.reset_passkey_desc),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            error?.let { msg ->
                                CalloutBanner(
                                    icon = Icons.Outlined.WarningAmber,
                                    text = msg,
                                    containerColor = MaterialTheme.colorScheme.errorContainer,
                                    contentColor = MaterialTheme.colorScheme.onErrorContainer,
                                )
                            }
                            Button(
                                onClick = {
                                    if (busy) return@Button
                                    UiHaptics.confirm(view)
                                    busy = true
                                    error = null
                                    scope.launch {
                                        try {
                                            val start = container.publicFlow.passkeyResetStart(token)
                                            val req = CreatePublicKeyCredentialRequest(
                                                PasskeyOptions.publicKey(start.options).toString(),
                                            )
                                            val res = CredentialManager.create(context).createCredential(context, req)
                                            val cred = res as? CreatePublicKeyCredentialResponse
                                                ?: throw IllegalStateException("Unexpected passkey response")
                                            container.publicFlow.passkeyResetFinish(
                                                challengeId = start.challenge_id,
                                                token = token,
                                                credentialJson = cred.registrationResponseJson,
                                            )
                                            done = true
                                        } catch (_: CreateCredentialCancellationException) {
                                            // User cancelled the system prompt cleanly.
                                        } catch (e: CreateCredentialException) {
                                            error = e.message ?: resources.getString(R.string.reset_passkey_failed)
                                        } catch (e: ApiException) {
                                            error = e.message
                                        } catch (e: CancellationException) {
                                            throw e
                                        } catch (e: Exception) {
                                            error = e.message ?: resources.getString(R.string.reset_passkey_failed)
                                        } finally {
                                            busy = false
                                        }
                                    }
                                },
                                enabled = !busy,
                                colors = graceRidePrimaryButtonColors(),
                                modifier = Modifier.fillMaxWidth().height(50.dp),
                            ) {
                                if (busy) {
                                    InlineButtonSpinner()
                                } else {
                                    Icon(Icons.Outlined.Key, contentDescription = null, modifier = Modifier.size(18.dp))
                                    Spacer(Modifier.width(Spacing.xs))
                                    Text(stringResource(R.string.reset_passkey_cta))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

package org.pjstatecm.graceride.ui.screens.login

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.HourglassTop
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.ui.UiHaptics
import org.pjstatecm.graceride.ui.components.InlineButtonSpinner
import org.pjstatecm.graceride.ui.components.PendingChecklistCard
import org.pjstatecm.graceride.ui.theme.Spacing

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PendingScreen(container: AppContainer) {
    val lifecycleOwner = LocalLifecycleOwner.current
    val isOnline by container.networkMonitor.isOnline.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    var refreshing by remember { mutableStateOf(false) }
    var signingOut by remember { mutableStateOf(false) }
    val authState by container.auth.state.collectAsStateWithLifecycle()
    val pendingMe = (authState as? org.pjstatecm.graceride.data.repo.AuthState.Pending)?.me

    // Poll gently while foregrounded and online to pick up staff approval.
    LaunchedEffect(lifecycleOwner, isOnline) {
        if (!isOnline) return@LaunchedEffect
        lifecycleOwner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                delay(30_000)
                container.auth.refresh()
            }
        }
    }

    val refreshAction: () -> Unit = {
        if (!refreshing && !signingOut) {
            UiHaptics.tick(view)
            refreshing = true
            scope.launch {
                try {
                    container.auth.refresh()
                } finally {
                    refreshing = false
                }
            }
        }
    }

    Surface(
        color = MaterialTheme.colorScheme.background,
        modifier = Modifier.fillMaxSize(),
    ) {
        PullToRefreshBox(
            isRefreshing = refreshing,
            onRefresh = refreshAction,
            modifier = Modifier.fillMaxSize(),
        ) {
            Column(
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .displayCutoutPadding()
                    .padding(horizontal = Spacing.md, vertical = Spacing.md),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Column(
                    Modifier.widthIn(max = 560.dp).fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    OutlinedCard(Modifier.fillMaxWidth()) {
                        Column(
                            Modifier.fillMaxWidth().padding(Spacing.md),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(Spacing.xs),
                        ) {
                            Surface(
                                color = MaterialTheme.colorScheme.primaryContainer,
                                shape = CircleShape,
                                modifier = Modifier.size(64.dp),
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Icon(
                                        Icons.Outlined.HourglassTop,
                                        contentDescription = null,
                                        tint = MaterialTheme.colorScheme.primary,
                                        modifier = Modifier.size(30.dp),
                                    )
                                }
                            }
                            Text(
                                stringResource(R.string.pending_title),
                                style = MaterialTheme.typography.headlineSmall,
                                color = MaterialTheme.colorScheme.onSurface,
                                modifier = Modifier.padding(top = Spacing.xs),
                            )
                            Text(
                                stringResource(R.string.pending_body),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                textAlign = TextAlign.Center,
                            )
                            Button(
                                onClick = refreshAction,
                                enabled = !refreshing && !signingOut,
                                modifier = Modifier.fillMaxWidth().padding(top = Spacing.sm).height(50.dp),
                            ) {
                                if (refreshing) {
                                    InlineButtonSpinner()
                                } else {
                                    Text(stringResource(R.string.common_refresh))
                                }
                            }
                        }
                    }
                    if (pendingMe != null) {
                        PendingChecklistCard(
                            me = pendingMe,
                            modifier = Modifier.padding(top = Spacing.sm),
                        )
                    }
                    TextButton(
                        onClick = {
                            if (!signingOut && !refreshing) {
                                UiHaptics.tick(view)
                                signingOut = true
                                scope.launch {
                                    try {
                                        container.auth.logout()
                                    } finally {
                                        signingOut = false
                                    }
                                }
                            }
                        },
                        enabled = !signingOut && !refreshing,
                        modifier = Modifier.padding(top = Spacing.sm).defaultMinSize(minHeight = 48.dp),
                    ) {
                        Text(stringResource(R.string.profile_logout))
                    }
                }
            }
        }
    }
}

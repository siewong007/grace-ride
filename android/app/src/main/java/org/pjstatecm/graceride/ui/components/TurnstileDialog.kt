package org.pjstatecm.graceride.ui.components

import android.annotation.SuppressLint
import android.webkit.JavascriptInterface
import android.webkit.WebResourceResponse
import android.webkit.WebView
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.DialogProperties
import androidx.core.net.toUri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.ui.theme.Spacing
import java.util.concurrent.atomic.AtomicBoolean

private val TURNSTILE_SITE_KEY_RE = Regex("^[A-Za-z0-9_-]{1,128}$")

internal fun isValidTurnstileSiteKey(siteKey: String): Boolean =
    TURNSTILE_SITE_KEY_RE.matches(siteKey)

internal val ALLOWED_TURNSTILE_ACTIONS = setOf(
    "passkey_login",
    "password_login",
    "password_reset",
    "biometric_login",
    "recovery_request",
    "invite_accept",
    "visitor_claim",
)

/**
 * Reusable Cloudflare Turnstile challenge dialog shared by Login, Account Recovery,
 * Invite acceptance, and Visitor Pass claiming.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun TurnstileDialog(
    siteKey: String,
    baseUrl: String,
    action: String,
    onToken: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val safeAction = if (action in ALLOWED_TURNSTILE_ACTIONS) action else "passkey_login"
    val validKey = remember(siteKey) { isValidTurnstileSiteKey(siteKey) }
    val locales = LocalConfiguration.current.locales
    val locale = if (!locales.isEmpty) locales[0] else null
    val bg = MaterialTheme.colorScheme.background
    val darkTheme = (0.2126f * bg.red + 0.7152f * bg.green + 0.0722f * bg.blue) < 0.5f
    val cfTheme = if (darkTheme) "dark" else "light"
    val cfLang = remember(locale) {
        if (locale?.language?.startsWith("zh", ignoreCase = true) == true) "zh-cn" else "en"
    }
    var loadError by remember(siteKey) { mutableStateOf(!validKey) }
    var widgetReady by remember(siteKey) { mutableStateOf(false) }
    val currentOnToken by rememberUpdatedState(onToken)
    val tokenSubmitted = remember(siteKey, loadError) { AtomicBoolean(false) }
    val webViewHolder = remember { arrayOfNulls<WebView>(1) }
    val scope = rememberCoroutineScope()
    DisposableEffect(loadError) {
        onDispose {
            webViewHolder[0]?.let { wv ->
                runCatching {
                    wv.removeJavascriptInterface("GraceTurnstile")
                    wv.stopLoading()
                    wv.loadUrl("about:blank")
                    wv.destroy()
                }
            }
            webViewHolder[0] = null
        }
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = Spacing.md)
            .widthIn(max = 420.dp),
        title = { Text(stringResource(R.string.login_turnstile_title)) },
        text = {
            if (loadError || !validKey) {
                Text(
                    stringResource(R.string.login_turnstile_error),
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyMedium,
                )
            } else {
                Box(
                    modifier = Modifier.fillMaxWidth().height(120.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    AndroidView(
                        modifier = Modifier.fillMaxWidth().height(120.dp),
                        factory = { ctx ->
                            runCatching {
                                WebView(ctx).apply {
                                    setBackgroundColor(android.graphics.Color.TRANSPARENT)
                                    val baseOrigin = runCatching {
                                        val parsed = baseUrl.toUri()
                                        val scheme = parsed.scheme?.lowercase()
                                        val host = parsed.host?.lowercase()
                                        if ((scheme == "https" || scheme == "http") && !host.isNullOrBlank()) {
                                            scheme to host
                                        } else {
                                            null
                                        }
                                    }.getOrNull()
                                    val safeBaseUrl = if (baseOrigin != null) baseUrl else "https://graceride.saliminn.my/"
                                    settings.javaScriptEnabled = true
                                    settings.domStorageEnabled = true
                                    settings.allowFileAccess = false
                                    settings.allowContentAccess = false
                                    settings.javaScriptCanOpenWindowsAutomatically = false
                                    settings.setSupportMultipleWindows(false)
                                    webViewClient = object : android.webkit.WebViewClient() {
                                        override fun shouldOverrideUrlLoading(
                                            view: WebView?,
                                            request: android.webkit.WebResourceRequest?,
                                        ): Boolean {
                                            val u = request?.url ?: return true
                                            val scheme = u.scheme?.lowercase()
                                            val host = u.host?.lowercase()
                                            val isCloudflare = scheme == "https" && host == "challenges.cloudflare.com"
                                            val isBase = baseOrigin != null && scheme == baseOrigin.first && host == baseOrigin.second
                                            return !(isCloudflare || isBase)
                                        }

                                        override fun onReceivedError(
                                            view: WebView?,
                                            request: android.webkit.WebResourceRequest?,
                                            error: android.webkit.WebResourceError?,
                                        ) {
                                            if (request?.isForMainFrame == true) {
                                                scope.launch(Dispatchers.Main.immediate) { loadError = true }
                                            }
                                        }

                                        override fun onReceivedHttpError(
                                            view: WebView?,
                                            request: android.webkit.WebResourceRequest?,
                                            errorResponse: WebResourceResponse?,
                                        ) {
                                            if (request?.isForMainFrame == true && (errorResponse?.statusCode ?: 0) >= 400) {
                                                scope.launch(Dispatchers.Main.immediate) { loadError = true }
                                            }
                                        }
                                    }
                                    addJavascriptInterface(
                                        object {
                                            @JavascriptInterface
                                            fun onReady() {
                                                scope.launch(Dispatchers.Main.immediate) { widgetReady = true }
                                            }

                                            @JavascriptInterface
                                            fun onToken(token: String) {
                                                if (tokenSubmitted.compareAndSet(false, true)) {
                                                    scope.launch(Dispatchers.Main.immediate) { currentOnToken(token) }
                                                }
                                            }

                                            @JavascriptInterface
                                            fun onError(@Suppress("UNUSED_PARAMETER") reason: String?) {
                                                scope.launch(Dispatchers.Main.immediate) { loadError = true }
                                            }
                                        },
                                        "GraceTurnstile",
                                    )
                                    val html = """
                                        <!doctype html>
                                        <html>
                                        <head>
                                          <meta name="viewport" content="width=device-width,initial-scale=1"/>
                                          <script>
                                            var loadTimer = setTimeout(function() {
                                              if (!window.turnstile && window.GraceTurnstile) {
                                                window.GraceTurnstile.onError('load_timeout');
                                              }
                                            }, 10000);
                                            function onLoadTurnstile() {
                                              clearTimeout(loadTimer);
                                              if (!window.turnstile) {
                                                if (window.GraceTurnstile) window.GraceTurnstile.onError('missing_turnstile');
                                                return;
                                              }
                                              if (window.GraceTurnstile) window.GraceTurnstile.onReady();
                                              window.turnstile.render('#cf-turnstile', {
                                                sitekey: '$siteKey',
                                                action: '$safeAction',
                                                theme: '$cfTheme',
                                                language: '$cfLang',
                                                size: 'flexible',
                                                callback: function(token) {
                                                  if (window.GraceTurnstile && token) {
                                                    window.GraceTurnstile.onToken(token);
                                                  }
                                                },
                                                'error-callback': function(code) {
                                                  if (window.GraceTurnstile) window.GraceTurnstile.onError(String(code || 'error'));
                                                },
                                                'expired-callback': function() {
                                                  if (window.GraceTurnstile) window.GraceTurnstile.onError('expired');
                                                },
                                                'timeout-callback': function() {
                                                  if (window.GraceTurnstile) window.GraceTurnstile.onError('timeout');
                                                }
                                              });
                                            }
                                          </script>
                                          <script src="https://challenges.cloudflare.com/turnstile/v0/api.js?onload=onLoadTurnstile&render=explicit" async defer onerror="clearTimeout(loadTimer);if(window.GraceTurnstile){window.GraceTurnstile.onError('script_error');}"></script>
                                        </head>
                                        <body style="margin:0;background:transparent;display:flex;justify-content:center;align-items:center;min-height:96px;">
                                          <div id="cf-turnstile" style="width:100%;"></div>
                                        </body>
                                        </html>
                                    """.trimIndent()
                                    loadDataWithBaseURL(safeBaseUrl, html, "text/html", "UTF-8", null)
                                    webViewHolder[0] = this
                                }
                            }.getOrElse {
                                scope.launch(Dispatchers.Main.immediate) { loadError = true }
                                android.view.View(ctx)
                            }
                        },
                    )
                    if (!widgetReady) {
                        CircularProgressIndicator()
                    }
                }
            }
        },
        confirmButton = {
            if (loadError && validKey) {
                TextButton(onClick = {
                    widgetReady = false
                    loadError = false
                }) {
                    Text(stringResource(R.string.common_retry))
                }
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.common_cancel))
            }
        },
    )
}

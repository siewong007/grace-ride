package org.pjstatecm.graceride.ui.shell

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.view.WindowManager
import android.webkit.DownloadListener
import android.webkit.GeolocationPermissions
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.net.toUri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.Request
import org.pjstatecm.graceride.BuildConfig
import org.pjstatecm.graceride.R
import org.pjstatecm.graceride.data.api.runSuspendCatching
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.platform.ExportShare
import org.pjstatecm.graceride.platform.findFragmentActivity
import org.pjstatecm.graceride.platform.scanQrCode
import org.pjstatecm.graceride.service.LiveTripLocationService
import org.pjstatecm.graceride.ui.Routes
import org.pjstatecm.graceride.ui.openInWebApp
import org.pjstatecm.graceride.ui.theme.Spacing
import org.pjstatecm.graceride.ui.theme.graceRidePrimaryButtonColors
import java.util.WeakHashMap
import java.util.concurrent.atomic.AtomicReference

private object SecureWindowRegistry {
    private val ownersByWindow = WeakHashMap<android.view.Window, MutableSet<String>>()

    @Synchronized
    fun setSecure(window: android.view.Window?, owner: String, enabled: Boolean) {
        if (window == null) return
        val owners = ownersByWindow.getOrPut(window) { LinkedHashSet() }
        if (enabled) {
            owners.add(owner)
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            owners.remove(owner)
            if (owners.isEmpty()) {
                ownersByWindow.remove(window)
                window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            }
        }
    }
}

/**
 * Security-hardened WebView shell hosting the authenticated Grace Ride React PWA while delegating
 * OS-level capabilities (background live GPS, notifications, biometrics, downloads, QR scan,
 * widgets) through [GraceRideNativeBridge].
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun GraceRideWebShell(
    container: AppContainer,
    initialPath: String = Routes.HOME,
    pendingDeepLink: MutableStateFlow<String?>? = null,
    pendingNotifItemId: MutableStateFlow<Long?>? = null,
    isPublicRoute: Boolean = false,
    onBackToLogin: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val webViewRef = remember { arrayOfNulls<WebView>(1) }
    val currentUrlRef = remember { AtomicReference<String?>(null) }
    var canGoBack by remember { mutableStateOf(false) }
    var progress by remember { mutableIntStateOf(0) }
    var loadError by remember { mutableStateOf(false) }

    val pendingFileCallback = remember { arrayOfNulls<ValueCallback<Array<Uri>>>(1) }
    val fileChooserLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { res ->
        val cb = pendingFileCallback[0]
        pendingFileCallback[0] = null
        val uris = WebChromeClient.FileChooserParams.parseResult(res.resultCode, res.data)
            ?: if (res.resultCode == Activity.RESULT_OK) {
                res.data?.clipData?.let { clip ->
                    Array(clip.itemCount) { idx -> clip.getItemAt(idx).uri }
                        .takeIf { it.isNotEmpty() }
                }
            } else {
                null
            }
        cb?.onReceiveValue(uris)
    }

    val pendingPermCallback = remember { arrayOfNulls<(Boolean) -> Unit>(1) }
    val locationPermLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        val granted = grants[Manifest.permission.ACCESS_FINE_LOCATION] == true ||
            grants[Manifest.permission.ACCESS_COARSE_LOCATION] == true
        val cb = pendingPermCallback[0]
        pendingPermCallback[0] = null
        cb?.invoke(granted)
    }

    val safeInitialPath = remember(initialPath) {
        Routes.sanitizePathWithQuery(initialPath) ?: Routes.HOME
    }

    BackHandler(enabled = canGoBack || (isPublicRoute && onBackToLogin != null)) {
        val wv = webViewRef[0]
        if (wv != null && wv.canGoBack()) {
            wv.goBack()
        } else if (isPublicRoute) {
            onBackToLogin?.invoke()
        }
    }

    LaunchedEffect(pendingDeepLink) {
        val flow = pendingDeepLink ?: return@LaunchedEffect
        flow.collect { link ->
            if (link == null) return@collect
            flow.value = null
            val itemId = pendingNotifItemId?.value
            if (pendingNotifItemId != null) pendingNotifItemId.value = null
            val clean = Routes.sanitizePathWithQuery(link) ?: return@collect
            if (isPublicRoute && !Routes.isPublicPath(clean)) return@collect
            if (itemId != null && itemId > 0L) {
                container.appScope.launch {
                    runSuspendCatching {
                        val res = container.community.readOne(itemId)
                        container.auth.updateUnread(res.unread)
                    }
                }
            }
            val targetUrl = container.webUrl(clean)
            if (WebSessionCookieBridge.isAllowedShellOrigin(targetUrl, container.baseUrl, BuildConfig.DEBUG)) {
                loadError = false
                webViewRef[0]?.loadUrl(targetUrl)
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            SecureWindowRegistry.setSecure(context.findFragmentActivity()?.window, "webshell", false)
            pendingFileCallback[0]?.onReceiveValue(null)
            pendingFileCallback[0] = null
            pendingPermCallback[0] = null
            webViewRef[0]?.let { wv ->
                runCatching {
                    wv.removeJavascriptInterface(GraceRideNativeBridge.BRIDGE_NAME)
                    wv.stopLoading()
                    wv.destroy()
                }
            }
            webViewRef[0] = null
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding()
            .navigationBarsPadding()
            .displayCutoutPadding()
            .imePadding(),
    ) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
                WebView(ctx).apply {
                    setBackgroundColor(android.graphics.Color.TRANSPARENT)
                    settings.apply {
                        javaScriptEnabled = true
                        domStorageEnabled = true
                        databaseEnabled = true
                        allowFileAccess = false
                        allowContentAccess = false
                        javaScriptCanOpenWindowsAutomatically = false
                        setSupportMultipleWindows(false)
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                            safeBrowsingEnabled = true
                        }
                        mixedContentMode = if (BuildConfig.DEBUG) {
                            WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                        } else {
                            WebSettings.MIXED_CONTENT_NEVER_ALLOW
                        }
                        userAgentString = "$userAgentString GraceRideAndroid/${BuildConfig.VERSION_NAME}"
                    }

                    val bridge = GraceRideNativeBridge(
                        context = ctx,
                        container = container,
                        currentUrlProvider = { currentUrlRef.get() },
                        onRequestLocationPermission = { cb ->
                            pendingPermCallback[0] = cb
                            locationPermLauncher.launch(
                                arrayOf(
                                    Manifest.permission.ACCESS_FINE_LOCATION,
                                    Manifest.permission.ACCESS_COARSE_LOCATION,
                                ),
                            )
                        },
                        onOpenQrScanner = { callbackId ->
                            scope.launch {
                                val scanned = runCatching { scanQrCode(ctx) }.getOrNull()
                                val payloadJson = buildJsonObject {
                                    put("callbackId", callbackId)
                                    put("value", scanned)
                                }.toString()
                                val wv = webViewRef[0]
                                if (wv != null && WebSessionCookieBridge.isAllowedShellOrigin(
                                        currentUrlRef.get(),
                                        container.baseUrl,
                                        BuildConfig.DEBUG,
                                    )
                                ) {
                                    wv.evaluateJavascript(
                                        "window.dispatchEvent(new CustomEvent('gr:native-qr',{detail:$payloadJson}));",
                                        null,
                                    )
                                }
                            }
                        },
                        onSetFlagSecure = { enabled ->
                            val act = ctx.findFragmentActivity() ?: return@GraceRideNativeBridge
                            SecureWindowRegistry.setSecure(act.window, "webshell", enabled)
                        },
                    )
                    addJavascriptInterface(bridge, GraceRideNativeBridge.BRIDGE_NAME)

                    webViewClient = object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(
                            view: WebView?,
                            request: WebResourceRequest?,
                        ): Boolean {
                            val target = request?.url?.toString() ?: return true
                            if (WebSessionCookieBridge.isAllowedShellOrigin(
                                    target,
                                    container.baseUrl,
                                    BuildConfig.DEBUG,
                                )
                            ) {
                                return false
                            }
                            if (request.isForMainFrame) {
                                bridge.openExternalUri(target)
                            }
                            return true
                        }

                        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                            currentUrlRef.set(url)
                            loadError = false
                            canGoBack = view?.canGoBack() == true
                        }

                        override fun doUpdateVisitedHistory(
                            view: WebView?,
                            url: String?,
                            isReload: Boolean,
                        ) {
                            currentUrlRef.set(url)
                            canGoBack = view?.canGoBack() == true
                        }

                        override fun onPageFinished(view: WebView?, url: String?) {
                            currentUrlRef.set(url)
                            canGoBack = view?.canGoBack() == true
                            progress = 100
                            if (WebSessionCookieBridge.isAllowedShellOrigin(
                                    url,
                                    container.baseUrl,
                                    BuildConfig.DEBUG,
                                )
                            ) {
                                container.appScope.launch {
                                    WebSessionCookieBridge.syncWebViewToJar(container.baseUrl, container.cookieJar)
                                }
                            }
                        }

                        override fun onReceivedError(
                            view: WebView?,
                            request: WebResourceRequest?,
                            error: WebResourceError?,
                        ) {
                            if (request?.isForMainFrame == true) {
                                loadError = true
                            }
                        }
                    }

                    webChromeClient = object : WebChromeClient() {
                        override fun onProgressChanged(view: WebView?, newProgress: Int) {
                            progress = newProgress.coerceIn(0, 100)
                        }

                        override fun onGeolocationPermissionsShowPrompt(
                            origin: String?,
                            callback: GeolocationPermissions.Callback?,
                        ) {
                            val allowedOrigin = WebSessionCookieBridge.isAllowedShellOrigin(
                                origin,
                                container.baseUrl,
                                BuildConfig.DEBUG,
                            )
                            if (!allowedOrigin || callback == null) {
                                callback?.invoke(origin, false, false)
                                return
                            }
                            if (LiveTripLocationService.hasLocationPermission(ctx)) {
                                callback.invoke(origin, true, false)
                                return
                            }
                            pendingPermCallback[0]?.invoke(false)
                            pendingPermCallback[0] = { granted ->
                                callback.invoke(origin, granted, false)
                            }
                            locationPermLauncher.launch(
                                arrayOf(
                                    Manifest.permission.ACCESS_FINE_LOCATION,
                                    Manifest.permission.ACCESS_COARSE_LOCATION,
                                ),
                            )
                        }

                        override fun onShowFileChooser(
                            webView: WebView?,
                            filePathCallback: ValueCallback<Array<Uri>>?,
                            fileChooserParams: FileChooserParams?,
                        ): Boolean {
                            pendingFileCallback[0]?.onReceiveValue(null)
                            pendingFileCallback[0] = filePathCallback
                            val chooserIntent: Intent = fileChooserParams?.createIntent()
                                ?: Intent(Intent.ACTION_GET_CONTENT).apply {
                                    addCategory(Intent.CATEGORY_OPENABLE)
                                    type = "*/*"
                                }
                            return runCatching {
                                fileChooserLauncher.launch(chooserIntent)
                                true
                            }.getOrElse {
                                pendingFileCallback[0]?.onReceiveValue(null)
                                pendingFileCallback[0] = null
                                false
                            }
                        }
                    }

                    setDownloadListener(
                        DownloadListener { url, _, contentDisposition, mimeType, _ ->
                            if (!WebSessionCookieBridge.isAllowedShellOrigin(url, container.baseUrl, BuildConfig.DEBUG)) {
                                if (url != null) openInWebApp(ctx, url)
                                return@DownloadListener
                            }
                            scope.launch {
                                val bytesAndName = withContext(Dispatchers.IO) {
                                    runCatching {
                                        WebSessionCookieBridge.syncWebViewToJar(container.baseUrl, container.cookieJar)
                                        val req = Request.Builder().url(url).get().build()
                                        container.okHttp.newCall(req).execute().use { resp ->
                                            if (!resp.isSuccessful) return@runCatching null
                                            if (!WebSessionCookieBridge.isAllowedShellOrigin(
                                                    resp.request.url.toString(),
                                                    container.baseUrl,
                                                    BuildConfig.DEBUG,
                                                )
                                            ) {
                                                return@runCatching null
                                            }
                                            val contentLength = resp.body.contentLength()
                                            if (contentLength > MAX_SHELL_DOWNLOAD_BYTES) {
                                                return@runCatching null
                                            }
                                            val body = resp.body.bytes()
                                            if (body.size.toLong() > MAX_SHELL_DOWNLOAD_BYTES) {
                                                return@runCatching null
                                            }
                                            val cdName = contentDisposition
                                                ?.substringAfter("filename=", "")
                                                ?.substringBefore(';')
                                                ?.trim('"', '\'', ' ')
                                                ?.substringAfterLast('/')
                                                ?.substringAfterLast('\\')
                                                ?.replace("..", "")
                                                ?.trim()
                                                ?.takeIf { it.isNotBlank() }
                                            val fallbackName = (url.toUri().lastPathSegment ?: "export")
                                                .substringAfterLast('/')
                                                .substringAfterLast('\\')
                                                .replace("..", "")
                                                .trim()
                                                .ifBlank { "export" }
                                            Triple(
                                                cdName ?: fallbackName,
                                                mimeType ?: "application/octet-stream",
                                                body,
                                            )
                                        }
                                    }.getOrNull()
                                } ?: return@launch
                                ExportShare.writeAndShareFile(
                                    context = ctx,
                                    filename = bytesAndName.first,
                                    mimeType = bytesAndName.second,
                                    bytes = bytesAndName.third,
                                )
                            }
                        },
                    )

                    WebSessionCookieBridge.syncJarToWebView(container.baseUrl, container.cookieJar)
                    val initialUrl = container.webUrl(safeInitialPath)
                    currentUrlRef.set(initialUrl)
                    loadUrl(initialUrl)
                    webViewRef[0] = this
                }
            },
        )

        if (progress in 1..99 && !loadError) {
            LinearProgressIndicator(
                progress = { progress / 100f },
                modifier = Modifier.fillMaxWidth().height(2.dp).align(Alignment.TopCenter),
            )
        }

        if (loadError) {
            Surface(
                color = MaterialTheme.colorScheme.background,
                modifier = Modifier.fillMaxSize(),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(Spacing.md),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Column(
                        modifier = Modifier.widthIn(max = 420.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(Spacing.sm),
                    ) {
                        Icon(
                            Icons.Outlined.CloudOff,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(
                            stringResource(R.string.shell_offline_title),
                            style = MaterialTheme.typography.titleMedium,
                            textAlign = TextAlign.Center,
                        )
                        Text(
                            stringResource(R.string.shell_offline_body),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                        )
                        Button(
                            onClick = {
                                loadError = false
                                val wv = webViewRef[0]
                                if (wv != null) {
                                    wv.reload()
                                }
                            },
                            colors = graceRidePrimaryButtonColors(),
                            modifier = Modifier.fillMaxWidth().height(48.dp),
                        ) {
                            Text(stringResource(R.string.common_retry))
                        }
                        if (isPublicRoute && onBackToLogin != null) {
                            OutlinedButton(
                                onClick = onBackToLogin,
                                modifier = Modifier.fillMaxWidth().height(48.dp),
                            ) {
                                Text(stringResource(R.string.common_back))
                            }
                        } else if (!isPublicRoute) {
                            OutlinedButton(
                                onClick = {
                                    scope.launch {
                                        WebSessionCookieBridge.clearWebViewSessionSuspend()
                                        container.auth.logout()
                                    }
                                },
                                modifier = Modifier.fillMaxWidth().height(48.dp),
                            ) {
                                Text(stringResource(R.string.profile_logout))
                            }
                        }
                        Spacer(Modifier.height(Spacing.xs))
                    }
                }
            }
        }
    }
}

private const val MAX_SHELL_DOWNLOAD_BYTES = 25L * 1024L * 1024L

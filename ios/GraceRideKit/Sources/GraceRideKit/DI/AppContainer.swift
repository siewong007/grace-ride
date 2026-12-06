import Foundation
import Observation

public enum ThemeMode: String, CaseIterable, Sendable {
    case system
    case light
    case dark
}

public enum AppContainerError: Error, LocalizedError, Sendable {
    case releaseOverrideNotAllowed
    case invalidServerURL

    public var errorDescription: String? {
        switch self {
        case .releaseOverrideNotAllowed:
            return "Server URL override is only available in debug builds"
        case .invalidServerURL:
            return "Enter a valid http:// or https:// server URL."
        }
    }
}

@MainActor
@Observable
public final class AppContainer {
    public static let productionBaseURLString = "https://graceride.saliminn.my/"
    public static let debugDefaultBaseURLString = "http://127.0.0.1:8080/"
    public static let clearImageCacheNotification = Notification.Name("org.pjstatecm.graceride.clearImageCache")

    public let secureStore: SecureStore
    public let cookieJar: PersistentCookieJar
    public let authEvents: AuthEventBus
    public let offlineCache: OfflineCache
    public let networkMonitor: NetworkMonitor
    public let apiProvider: ApiProvider
    public let auth: AuthRepository
    public let rides: RidesRepository
    public let events: EventsRepository
    public let shares: SharesRepository
    public let community: CommunityRepository
    public let publicFlows: PublicFlowsRepository
    public let family: FamilyRepository
    public let finance: FinanceRepository
    public let helpAndReports: HelpAndReportsRepository
    public let recovery: RecoveryRepository
    public let offlineQueue: OfflineActionQueue
    public let realtimeStream: RealtimeStreamClient
    public let widgetUserDefaults: UserDefaults?

    private final class DefaultsBox: @unchecked Sendable {
        let defaults: UserDefaults?
        init(_ defaults: UserDefaults?) { self.defaults = defaults }
    }

    public let debugMode: Bool

    public var isLiveLocationSharing: Bool = false
    public var codes: PublicCodesResp?
    public var features: [String: Bool] = [:]
    public var appLockBiometricsEnabled: Bool {
        didSet {
            uiDefaults?.set(appLockBiometricsEnabled ? "1" : "0", forKey: "gr_biometric_app_lock")
        }
    }
    public var onStopLiveLocation: (@MainActor (_ notifyServer: Bool) -> Void)?
    public var onSessionCleared: (@MainActor () -> Void)?
    public var onSessionLocked: (@MainActor () -> Void)?
    public var onWidgetChanged: (@MainActor () -> Void)?
    public var onNotifySurfaced: (@MainActor ([NotificationItem]) -> Void)?

    private let uiDefaults: UserDefaults?
    private let sessionConfig: URLSessionConfiguration?
    private var currentHttpClient: HTTPClient!
    private var authEventTask: Task<Void, Never>?
    private var networkQueueTask: Task<Void, Never>?

    public var lang: String {
        didSet {
            let norm = lang.hasPrefix("zh") ? "zh" : "en"
            if lang != norm { lang = norm; return }
            uiDefaults?.set(norm, forKey: "gr_lang")
            widgetUserDefaults?.set(norm, forKey: "gr_lang")
            secureStore.putString("lang", norm)
        }
    }

    public var themeMode: ThemeMode {
        didSet {
            uiDefaults?.set(themeMode.rawValue, forKey: "gr_theme_mode")
            secureStore.putString("theme_mode", themeMode.rawValue)
        }
    }

    public var serverSeasonalTheme: SeasonalTheme {
        didSet {
            uiDefaults?.set(serverSeasonalTheme.rawValue, forKey: "gr_server_seasonal_theme")
            secureStore.putString("server_seasonal_theme", serverSeasonalTheme.rawValue)
        }
    }

    public var seasonalEffectsEnabled: Bool {
        didSet {
            uiDefaults?.set(seasonalEffectsEnabled ? "1" : "0", forKey: "gr_seasonal_effects")
            secureStore.putString("seasonal_effects", seasonalEffectsEnabled ? "1" : "0")
        }
    }

    public var seasonalBurstDate: Date?

    public func triggerSeasonalBurst() {
        seasonalBurstDate = Date()
    }

    public var effectiveSeasonalTheme: SeasonalTheme {
        seasonalEffectsEnabled ? serverSeasonalTheme : .normal
    }

    public func applyServerSeasonalTheme(_ raw: String) {
        let parsed = SeasonalTheme.parse(raw)
        let changed = serverSeasonalTheme != parsed
        serverSeasonalTheme = parsed
        if changed && parsed != .normal {
            triggerSeasonalBurst()
        }
    }

    public func refreshSeasonalTheme() async {
        if let dto = try? await api.getTheme() {
            applyServerSeasonalTheme(dto.seasonalTheme)
        }
    }

    public func refreshCodesAndFeatures() async {
        async let fetchedCodes = api.codes()
        async let fetchedFeatures = api.features()
        if let c = try? await fetchedCodes {
            self.codes = c
        }
        if let f = try? await fetchedFeatures {
            self.features = f.features
        }
    }

    public func activeCodeItems(_ groupKey: String) -> [PublicCodeItem] {
        (codes?.items[groupKey] ?? [])
            .filter(\.isActive)
            .sorted { $0.sortOrder < $1.sortOrder }
    }

    public func isFeatureEnabled(_ flagKey: String, defaultValue: Bool = true) -> Bool {
        features[flagKey] ?? defaultValue
    }

    public private(set) var baseURLString: String

    public var baseURL: URL {
        URL(string: baseURLString) ?? URL(string: Self.productionBaseURLString)!
    }

    public var api: any GraceRideAPIProtocol { apiProvider.get() }
    public var httpClient: HTTPClient { currentHttpClient }

    public init(
        secureStore: SecureStore? = nil,
        offlineCache: OfflineCache? = nil,
        networkMonitor: NetworkMonitor? = nil,
        uiDefaults: UserDefaults? = .standard,
        widgetUserDefaults: UserDefaults? = UserDefaults(suiteName: WidgetSnapshotStore.appGroupSuiteName),
        urlSessionConfiguration: URLSessionConfiguration? = nil,
        apiOverride: (any GraceRideAPIProtocol)? = nil,
        debugMode: Bool? = nil,
        initialBaseURL: String? = nil,
        uptimeProvider: @escaping @Sendable () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }
    ) {
        let isDebug: Bool
        if let debugMode {
            isDebug = debugMode
        } else {
            #if DEBUG
            isDebug = true
            #else
            isDebug = false
            #endif
        }
        self.debugMode = isDebug

        let store = secureStore ?? KeychainSecureStore()
        let jar = PersistentCookieJar(store: store)
        let bus = AuthEventBus()
        self.secureStore = store
        self.cookieJar = jar
        self.authEvents = bus
        self.offlineCache = offlineCache ?? OfflineCache(cacheDir: OfflineCache.defaultCacheDirectory(), secureStore: store)
        self.networkMonitor = networkMonitor ?? NetworkMonitor(startMonitoring: true)
        self.uiDefaults = uiDefaults
        self.widgetUserDefaults = widgetUserDefaults
        self.sessionConfig = urlSessionConfiguration

        let devicePref = Locale.preferredLanguages.first?.hasPrefix("zh") == true ? "zh" : "en"
        let savedLang = uiDefaults?.string(forKey: "gr_lang") ?? store.getString("lang") ?? devicePref
        self.lang = savedLang.hasPrefix("zh") ? "zh" : "en"

        let savedThemeRaw = uiDefaults?.string(forKey: "gr_theme_mode") ?? store.getString("theme_mode") ?? "system"
        self.themeMode = ThemeMode(rawValue: savedThemeRaw) ?? .system

        let savedSeasonRaw = uiDefaults?.string(forKey: "gr_server_seasonal_theme") ?? store.getString("server_seasonal_theme")
        self.serverSeasonalTheme = SeasonalTheme.parse(savedSeasonRaw)

        let savedEffectsRaw = uiDefaults?.string(forKey: "gr_seasonal_effects") ?? store.getString("seasonal_effects")
        self.seasonalEffectsEnabled = savedEffectsRaw != "0"
        self.appLockBiometricsEnabled = uiDefaults?.string(forKey: "gr_biometric_app_lock") == "1"

        let savedBase = (uiDefaults?.string(forKey: "gr_base_url_override") ?? store.getString("base_url_override"))
        let defaultUrl = isDebug ? Self.debugDefaultBaseURLString : Self.productionBaseURLString
        let resolvedBaseURL: String
        if let initialBaseURL {
            resolvedBaseURL = initialBaseURL.hasSuffix("/") ? initialBaseURL : "\(initialBaseURL)/"
        } else if isDebug, let savedBase, !savedBase.isEmpty {
            resolvedBaseURL = savedBase.hasSuffix("/") ? savedBase : "\(savedBase)/"
        } else {
            resolvedBaseURL = defaultUrl
        }
        self.baseURLString = resolvedBaseURL

        let defaultsBox = DefaultsBox(uiDefaults)

        let initialClient = HTTPClient(
            baseURL: URL(string: resolvedBaseURL) ?? URL(string: defaultUrl)!,
            cookieJar: jar,
            authEvents: bus,
            langProvider: { [store, defaultsBox] in
                defaultsBox.defaults?.string(forKey: "gr_lang") ?? store.getString("lang") ?? "en"
            },
            configuration: urlSessionConfiguration
        )
        self.currentHttpClient = initialClient

        let initialApi = apiOverride ?? GraceRideAPI(client: initialClient)
        let provider = ApiProvider(initialApi)
        self.apiProvider = provider

        let ridesRepo = RidesRepository(apiProvider: provider)
        let eventsRepo = EventsRepository(apiProvider: provider)
        let sharesRepo = SharesRepository(apiProvider: provider)
        let communityRepo = CommunityRepository(apiProvider: provider)
        let publicFlowsRepo = PublicFlowsRepository(apiProvider: provider)
        let familyRepo = FamilyRepository(apiProvider: provider)
        let financeRepo = FinanceRepository(apiProvider: provider)
        let helpRepo = HelpAndReportsRepository(apiProvider: provider)
        let recoveryRepo = RecoveryRepository(apiProvider: provider)
        self.rides = ridesRepo
        self.events = eventsRepo
        self.shares = sharesRepo
        self.community = communityRepo
        self.publicFlows = publicFlowsRepo
        self.family = familyRepo
        self.finance = financeRepo
        self.helpAndReports = helpRepo
        self.recovery = recoveryRepo

        final class ContainerWeakBox: @unchecked Sendable {
            weak var container: AppContainer?
        }
        let weakBox = ContainerWeakBox()

        self.offlineQueue = OfflineActionQueue(store: store, sessionReady: {
            guard let c = weakBox.container else { return false }
            if case .signedIn(let m) = c.auth.state, m.termsAccepted, !m.locked {
                return true
            }
            return false
        })

        let authRepo = AuthRepository(
            apiProvider: provider,
            bus: bus,
            cookies: jar,
            store: store,
            onCleared: {
                ridesRepo.clearAreasCache()
                Task { @MainActor in
                    guard let container = weakBox.container else { return }
                    container.offlineCache.clearAll()
                    container.offlineQueue.clear()
                    NotificationCenter.default.post(name: Self.clearImageCacheNotification, object: nil)
                    URLCache.shared.removeAllCachedResponses()
                    container.onStopLiveLocation?(false)
                    container.isLiveLocationSharing = false
                    WidgetSnapshotStore.clear(store: container.secureStore, userDefaults: container.widgetUserDefaults)
                    container.onWidgetChanged?()
                    container.onSessionCleared?()
                    container.realtimeStream.onAuthChanged()
                }
            },
            onLockedCallback: {
                ridesRepo.clearAreasCache()
                Task { @MainActor in
                    guard let container = weakBox.container else { return }
                    container.offlineCache.clearAll()
                    NotificationCenter.default.post(name: Self.clearImageCacheNotification, object: nil)
                    URLCache.shared.removeAllCachedResponses()
                    container.onStopLiveLocation?(false)
                    container.isLiveLocationSharing = false
                    WidgetSnapshotStore.clear(store: container.secureStore, userDefaults: container.widgetUserDefaults)
                    container.onWidgetChanged?()
                    container.onSessionLocked?()
                    container.realtimeStream.onAuthChanged()
                }
            },
            uptimeProvider: uptimeProvider
        )
        self.auth = authRepo

        self.realtimeStream = RealtimeStreamClient(
            httpClientProvider: {
                MainActor.assumeIsolated {
                    weakBox.container?.currentHttpClient ?? initialClient
                }
            },
            auth: authRepo,
            community: communityRepo,
            authEvents: bus,
            store: store,
            onNotifySurfaced: { items in
                weakBox.container?.onNotifySurfaced?(items)
            },
            onThemeChanged: { raw in
                weakBox.container?.applyServerSeasonalTheme(raw)
            },
            onCodesChanged: {
                Task { @MainActor in
                    await weakBox.container?.refreshCodesAndFeatures()
                }
            }
        )

        weakBox.container = self
        startAuthEventListener()
        startOfflineQueueFlushListener()
    }

    private func startOfflineQueueFlushListener() {
        networkQueueTask?.cancel()
        let stream = networkMonitor.onlineStream()
        networkQueueTask = Task { [weak self] in
            for await online in stream where online {
                guard let self else { break }
                _ = await self.offlineQueue.flush(rides: self.rides)
            }
        }
    }

    private func startAuthEventListener() {
        authEventTask?.cancel()
        let stream = authEvents.events()
        authEventTask = Task { [weak self] in
            for await event in stream {
                guard let self else { break }
                switch event {
                case .unauthorized:
                    self.onStopLiveLocation?(false)
                    self.isLiveLocationSharing = false
                    self.auth.onUnauthorized()
                    self.realtimeStream.onAuthChanged()
                case .locked:
                    self.onStopLiveLocation?(false)
                    self.isLiveLocationSharing = false
                    self.auth.onLocked()
                    self.realtimeStream.onAuthChanged()
                case .pending:
                    self.auth.onPending()
                    self.realtimeStream.onAuthChanged()
                case .termsRequired:
                    self.auth.onTermsRequired()
                    self.realtimeStream.onAuthChanged()
                }
            }
        }
    }

    public func setBaseUrl(_ raw: String) throws {
        guard debugMode else { throw AppContainerError.releaseOverrideNotAllowed }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let parsed = URL(string: trimmed),
              let scheme = parsed.scheme?.lowercased(),
              ["http", "https"].contains(scheme),
              let host = parsed.host,
              !host.isEmpty else {
            throw AppContainerError.invalidServerURL
        }
        let normalized = trimmed.hasSuffix("/") ? trimmed : "\(trimmed)/"
        baseURLString = normalized
        uiDefaults?.set(normalized, forKey: "gr_base_url_override")
        secureStore.putString("base_url_override", normalized)
        rebuildApi()
    }

    private func rebuildApi() {
        realtimeStream.stop()
        let previousClient = currentHttpClient
        let langStore = secureStore
        let defaultsBox = DefaultsBox(uiDefaults)
        let client = HTTPClient(
            baseURL: baseURL,
            cookieJar: cookieJar,
            authEvents: authEvents,
            langProvider: { [langStore, defaultsBox] in
                defaultsBox.defaults?.string(forKey: "gr_lang") ?? langStore.getString("lang") ?? "en"
            },
            configuration: sessionConfig
        )
        currentHttpClient = client
        apiProvider.swap(GraceRideAPI(client: client))
        previousClient?.invalidate()
        realtimeStream.start()
    }

    public func invalidate() {
        authEventTask?.cancel()
        authEventTask = nil
        networkQueueTask?.cancel()
        networkQueueTask = nil
        realtimeStream.stop()
        currentHttpClient?.invalidate()
    }

    public func fileURL(id: Int64) -> URL? {
        try? currentHttpClient.resolveURL(path: "api/files/\(id)")
    }

    public func webURL(path: String) -> URL? {
        let clean = path.hasPrefix("/") ? String(path.dropFirst()) : path
        return URL(string: clean, relativeTo: baseURL)?.absoluteURL
    }
}

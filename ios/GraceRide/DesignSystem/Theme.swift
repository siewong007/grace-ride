import GraceRideKit
import SwiftUI

public enum GrTypography {
    public static let heroTitle = Font.system(.largeTitle, design: .rounded, weight: .bold)
    public static let titleLarge = Font.system(.title2, weight: .bold)
    public static let titleMedium = Font.system(.title3, weight: .semibold)
    public static let titleSmall = Font.system(.headline, weight: .semibold)
    public static let body = Font.system(.callout, weight: .regular)
    public static let bodyMedium = Font.system(.callout, weight: .medium)
    public static let subheadline = Font.system(.subheadline, weight: .regular)
    public static let label = Font.system(.subheadline, weight: .semibold)
    public static let caption = Font.system(.subheadline, weight: .regular)
    public static let badge = Font.system(.footnote, weight: .semibold)
}

public struct GrCardStyle: ViewModifier {
    var backgroundColor: Color = GrColors.surfaceLowest
    var borderColor: Color = GrColors.border
    var cornerRadius: CGFloat = 14
    var padding: CGFloat = 16

    public func body(content: Content) -> some View {
        let resolvedBg = SeasonalColorStore.shared.season == .normal
            ? backgroundColor
            : backgroundColor.opacity(0.90)
        content
            .padding(padding)
            .background(resolvedBg)
            .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .stroke(borderColor, lineWidth: 1)
            )
    }
}

public extension View {
    func grCard(
        background: Color = GrColors.surfaceLowest,
        border: Color = GrColors.border,
        cornerRadius: CGFloat = 14,
        padding: CGFloat = 16
    ) -> some View {
        modifier(GrCardStyle(
            backgroundColor: background,
            borderColor: border,
            cornerRadius: cornerRadius,
            padding: padding
        ))
    }

    func grMinTouchTarget() -> some View {
        frame(minWidth: 44, minHeight: 44)
    }

    func seasonalCanvasBackground(season: SeasonalTheme, burstDate: Date? = nil) -> some View {
        background {
            ZStack {
                GrColors.bg.ignoresSafeArea()
                if season != .normal {
                    SeasonalOverlayView(season: season, burstDate: burstDate)
                        .ignoresSafeArea()
                }
            }
        }
    }

    @ViewBuilder
    func grGlassCard(cornerRadius: CGFloat = 16, padding: CGFloat = 16) -> some View {
        modifier(GrGlassCardModifier(cornerRadius: cornerRadius, padding: padding))
    }

    @ViewBuilder
    func grGlassCapsule() -> some View {
        modifier(GrGlassCapsuleModifier())
    }

    @ViewBuilder
    func grTabBarMinimizeOnScroll() -> some View {
#if os(iOS)
        if #available(iOS 26.0, *) {
            tabBarMinimizeBehavior(.onScrollDown)
        } else {
            self
        }
#else
        self
#endif
    }
}

private struct GrGlassCardModifier: ViewModifier {
    let cornerRadius: CGFloat
    let padding: CGFloat
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
#if os(iOS)
        if #available(iOS 26.0, *), !reduceTransparency {
            content
                .padding(padding)
                .glassEffect(.regular, in: shape)
        } else {
            content
                .padding(padding)
                .background(.ultraThinMaterial, in: shape)
                .overlay(shape.stroke(GrColors.border, lineWidth: 1))
        }
#else
        content
            .padding(padding)
            .background(.ultraThinMaterial, in: shape)
            .overlay(shape.stroke(GrColors.border, lineWidth: 1))
#endif
    }
}

private struct GrGlassCapsuleModifier: ViewModifier {
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.colorScheme) private var colorScheme

    func body(content: Content) -> some View {
#if os(iOS)
        if #available(iOS 26.0, *), !reduceTransparency {
            content
                .glassEffect(.regular, in: Capsule())
        } else {
            content
                .background {
                    ZStack {
                        Capsule().fill(.ultraThinMaterial)
                        Capsule().fill(
                            colorScheme == .dark
                                ? Color.black.opacity(0.38)
                                : Color.white.opacity(0.30)
                        )
                    }
                }
                .overlay {
                    Capsule()
                        .strokeBorder(
                            LinearGradient(
                                colors: colorScheme == .dark
                                    ? [.white.opacity(0.24), .white.opacity(0.06)]
                                    : [.white.opacity(0.92), Color.black.opacity(0.08)],
                                startPoint: .top,
                                endPoint: .bottom
                            ),
                            lineWidth: 0.75
                        )
                }
        }
#else
        content
            .background(.regularMaterial, in: Capsule())
#endif
    }
}

public struct GrPrimaryButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled
    var destructive: Bool = false

    public init(destructive: Bool = false) {
        self.destructive = destructive
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(GrTypography.label)
            .foregroundStyle(destructive ? Color.white : GrColors.btnInk)
            .frame(minHeight: 46)
            .padding(.horizontal, 16)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(
                        (destructive ? GrColors.danger : GrColors.btnBg)
                            .opacity(isEnabled ? (configuration.isPressed ? 0.85 : 1.0) : 0.45)
                    )
            )
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

public struct GrOutlineButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled
    var tint: Color = GrColors.primary

    public init(tint: Color = GrColors.primary) {
        self.tint = tint
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(GrTypography.label)
            .foregroundStyle(tint.opacity(isEnabled ? 1.0 : 0.45))
            .frame(minHeight: 44)
            .padding(.horizontal, 14)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(configuration.isPressed ? GrColors.surfaceHigh : Color.clear)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .stroke(tint.opacity(isEnabled ? 0.45 : 0.2), lineWidth: 1)
            )
    }
}

public extension ThemeMode {
    var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }
}

public enum MotionPolicy {
    public static func allowsContinuousMotion(reduceMotion: Bool) -> Bool {
        !reduceMotion && !ProcessInfo.processInfo.isLowPowerModeEnabled
    }
}

public struct GrStatusColors {
    public let foreground: Color
    public let background: Color

    public static func forRideStatus(_ status: String) -> GrStatusColors {
        switch RideStatus.kind(status) {
        case .pending:
            return GrStatusColors(foreground: GrColors.warning, background: GrColors.warningSoft)
        case .active:
            return GrStatusColors(foreground: GrColors.info, background: GrColors.infoSoft)
        case .done:
            return GrStatusColors(foreground: GrColors.success, background: GrColors.successSoft)
        case .cancelled:
            return GrStatusColors(foreground: GrColors.muted, background: GrColors.surface2)
        }
    }
}

/* ---------- Frozen-Grade Behind-Content Seasonal Engine ---------- */

private enum SnowArchetype {
    case fluffy1, fluffy2, mist, dendrite, plate, bokeh, star, petal, spark
}

private struct RibbonStream {
    var yBase: Double
    var ampNorm: Double
    var freq: Double
    var phase: Double
    var speed: Double
    var head: Double
    var widthPt: Double
}

private struct GrowingBloomItem {
    var xNorm: Double
    var yNorm: Double
    var maxR: Double
    var rot: Double
    var age: Double
    var growDur: Double = 1.3
    var holdDur: Double = 2.6
    var fadeDur: Double = 1.4
}

private struct MistPuffItem {
    var x: Double
    var y: Double
    var vx: Double
    var vy: Double
    var r: Double
    var maxR: Double
    var alpha: Double
    var life: Double = 0
    var maxLife: Double = 0.5
}

private struct AmbientParticleItem {
    var x: Double = 0
    var y: Double = 0
    var vx: Double = 0
    var vy: Double = 0
    var r: Double = 4
    var alpha: Double = 0.7
    var colorIdx: Int = 0
    var kind: SnowArchetype = .fluffy1
    var depth: Double = 0.5
    var phase: Double = 0
    var rot: Double = 0
    var vRot: Double = 0
    var tumble: Double = 0
    var vTumble: Double = 0
    var bouncesLeft: Int = 0
    var stillTimer: Double = 0
    var temp: Bool = false

    mutating func reset(season: SeasonalTheme, size: CGSize, atTop: Bool) {
        let w = max(1, size.width)
        let h = max(1, size.height)
        depth = 0.2 + Double.random(in: 0...0.85)
        colorIdx = Int.random(in: 0..<3)
        phase = Double.random(in: 0..<(Double.pi * 2))
        rot = Double.random(in: 0..<(Double.pi * 2))
        tumble = Double.random(in: 0..<(Double.pi * 2))
        stillTimer = 0
        temp = false

        switch season {
        case .christmas:
            let roll = Double.random(in: 0...1)
            if depth > 0.85 && roll > 0.72 {
                kind = .bokeh
            } else if roll < 0.28 {
                kind = .fluffy1
            } else if roll < 0.56 {
                kind = .fluffy2
            } else if roll < 0.72 {
                kind = .mist
            } else if roll < 0.86 {
                kind = .dendrite
            } else {
                kind = .plate
            }
            switch kind {
            case .bokeh: r = 8 + Double.random(in: 0...7)
            case .dendrite, .plate: r = 3.6 + depth * 4.8
            default: r = 2.1 + depth * 4.2
            }
            x = Double.random(in: 0...w)
            y = atTop ? (-14 - Double.random(in: 0...60)) : Double.random(in: 0...max(80, h - 30))
            vx = Double.random(in: -7...7)
            vy = 18 + depth * 42
            alpha = kind == .bokeh ? 0.16 + Double.random(in: 0...0.12) : 0.52 + depth * 0.42
            vRot = Double.random(in: -0.55...0.55)
            vTumble = 0.7 + Double.random(in: 0...1.4)
            bouncesLeft = kind == .bokeh ? 0 : 2
        case .hariRaya:
            kind = Double.random(in: 0...1) < 0.38 ? .star : .spark
            r = kind == .star ? 2.5 + depth * 2.4 : 1.3 + depth * 1.9
            x = Double.random(in: 0...w)
            y = atTop ? (h + 12 + Double.random(in: 0...30)) : Double.random(in: 0...h)
            vx = Double.random(in: -5...5)
            vy = -(9 + depth * 20)
            alpha = 0.36 + depth * 0.42
            vRot = Double.random(in: -0.3...0.3)
            vTumble = 0
            bouncesLeft = 0
        case .chineseNewYear:
            kind = Double.random(in: 0...1) < 0.55 ? .petal : .spark
            r = kind == .petal ? 2.9 + depth * 3.4 : 1.4 + depth * 1.8
            x = atTop ? -18 : Double.random(in: 0...w)
            y = atTop ? Double.random(in: 0...(h * 0.65)) : Double.random(in: 0...h)
            vx = 14 + depth * 24
            vy = 10 + depth * 18
            alpha = 0.42 + depth * 0.38
            vRot = Double.random(in: -0.7...0.7)
            vTumble = 1.1
            bouncesLeft = 0
        case .deepavali, .normal:
            kind = Double.random(in: 0...1) < 0.30 ? .star : .spark
            r = kind == .star ? 2.4 + depth * 2.3 : 1.4 + depth * 2.0
            x = Double.random(in: 0...w)
            y = atTop ? (h + 12 + Double.random(in: 0...25)) : Double.random(in: 0...h)
            vx = Double.random(in: -6...6)
            vy = -(11 + depth * 22)
            alpha = 0.38 + depth * 0.44
            vRot = Double.random(in: -0.35...0.35)
            vTumble = 0
            bouncesLeft = 0
        }
    }
}

private struct SurfaceGlitter {
    let col: Int
    let phase: Double
    let speed: Double
    let r: Double
}

@MainActor
private final class SeasonalPhysicsEngine {
    var activeSeason: SeasonalTheme = .normal
    var viewportSize: CGSize = .zero
    var lastTickDate: Date?
    var totalElapsed: Double = 0

    var particles: [AmbientParticleItem] = []
    var mistPuffs: [MistPuffItem] = []
    var blooms: [GrowingBloomItem] = []
    var glitters: [SurfaceGlitter] = []
    var ribbons: [RibbonStream] = [
        RibbonStream(yBase: 0.14, ampNorm: 0.036, freq: 1.35, phase: 0.4, speed: 0.14, head: 0.15, widthPt: 1.2),
        RibbonStream(yBase: 0.84, ampNorm: 0.032, freq: 1.65, phase: 2.3, speed: 0.11, head: -0.25, widthPt: 1.1),
    ]

    let colWidth: Double = 4.0
    var cols: Int = 0
    var snowHeight: [Double] = []
    var snowTarget: [Double] = []
    var nextBloomIn: Double = 2.6
    var cornerCursor: Int = 0

    private let anchors: [(Double, Double)] = [
        (0.13, 0.17),
        (0.87, 0.17),
        (0.12, 0.83),
        (0.88, 0.83),
    ]

    func reset(for season: SeasonalTheme) {
        activeSeason = season
        viewportSize = .zero
        lastTickDate = nil
        totalElapsed = 0
        particles.removeAll()
        mistPuffs.removeAll()
        blooms.removeAll()
        glitters.removeAll()
        snowHeight.removeAll()
        snowTarget.removeAll()
        cols = 0
        nextBloomIn = 2.6
        ribbons = [
            RibbonStream(yBase: 0.14, ampNorm: 0.036, freq: 1.35, phase: 0.4, speed: 0.14, head: 0.15, widthPt: 1.2),
            RibbonStream(yBase: 0.84, ampNorm: 0.032, freq: 1.65, phase: 2.3, speed: 0.11, head: -0.25, widthPt: 1.1),
        ]
    }

    func triggerBurst() {
        if blooms.count > 7 { blooms.removeFirst() }
        blooms.append(GrowingBloomItem(xNorm: 0.14, yNorm: 0.18, maxR: 40, rot: Double.random(in: 0...3.14), age: 0))
        if blooms.count > 7 { blooms.removeFirst() }
        blooms.append(GrowingBloomItem(xNorm: 0.86, yNorm: 0.18, maxR: 40, rot: Double.random(in: 0...3.14), age: 0))
        for idx in ribbons.indices {
            ribbons[idx].head = idx == 0 ? 0.05 : -0.15
        }
        guard viewportSize.width > 1, viewportSize.height > 1, particles.count < 88 else { return }
        for _ in 0..<12 {
            var p = AmbientParticleItem()
            p.reset(season: activeSeason, size: viewportSize, atTop: true)
            p.temp = true
            p.x = viewportSize.width * Double.random(in: 0.20...0.80)
            p.y = (activeSeason == .hariRaya || activeSeason == .deepavali) ? viewportSize.height * 0.75 : viewportSize.height * 0.18
            p.vx = Double.random(in: -44...44)
            p.vy = activeSeason == .christmas ? Double.random(in: 12...44) : -Double.random(in: 24...76)
            particles.append(p)
        }
    }

    private func ensureViewport(size: CGSize, season: SeasonalTheme) {
        guard size.width > 1, size.height > 1 else { return }
        if activeSeason != season {
            reset(for: season)
        }
        let newCols = Int(ceil(size.width / colWidth)) + 2
        if viewportSize == size && cols == newCols && !particles.isEmpty {
            return
        }
        viewportSize = size
        cols = newCols
        snowHeight = Array(repeating: 0, count: cols)
        snowTarget = Array(repeating: 0, count: cols)

        if season == .christmas {
            for c in 0..<cols {
                let u = Double(c) / Double(max(1, cols - 1))
                let edgeSlope = cos(u * Double.pi * 2) * 3.5
                let base = 5.0 + edgeSlope + sin(u * Double.pi * 3.2) * 2.6 + cos(u * Double.pi * 7.1) * 1.1
                let clamped = max(2.0, base)
                snowHeight[c] = clamped
                snowTarget[c] = clamped
            }
        }

        if particles.isEmpty {
            let count = season == .christmas ? 48 : 32
            particles = (0..<count).map { _ in
                var p = AmbientParticleItem()
                p.reset(season: season, size: size, atTop: false)
                return p
            }
            glitters = (0..<16).map { _ in
                SurfaceGlitter(
                    col: Int.random(in: 0..<max(1, cols)),
                    phase: Double.random(in: 0...6.28),
                    speed: Double.random(in: 2.2...5.0),
                    r: Double.random(in: 0.8...1.6)
                )
            }
            if blooms.isEmpty {
                blooms.append(GrowingBloomItem(xNorm: 0.13, yNorm: 0.17, maxR: 34, rot: 0.2, age: 0.3))
            }
        }
    }

    private func depositSnow(x: Double, amount: Double) {
        guard cols > 0 else { return }
        let cCenter = Int((x / colWidth).rounded())
        let cap = min(36.0, viewportSize.height * 0.065)
        for dc in -3...3 {
            let col = cCenter + dc
            if col >= 0 && col < cols {
                let weight = exp(-Double(dc * dc) / 3.2)
                snowTarget[col] = min(cap, snowTarget[col] + amount * weight)
            }
        }
    }

    private func relaxSnow() {
        guard cols >= 3 else { return }
        for _ in 0..<2 {
            for c in 1..<(cols - 1) {
                let diffL = snowTarget[c] - snowTarget[c - 1]
                let diffR = snowTarget[c] - snowTarget[c + 1]
                if diffL > 1.4 {
                    let flow = (diffL - 1.4) * 0.25
                    snowTarget[c] -= flow
                    snowTarget[c - 1] += flow
                }
                if diffR > 1.4 {
                    let flow = (diffR - 1.4) * 0.25
                    snowTarget[c] -= flow
                    snowTarget[c + 1] += flow
                }
                snowHeight[c] += (snowTarget[c] - snowHeight[c]) * 0.20
            }
            snowHeight[0] += (snowTarget[0] - snowHeight[0]) * 0.20
            snowHeight[cols - 1] += (snowTarget[cols - 1] - snowHeight[cols - 1]) * 0.20
        }
    }

    func step(to date: Date, size: CGSize, season: SeasonalTheme) {
        ensureViewport(size: size, season: season)
        let dt: Double
        if let prev = lastTickDate {
            dt = min(max(0, date.timeIntervalSince(prev)), 0.05)
        } else {
            dt = 1.0 / 60.0
        }
        lastTickDate = date
        totalElapsed += dt

        let w = size.width
        let h = size.height
        guard w > 1, h > 1 else { return }

        // Ribbons
        for i in ribbons.indices {
            ribbons[i].head += ribbons[i].speed * dt
            if ribbons[i].head > 1.38 {
                ribbons[i].head = -0.35
                ribbons[i].yBase = ribbons[i].yBase < 0.5 ? Double.random(in: 0.11...0.20) : Double.random(in: 0.80...0.87)
                ribbons[i].phase = Double.random(in: 0..<(Double.pi * 2))
            }
        }

        // Blooms
        nextBloomIn -= dt
        if nextBloomIn <= 0 {
            let anchor = anchors[cornerCursor % anchors.count]
            cornerCursor += 1
            if blooms.count > 7 { blooms.removeFirst() }
            blooms.append(
                GrowingBloomItem(
                    xNorm: anchor.0 + Double.random(in: -0.015...0.015),
                    yNorm: anchor.1 + Double.random(in: -0.02...0.02),
                    maxR: Double.random(in: 28...42),
                    rot: Double.random(in: 0..<(Double.pi * 2)),
                    age: 0
                )
            )
            nextBloomIn = Double.random(in: 3.2...5.4)
        }
        for i in stride(from: blooms.count - 1, through: 0, by: -1) {
            blooms[i].age += dt
            if blooms[i].age >= blooms[i].growDur + blooms[i].holdDur + blooms[i].fadeDur {
                blooms.remove(at: i)
            }
        }

        // Mist puffs
        for i in stride(from: mistPuffs.count - 1, through: 0, by: -1) {
            mistPuffs[i].life += dt
            mistPuffs[i].x += mistPuffs[i].vx * dt
            mistPuffs[i].y += mistPuffs[i].vy * dt
            mistPuffs[i].vx *= 0.92
            mistPuffs[i].vy += 12 * dt
            if mistPuffs[i].life >= mistPuffs[i].maxLife {
                mistPuffs.remove(at: i)
            }
        }

        // Particles + Bounce + Heightfield
        for i in stride(from: particles.count - 1, through: 0, by: -1) {
            var p = particles[i]
            let windX = sin(totalElapsed * 0.52 + p.y * 0.004 + p.x * 0.002) * 14 + cos(totalElapsed * 0.28 + p.phase) * 6

            if season == .christmas {
                p.vx += (windX * (0.4 + p.depth * 0.5) - p.vx) * dt * 1.4
                p.vy = min(22 + p.depth * 48, p.vy + 12 * p.depth * dt)
                p.x += p.vx * dt
                p.y += p.vy * dt
                p.rot += p.vRot * dt
                p.tumble += p.vTumble * dt

                let col = min(max(0, cols - 1), max(0, Int((p.x / colWidth).rounded())))
                let groundY = h - (col < snowHeight.count ? snowHeight[col] : 0)

                if p.kind != .bokeh && p.y + p.r * 0.6 >= groundY {
                    p.y = groundY - p.r * 0.6
                    if p.bouncesLeft > 0 && p.vy > 22 {
                        p.vy = -p.vy * Double.random(in: 0.28...0.44)
                        p.vx += Double.random(in: -22...22)
                        p.bouncesLeft -= 1
                        p.r = max(1.5, p.r * 0.88)
                        p.stillTimer = 0
                        if mistPuffs.count < 36 {
                            for _ in 0..<2 {
                                mistPuffs.append(
                                    MistPuffItem(
                                        x: p.x + Double.random(in: -2...2),
                                        y: groundY - 1,
                                        vx: Double.random(in: -14...14),
                                        vy: -Double.random(in: 8...22),
                                        r: 1.8,
                                        maxR: Double.random(in: 7...12),
                                        alpha: 0.42,
                                        maxLife: Double.random(in: 0.45...0.65)
                                    )
                                )
                            }
                        }
                    } else {
                        p.vy *= 0.45
                        p.vx *= 0.84
                        if abs(p.vy) < 18 && abs(p.vx) < 26 {
                            p.stillTimer += dt
                        }
                        if p.stillTimer >= 0.18 {
                            depositSnow(x: p.x, amount: min(1.6, p.r * 0.22))
                            if p.temp {
                                particles.remove(at: i)
                                continue
                            }
                            p.reset(season: season, size: size, atTop: true)
                            particles[i] = p
                            continue
                        }
                    }
                }

                if p.x < -30 { p.x = w + 25 }
                if p.x > w + 30 { p.x = -25 }
                if p.y > h + 24 {
                    if p.temp {
                        particles.remove(at: i)
                        continue
                    }
                    p.reset(season: season, size: size, atTop: true)
                }
            } else {
                p.x += (p.vx + windX * 0.35) * dt
                p.y += p.vy * dt
                p.rot += p.vRot * dt
                p.tumble += p.vTumble * dt

                let out = p.y < -30 || p.y > h + 30 || p.x < -30 || p.x > w + 30
                if out {
                    if p.temp {
                        particles.remove(at: i)
                        continue
                    }
                    p.reset(season: season, size: size, atTop: true)
                }
            }
            particles[i] = p
        }

        if season == .christmas {
            relaxSnow()
        }
    }
}

public struct SeasonalOverlayView: View {
    public let season: SeasonalTheme
    public let burstDate: Date?

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.scenePhase) private var scenePhase

    @State private var engine = SeasonalPhysicsEngine()

    public init(season: SeasonalTheme, burstDate: Date? = nil) {
        self.season = season
        self.burstDate = burstDate
    }

    public var body: some View {
        if season == .normal
            || !MotionPolicy.allowsContinuousMotion(reduceMotion: reduceMotion)
            || ProcessInfo.processInfo.isLowPowerModeEnabled
        {
            EmptyView()
        } else {
            let dark = colorScheme == .dark
            let particleColors = GrColors.seasonalParticleColors(for: season, dark: dark)
            let auroraColors = GrColors.seasonalAuroraColors(for: season, dark: dark)
            let ribbonColors = GrColors.seasonalRibbonColors(for: season, dark: dark)
            let snowColors = GrColors.seasonalSnowColors(for: season, dark: dark)
            let glowColor = GrColors.seasonalGlowColor(for: season, dark: dark)

            TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: scenePhase != .active)) { timeline in
                Canvas { context, size in
                    engine.step(to: timeline.date, size: size, season: season)
                    let t = engine.totalElapsed

                    drawAuroraCurtains(
                        in: &context,
                        size: size,
                        t: t,
                        colors: auroraColors,
                        season: season,
                        dark: dark
                    )

                    drawMagicRibbons(
                        in: &context,
                        ribbons: engine.ribbons,
                        size: size,
                        t: t,
                        ribbon: ribbonColors,
                        season: season,
                        dark: dark
                    )

                    for bloom in engine.blooms {
                        drawGrowingBloom(
                            in: &context,
                            bloom: bloom,
                            size: size,
                            ribbon: ribbonColors,
                            season: season,
                            dark: dark
                        )
                    }

                    drawAmbientParticles(
                        in: &context,
                        particles: engine.particles,
                        t: t,
                        particleColors: particleColors,
                        ribbon: ribbonColors,
                        season: season
                    )

                    for m in engine.mistPuffs {
                        let p = min(1.0, max(0.0, m.life / m.maxLife))
                        let curR = m.r + (m.maxR - m.r) * p
                        let a = m.alpha * (1.0 - p)
                        let rect = CGRect(x: m.x - curR, y: m.y - curR, width: curR * 2, height: curR * 2)
                        context.fill(
                            Path(ellipseIn: rect),
                            with: .radialGradient(
                                Gradient(colors: [snowColors.top.opacity(a), .clear]),
                                center: CGPoint(x: m.x, y: m.y),
                                startRadius: 0,
                                endRadius: curR
                            )
                        )
                    }

                    if season == .christmas {
                        drawSnowpack(
                            in: &context,
                            size: size,
                            engine: engine,
                            snow: snowColors,
                            spark: ribbonColors.spark,
                            t: t,
                            dark: dark
                        )
                    } else {
                        let floorH = 42.0
                        let rect = CGRect(x: 0, y: size.height - floorH, width: size.width, height: floorH)
                        context.fill(
                            Path(rect),
                            with: .linearGradient(
                                Gradient(colors: [.clear, glowColor.opacity(dark ? 0.14 : 0.12)]),
                                startPoint: CGPoint(x: 0, y: size.height - floorH),
                                endPoint: CGPoint(x: 0, y: size.height)
                            )
                        )
                    }
                }
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .onChange(of: burstDate) { _, next in
                if next != nil {
                    engine.triggerBurst()
                }
            }
            .onChange(of: season) { _, next in
                engine.reset(for: next)
            }
        }
    }

    private func drawAuroraCurtains(
        in context: inout GraphicsContext,
        size: CGSize,
        t: Double,
        colors: [Color],
        season: SeasonalTheme,
        dark: Bool
    ) {
        guard !colors.isEmpty else { return }
        let baseOpacity = season == .christmas ? (dark ? 0.16 : 0.14) : (dark ? 0.12 : 0.11)
        let width = Double(size.width)
        let height = Double(size.height)
        let step = max(18.0, width / 24.0)

        context.drawLayer { layer in
            if dark { layer.blendMode = .plusLighter }
            for band in 0..<3 {
                drawAuroraBand(
                    in: &layer,
                    band: band,
                    width: width,
                    height: height,
                    step: step,
                    t: t,
                    color: colors[band % colors.count],
                    baseOpacity: baseOpacity
                )
            }
        }
    }

    private func drawAuroraBand(
        in layer: inout GraphicsContext,
        band: Int,
        width: Double,
        height: Double,
        step: Double,
        t: Double,
        color: Color,
        baseOpacity: Double
    ) {
        let bandIdx = Double(band)
        let yBase = height * (0.08 + bandIdx * 0.075)
        let amp = height * (0.04 + bandIdx * 0.015)
        let curtainH = height * (0.28 + bandIdx * 0.05)

        var path = Path()
        path.move(to: CGPoint(x: -20, y: yBase))
        var x = 0.0
        while x <= width + step {
            let phaseA = x * 0.0042 + t * (0.35 + bandIdx * 0.08) + bandIdx * 1.4
            let phaseB = x * 0.0085 - t * 0.25 + bandIdx
            let y = yBase + sin(phaseA) * amp + cos(phaseB) * (amp * 0.42)
            path.addLine(to: CGPoint(x: x, y: y))
            x += step
        }
        path.addLine(to: CGPoint(x: width + 20, y: yBase + curtainH))
        path.addLine(to: CGPoint(x: -20, y: yBase + curtainH))
        path.closeSubpath()

        let aMid = baseOpacity * (1.0 - bandIdx * 0.16)
        let stops: [Gradient.Stop] = [
            .init(color: .clear, location: 0),
            .init(color: color.opacity(aMid), location: 0.28),
            .init(color: color.opacity(aMid * 0.42), location: 0.68),
            .init(color: .clear, location: 1.0),
        ]
        layer.fill(
            path,
            with: .linearGradient(
                Gradient(stops: stops),
                startPoint: CGPoint(x: 0, y: yBase - amp),
                endPoint: CGPoint(x: 0, y: yBase + curtainH)
            )
        )
    }

    private func drawMagicRibbons(
        in context: inout GraphicsContext,
        ribbons: [RibbonStream],
        size: CGSize,
        t: Double,
        ribbon: (core: Color, glow: Color, spark: Color),
        season: SeasonalTheme,
        dark: Bool
    ) {
        let seasonScale = season == .christmas ? 0.55 : 1.0
        let width = Double(size.width)
        let height = Double(size.height)

        context.drawLayer { layer in
            if dark { layer.blendMode = .plusLighter }
            for rb in ribbons {
                drawSingleMagicRibbon(
                    in: &layer,
                    rb: rb,
                    width: width,
                    height: height,
                    t: t,
                    ribbon: ribbon,
                    seasonScale: seasonScale,
                    dark: dark
                )
            }
        }
    }

    private func drawSingleMagicRibbon(
        in layer: inout GraphicsContext,
        rb: RibbonStream,
        width: Double,
        height: Double,
        t: Double,
        ribbon: (core: Color, glow: Color, spark: Color),
        seasonScale: Double,
        dark: Bool
    ) {
        let segs = 32
        let tailSpan = 0.46
        let amp = rb.ampNorm * height
        var pts: [CGPoint] = []
        pts.reserveCapacity(segs + 1)
        for i in 0...segs {
            let f = Double(i) / Double(segs)
            let u = rb.head - (1.0 - f) * tailSpan
            let x = u * width
            let phaseA = u * Double.pi * 2 * rb.freq + t * 0.85 + rb.phase
            let phaseB = u * Double.pi * 3.1 - t * 0.55
            let y = rb.yBase * height + sin(phaseA) * amp + cos(phaseB) * (amp * 0.38)
            pts.append(CGPoint(x: x, y: y))
        }
        guard let p0 = pts.first, let pLast = pts.last else { return }

        var fullPath = Path()
        for (idx, pt) in pts.enumerated() {
            if idx == 0 { fullPath.move(to: pt) } else { fullPath.addLine(to: pt) }
        }

        let glowStops: [Gradient.Stop] = [
            .init(color: .clear, location: 0),
            .init(color: ribbon.glow.opacity((dark ? 0.14 : 0.16) * seasonScale), location: 0.45),
            .init(color: ribbon.glow.opacity((dark ? 0.24 : 0.26) * seasonScale), location: 0.88),
            .init(color: .clear, location: 1.0),
        ]
        layer.stroke(
            fullPath,
            with: .linearGradient(Gradient(stops: glowStops), startPoint: p0, endPoint: pLast),
            style: StrokeStyle(lineWidth: rb.widthPt * 6.5, lineCap: .round, lineJoin: .round)
        )

        let coreStops: [Gradient.Stop] = [
            .init(color: .clear, location: 0),
            .init(color: ribbon.core.opacity((dark ? 0.26 : 0.28) * seasonScale), location: 0.55),
            .init(color: ribbon.core.opacity((dark ? 0.52 : 0.45) * seasonScale), location: 0.92),
            .init(color: .clear, location: 1.0),
        ]
        layer.stroke(
            fullPath,
            with: .linearGradient(Gradient(stops: coreStops), startPoint: p0, endPoint: pLast),
            style: StrokeStyle(lineWidth: rb.widthPt * 2.0, lineCap: .round, lineJoin: .round)
        )

        let coreStart = Int(Double(segs) * 0.55)
        var corePath = Path()
        for i in coreStart...segs {
            let pt = pts[i]
            if i == coreStart { corePath.move(to: pt) } else { corePath.addLine(to: pt) }
        }
        layer.stroke(
            corePath,
            with: .color(ribbon.spark.opacity((dark ? 0.62 : 0.45) * seasonScale)),
            style: StrokeStyle(lineWidth: 1.05, lineCap: .round)
        )

        if Double(pLast.x) > -10 && Double(pLast.x) < width + 10 {
            let r: Double = 13.0
            let orbStops: [Gradient.Stop] = [
                .init(color: ribbon.spark.opacity((dark ? 0.72 : 0.55) * seasonScale), location: 0),
                .init(color: ribbon.core.opacity(0.28 * seasonScale), location: 0.45),
                .init(color: .clear, location: 1.0),
            ]
            layer.fill(
                Path(ellipseIn: CGRect(x: Double(pLast.x) - r, y: Double(pLast.y) - r, width: r * 2, height: r * 2)),
                with: .radialGradient(Gradient(stops: orbStops), center: pLast, startRadius: 0, endRadius: r)
            )
        }
    }

    private func drawFractalBranch(
        in layer: inout GraphicsContext,
        len: Double,
        progress: Double,
        color: Color,
        alpha: Double,
        lineWidth: Double,
        depth: Int
    ) {
        guard progress > 0, len >= 2 else { return }
        let curLen = len * min(1.0, progress)
        var path = Path()
        path.move(to: .zero)
        path.addLine(to: CGPoint(x: 0, y: -curLen))
        layer.stroke(path, with: .color(color.opacity(alpha)), style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))

        if depth > 0 && progress > 0.35 {
            let subProg = (progress - 0.35) / 0.65
            for (ratio, subRatio) in [(0.46, 0.38), (0.74, 0.24)] {
                let by = -len * ratio
                if abs(by) <= curLen {
                    for dir in [-1.0, 1.0] {
                        layer.drawLayer { branchLayer in
                            branchLayer.translateBy(x: 0, y: by)
                            branchLayer.rotate(by: .radians(dir * Double.pi / 3.0))
                            drawFractalBranch(
                                in: &branchLayer,
                                len: len * subRatio,
                                progress: subProg,
                                color: color,
                                alpha: alpha * 0.88,
                                lineWidth: lineWidth * 0.72,
                                depth: depth - 1
                            )
                        }
                    }
                }
            }
        }
    }

    private func drawGrowingBloom(
        in context: inout GraphicsContext,
        bloom: GrowingBloomItem,
        size: CGSize,
        ribbon: (core: Color, glow: Color, spark: Color),
        season: SeasonalTheme,
        dark: Bool
    ) {
        let growth: Double
        let alphaEnv: Double
        if bloom.age < bloom.growDur {
            let p = bloom.age / bloom.growDur
            growth = 1.0 - pow(1.0 - p, 3)
            alphaEnv = min(1.0, p * 2.2)
        } else if bloom.age < bloom.growDur + bloom.holdDur {
            growth = 1.0
            alphaEnv = 1.0
        } else {
            let p = (bloom.age - bloom.growDur - bloom.holdDur) / bloom.fadeDur
            growth = 1.0
            alphaEnv = max(0.0, 1.0 - p)
        }
        guard alphaEnv > 0.01 else { return }

        let baseAlpha = alphaEnv * (dark ? 0.64 : 0.56)
        let cx = bloom.xNorm * size.width
        let cy = bloom.yNorm * size.height

        context.drawLayer { layer in
            if dark { layer.blendMode = .plusLighter }
            layer.translateBy(x: cx, y: cy)
            layer.rotate(by: .radians(bloom.rot))

            let haloR = max(4.0, bloom.maxR * growth * 1.18)
            layer.fill(
                Path(ellipseIn: CGRect(x: -haloR, y: -haloR, width: haloR * 2, height: haloR * 2)),
                with: .radialGradient(
                    Gradient(stops: [
                        .init(color: ribbon.glow.opacity(baseAlpha * 0.22), location: 0),
                        .init(color: ribbon.core.opacity(baseAlpha * 0.07), location: 0.65),
                        .init(color: .clear, location: 1.0),
                    ]),
                    center: .zero,
                    startRadius: 0,
                    endRadius: haloR
                )
            )

            switch season {
            case .christmas:
                for i in 0..<6 {
                    layer.drawLayer { arm in
                        arm.rotate(by: .radians(Double(i) * Double.pi / 3.0))
                        drawFractalBranch(
                            in: &arm,
                            len: bloom.maxR,
                            progress: growth,
                            color: ribbon.core,
                            alpha: baseAlpha,
                            lineWidth: 1.5,
                            depth: 2
                        )
                    }
                }
                if growth > 0.25 {
                    let pR = bloom.maxR * 0.26 * min(1.0, (growth - 0.25) / 0.75)
                    var hex = Path()
                    for i in 0..<6 {
                        let a = Double(i) * (Double.pi / 3.0) + Double.pi / 6.0
                        let pt = CGPoint(x: cos(a) * pR, y: sin(a) * pR)
                        if i == 0 { hex.move(to: pt) } else { hex.addLine(to: pt) }
                    }
                    hex.closeSubpath()
                    layer.stroke(hex, with: .color(ribbon.spark.opacity(baseAlpha * 0.85)), lineWidth: 1.05)
                }
            case .hariRaya:
                let r = bloom.maxR * growth
                let s = r * 0.68
                for k in 0..<2 {
                    layer.drawLayer { sq in
                        sq.rotate(by: .radians(Double(k) * Double.pi / 4.0))
                        sq.stroke(Path(CGRect(x: -s, y: -s, width: s * 2, height: s * 2)), with: .color(ribbon.core.opacity(baseAlpha)), lineWidth: 1.25)
                    }
                }
                if growth > 0.35 {
                    let ir = r * 0.35
                    layer.stroke(Path(ellipseIn: CGRect(x: -ir, y: -ir, width: ir * 2, height: ir * 2)), with: .color(ribbon.spark.opacity(baseAlpha * 0.9)), lineWidth: 1.1)
                }
                layer.fill(Path(ellipseIn: CGRect(x: -2.4, y: -2.4, width: 4.8, height: 4.8)), with: .color(ribbon.spark.opacity(baseAlpha)))
            case .chineseNewYear:
                let r = bloom.maxR * growth
                for i in 0..<5 {
                    layer.drawLayer { petal in
                        petal.rotate(by: .radians(Double(i) * Double.pi * 2.0 / 5.0))
                        let rect = CGRect(x: -r * 0.25, y: -r * 0.98, width: r * 0.5, height: r * 0.96)
                        petal.fill(Path(ellipseIn: rect), with: .color(ribbon.glow.opacity(baseAlpha * 0.18)))
                        petal.stroke(Path(ellipseIn: rect), with: .color(ribbon.core.opacity(baseAlpha)), lineWidth: 1.25)
                    }
                }
                var arc = Path()
                arc.addArc(center: .zero, radius: r * 0.95, startAngle: .degrees(-90), endAngle: .degrees(-90 + 360 * growth), clockwise: false)
                layer.stroke(arc, with: .color(ribbon.spark.opacity(baseAlpha * 0.72)), style: StrokeStyle(lineWidth: 1.05, lineCap: .round))
            case .deepavali, .normal:
                let r = bloom.maxR * growth
                for i in 0..<12 {
                    layer.drawLayer { petal in
                        petal.rotate(by: .radians(Double(i) * Double.pi * 2.0 / 12.0))
                        var p = Path()
                        p.move(to: .zero)
                        p.addQuadCurve(to: CGPoint(x: 0, y: -r * 0.92), control: CGPoint(x: r * 0.2, y: -r * 0.45))
                        p.addQuadCurve(to: .zero, control: CGPoint(x: -r * 0.2, y: -r * 0.45))
                        p.closeSubpath()
                        petal.fill(p, with: .color(ribbon.glow.opacity(baseAlpha * 0.15)))
                        petal.stroke(p, with: .color(ribbon.core.opacity(baseAlpha)), lineWidth: 1.15)
                    }
                }
                let ir = r * 0.36
                layer.stroke(Path(ellipseIn: CGRect(x: -ir, y: -ir, width: ir * 2, height: ir * 2)), with: .color(ribbon.spark.opacity(baseAlpha * 0.7)), lineWidth: 1.05)
            }
        }
    }

    private func drawAmbientParticles(
        in context: inout GraphicsContext,
        particles: [AmbientParticleItem],
        t: Double,
        particleColors: [Color],
        ribbon: (core: Color, glow: Color, spark: Color),
        season: SeasonalTheme
    ) {
        guard !particleColors.isEmpty else { return }
        for p in particles {
            let col = particleColors[p.colorIdx % particleColors.count]
            let tw = (season == .hariRaya || season == .deepavali) ? (0.72 + 0.28 * sin(t * 2.4 + p.phase)) : 1.0
            let effAlpha = min(1.0, max(0.0, p.alpha * tw))
            let center = CGPoint(x: p.x, y: p.y)

            context.drawLayer { layer in
                layer.translateBy(x: center.x, y: center.y)
                layer.rotate(by: .radians(p.rot))

                if season == .christmas {
                    switch p.kind {
                    case .bokeh:
                        let r = p.r
                        layer.fill(
                            Path(ellipseIn: CGRect(x: -r, y: -r, width: r * 2, height: r * 2)),
                            with: .radialGradient(
                                Gradient(stops: [
                                    .init(color: col.opacity(effAlpha * 0.9), location: 0),
                                    .init(color: col.opacity(effAlpha * 0.35), location: 0.55),
                                    .init(color: .clear, location: 1),
                                ]),
                                center: .zero,
                                startRadius: 0,
                                endRadius: r
                            )
                        )
                    case .fluffy1, .fluffy2:
                        let puffs: [(Double, Double, Double)] = p.kind == .fluffy1
                            ? [(0, 0, 0.72), (-0.42, -0.28, 0.56), (0.45, -0.18, 0.60), (-0.22, 0.44, 0.54), (0.38, 0.38, 0.48)]
                            : [(0, 0, 0.68), (-0.38, 0.24, 0.58), (0.40, -0.30, 0.54), (-0.28, -0.40, 0.48), (0.48, 0.24, 0.48)]
                        let haloR = p.r * 1.65
                        layer.fill(
                            Path(ellipseIn: CGRect(x: -haloR, y: -haloR, width: haloR * 2, height: haloR * 2)),
                            with: .radialGradient(
                                Gradient(stops: [
                                    .init(color: col.opacity(effAlpha * 0.32), location: 0),
                                    .init(color: ribbon.glow.opacity(effAlpha * 0.14), location: 0.55),
                                    .init(color: .clear, location: 1),
                                ]),
                                center: .zero,
                                startRadius: 0,
                                endRadius: haloR
                            )
                        )
                        for (dx, dy, scaleR) in puffs {
                            let pr = p.r * scaleR
                            let pt = CGPoint(x: dx * p.r, y: dy * p.r)
                            layer.fill(
                                Path(ellipseIn: CGRect(x: pt.x - pr, y: pt.y - pr, width: pr * 2, height: pr * 2)),
                                with: .radialGradient(
                                    Gradient(stops: [
                                        .init(color: col.opacity(effAlpha * 0.88), location: 0),
                                        .init(color: col.opacity(effAlpha * 0.42), location: 0.55),
                                        .init(color: .clear, location: 1),
                                    ]),
                                    center: pt,
                                    startRadius: 0,
                                    endRadius: pr
                                )
                            )
                        }
                    case .mist:
                        let r = p.r * 1.45
                        layer.fill(
                            Path(ellipseIn: CGRect(x: -r, y: -r, width: r * 2, height: r * 2)),
                            with: .radialGradient(
                                Gradient(stops: [
                                    .init(color: col.opacity(effAlpha * 0.9), location: 0),
                                    .init(color: col.opacity(effAlpha * 0.48), location: 0.35),
                                    .init(color: .clear, location: 1),
                                ]),
                                center: .zero,
                                startRadius: 0,
                                endRadius: r
                            )
                        )
                    case .dendrite:
                        layer.scaleBy(x: 1.0, y: max(0.28, abs(cos(p.tumble))))
                        let cr = p.r * 1.15
                        layer.fill(
                            Path(ellipseIn: CGRect(x: -cr * 1.3, y: -cr * 1.3, width: cr * 2.6, height: cr * 2.6)),
                            with: .radialGradient(
                                Gradient(colors: [col.opacity(effAlpha * 0.36), .clear]),
                                center: .zero,
                                startRadius: 0,
                                endRadius: cr * 1.3
                            )
                        )
                        var arms = Path()
                        for i in 0..<6 {
                            let a = Double(i) * (Double.pi / 3.0)
                            arms.move(to: .zero)
                            arms.addLine(to: CGPoint(x: cos(a) * cr, y: sin(a) * cr))
                            let bx = cos(a) * cr * 0.56
                            let by = sin(a) * cr * 0.56
                            let wing = cr * 0.30
                            arms.move(to: CGPoint(x: bx, y: by))
                            arms.addLine(to: CGPoint(x: bx + cos(a + 0.65) * wing, y: by + sin(a + 0.65) * wing))
                            arms.move(to: CGPoint(x: bx, y: by))
                            arms.addLine(to: CGPoint(x: bx + cos(a - 0.65) * wing, y: by + sin(a - 0.65) * wing))
                        }
                        layer.stroke(arms, with: .color(col.opacity(effAlpha * 0.92)), style: StrokeStyle(lineWidth: 1.05, lineCap: .round))
                    case .plate:
                        layer.scaleBy(x: 1.0, y: max(0.28, abs(cos(p.tumble))))
                        let hr = p.r * 1.05
                        var hex = Path()
                        for i in 0..<6 {
                            let a = Double(i) * (Double.pi / 3.0)
                            let pt = CGPoint(x: cos(a) * hr, y: sin(a) * hr)
                            if i == 0 { hex.move(to: pt) } else { hex.addLine(to: pt) }
                        }
                        hex.closeSubpath()
                        layer.fill(hex, with: .color(col.opacity(effAlpha * 0.58)))
                        layer.stroke(hex, with: .color(col.opacity(effAlpha * 0.9)), lineWidth: 1.0)
                    default:
                        break
                    }
                } else {
                    switch p.kind {
                    case .star:
                        var path = Path()
                        for k in 0..<8 {
                            let rad = k % 2 == 0 ? p.r * 1.45 : p.r * 0.42
                            let a = Double(k) * (Double.pi / 4.0)
                            let pt = CGPoint(x: cos(a) * rad, y: sin(a) * rad)
                            if k == 0 { path.move(to: pt) } else { path.addLine(to: pt) }
                        }
                        path.closeSubpath()
                        layer.fill(path, with: .color(col.opacity(effAlpha)))
                    case .petal:
                        layer.scaleBy(x: 1.0, y: max(0.32, abs(cos(p.tumble))))
                        layer.fill(
                            Path(ellipseIn: CGRect(x: -p.r * 1.15, y: -p.r * 0.55, width: p.r * 2.3, height: p.r * 1.1)),
                            with: .color(col.opacity(effAlpha))
                        )
                    default:
                        let gr = p.r * 2.1
                        layer.fill(
                            Path(ellipseIn: CGRect(x: -gr, y: -gr, width: gr * 2, height: gr * 2)),
                            with: .radialGradient(
                                Gradient(stops: [
                                    .init(color: ribbon.spark.opacity(effAlpha), location: 0),
                                    .init(color: col.opacity(effAlpha * 0.45), location: 0.5),
                                    .init(color: .clear, location: 1),
                                ]),
                                center: .zero,
                                startRadius: 0,
                                endRadius: gr
                            )
                        )
                    }
                }
            }
        }
    }

    private func drawSnowpack(
        in context: inout GraphicsContext,
        size: CGSize,
        engine: SeasonalPhysicsEngine,
        snow: (top: Color, mid: Color, shadow: Color, ridge: Color),
        spark: Color,
        t: Double,
        dark: Bool
    ) {
        let cols = engine.cols
        guard cols >= 2 else { return }
        let sh = engine.snowHeight
        let colW = engine.colWidth
        var minTopY = size.height - 4

        var ridgePath = Path()
        ridgePath.move(to: CGPoint(x: 0, y: size.height))
        for c in 0..<cols {
            let x = Double(c) * colW
            let drift = sh[c] * 1.18 + 3.0 + sin(Double(c) * 0.14 + 1.2) * 2.5
            let y = size.height - drift
            if y < minTopY { minTopY = y }
            ridgePath.addLine(to: CGPoint(x: x, y: y))
        }
        ridgePath.addLine(to: CGPoint(x: size.width + colW, y: size.height))
        ridgePath.closeSubpath()
        context.fill(ridgePath, with: .color(snow.ridge.opacity(dark ? 0.46 : 0.72)))

        var crestPath = Path()
        crestPath.move(to: CGPoint(x: 0, y: size.height - sh[0]))
        for c in 0..<(cols - 1) {
            let x0 = Double(c) * colW
            let y0 = size.height - sh[c]
            let x1 = Double(c + 1) * colW
            let y1 = size.height - sh[c + 1]
            crestPath.addQuadCurve(to: CGPoint(x: (x0 + x1) * 0.5, y: (y0 + y1) * 0.5), control: CGPoint(x: x0, y: y0))
        }

        var bodyPath = crestPath
        bodyPath.addLine(to: CGPoint(x: size.width + colW, y: size.height))
        bodyPath.addLine(to: CGPoint(x: 0, y: size.height))
        bodyPath.closeSubpath()

        context.fill(
            bodyPath,
            with: .linearGradient(
                Gradient(stops: [
                    .init(color: snow.top.opacity(dark ? 0.94 : 0.98), location: 0),
                    .init(color: snow.mid.opacity(dark ? 0.88 : 0.95), location: 0.45),
                    .init(color: snow.shadow.opacity(dark ? 0.84 : 0.90), location: 1.0),
                ]),
                startPoint: CGPoint(x: 0, y: max(0, minTopY)),
                endPoint: CGPoint(x: 0, y: size.height)
            )
        )

        context.stroke(
            crestPath,
            with: .color(snow.top.opacity(dark ? 0.72 : 0.95)),
            style: StrokeStyle(lineWidth: 1.25, lineCap: .round)
        )

        for g in engine.glitters {
            let c = min(cols - 1, max(0, g.col))
            let colH = sh[c]
            if colH < 5 { continue }
            let tw = pow(max(0.0, sin(t * g.speed + g.phase)), 7.0)
            if tw < 0.08 { continue }
            let r = g.r * (0.6 + tw * 0.7)
            let gx = Double(c) * colW
            let gy = size.height - colH * 0.65
            context.fill(
                Path(ellipseIn: CGRect(x: gx - r, y: gy - r, width: r * 2, height: r * 2)),
                with: .color(spark.opacity(tw * 0.75))
            )
        }
    }
}

private struct SeasonalMonogramBadge: View {
    let season: SeasonalTheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var breathe = false

    var body: some View {
        ZStack {
            Circle()
                .fill(GrColors.surfaceLowest)
                .frame(width: 38, height: 38)
            Circle()
                .stroke(GrColors.border, lineWidth: 1)
                .frame(width: 38, height: 38)

            Canvas { context, size in
                let cx = size.width * 0.5
                let cy = size.height * 0.5
                let r = min(size.width, size.height) * 0.42
                let style = StrokeStyle(lineWidth: 1.25, lineCap: .round, lineJoin: .round)
                let ink = GrColors.seasonAccent2

                switch season {
                case .christmas:
                    var lines = Path()
                    for i in 0..<3 {
                        let a = Double(i) * (Double.pi / 3.0)
                        lines.move(to: CGPoint(x: cx - cos(a) * r, y: cy - sin(a) * r))
                        lines.addLine(to: CGPoint(x: cx + cos(a) * r, y: cy + sin(a) * r))
                    }
                    context.stroke(lines, with: .color(ink), style: style)
                    let ir = r * 0.22
                    context.stroke(Path(ellipseIn: CGRect(x: cx - ir, y: cy - ir, width: ir * 2, height: ir * 2)), with: .color(ink), style: style)
                case .hariRaya:
                    var arc = Path()
                    arc.addArc(center: CGPoint(x: cx, y: cy), radius: r * 0.85, startAngle: .degrees(35), endAngle: .degrees(285), clockwise: false)
                    context.stroke(arc, with: .color(ink), style: style)
                    var plus = Path()
                    plus.move(to: CGPoint(x: cx + r * 0.42, y: cy - r * 0.58))
                    plus.addLine(to: CGPoint(x: cx + r * 0.42, y: cy - r * 0.14))
                    plus.move(to: CGPoint(x: cx + r * 0.20, y: cy - r * 0.36))
                    plus.addLine(to: CGPoint(x: cx + r * 0.64, y: cy - r * 0.36))
                    context.stroke(plus, with: .color(ink), style: style)
                case .chineseNewYear:
                    var lantern = Path()
                    lantern.move(to: CGPoint(x: cx, y: cy - r))
                    lantern.addLine(to: CGPoint(x: cx, y: cy - r * 0.72))
                    lantern.addRoundedRect(in: CGRect(x: cx - r * 0.62, y: cy - r * 0.72, width: r * 1.24, height: r * 1.44), cornerSize: CGSize(width: r * 0.6, height: r * 0.6))
                    lantern.move(to: CGPoint(x: cx, y: cy - r * 0.72))
                    lantern.addLine(to: CGPoint(x: cx, y: cy + r * 0.72))
                    context.stroke(lantern, with: .color(ink), style: style)
                case .deepavali, .normal:
                    var flame = Path()
                    flame.move(to: CGPoint(x: cx, y: cy - r * 0.92))
                    flame.addQuadCurve(to: CGPoint(x: cx, y: cy - r * 0.05), control: CGPoint(x: cx + r * 0.36, y: cy - r * 0.28))
                    flame.addQuadCurve(to: CGPoint(x: cx, y: cy - r * 0.92), control: CGPoint(x: cx - r * 0.36, y: cy - r * 0.28))
                    flame.closeSubpath()
                    context.stroke(flame, with: .color(ink), style: style)

                    var bowl = Path()
                    bowl.move(to: CGPoint(x: cx - r * 0.85, y: cy + r * 0.18))
                    bowl.addQuadCurve(to: CGPoint(x: cx + r * 0.85, y: cy + r * 0.18), control: CGPoint(x: cx, y: cy + r * 0.98))
                    bowl.closeSubpath()
                    context.stroke(bowl, with: .color(ink), style: style)
                }
            }
            .frame(width: 20, height: 20)
            .scaleEffect(breathe ? 1.045 : 0.96)
        }
        .onAppear {
            if MotionPolicy.allowsContinuousMotion(reduceMotion: reduceMotion) {
                withAnimation(.easeInOut(duration: 2.2).repeatForever(autoreverses: true)) {
                    breathe = true
                }
            }
        }
    }
}

public struct SeasonalGreetingBanner: View {
    public let season: SeasonalTheme
    public let lang: String
    public let onCelebrate: () -> Void

    public init(season: SeasonalTheme, lang: String, onCelebrate: @escaping () -> Void) {
        self.season = season
        self.lang = lang
        self.onCelebrate = onCelebrate
    }

    public var body: some View {
        if season == .normal {
            EmptyView()
        } else {
            let info = bannerInfo
            HStack(spacing: 12) {
                SeasonalMonogramBadge(season: season)

                VStack(alignment: .leading, spacing: 2) {
                    Text(L10n.tr(info.titleKey, lang: lang))
                        .font(.system(size: 16, weight: .semibold, design: .serif))
                        .foregroundStyle(GrColors.text)
                    Text(L10n.tr(info.subKey, lang: lang))
                        .font(GrTypography.caption)
                        .foregroundStyle(GrColors.muted)
                }

                Spacer(minLength: 4)

                Button(action: onCelebrate) {
                    Label(L10n.tr("season_celebrate", lang: lang), systemImage: "sparkles")
                        .font(GrTypography.badge)
                        .foregroundStyle(GrColors.primary)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(GrColors.surfaceLowest)
                        .clipShape(Capsule())
                        .overlay(
                            Capsule().stroke(GrColors.border, lineWidth: 1)
                        )
                }
                .buttonStyle(.plain)
            }
            .grCard(background: GrColors.primarySoft, border: GrColors.border)
        }
    }

    private var bannerInfo: (titleKey: String, subKey: String) {
        switch season {
        case .christmas:
            return ("season_banner_christmas_title", "season_banner_christmas_sub")
        case .hariRaya:
            return ("season_banner_raya_title", "season_banner_raya_sub")
        case .chineseNewYear:
            return ("season_banner_cny_title", "season_banner_cny_sub")
        case .deepavali:
            return ("season_banner_deepavali_title", "season_banner_deepavali_sub")
        case .normal:
            return ("", "")
        }
    }
}

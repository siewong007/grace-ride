import GraceRideKit
import Observation
import SwiftUI
import UIKit

private final class SeasonalMirrorBox: @unchecked Sendable {
    private let lock = NSLock()
    private var value: SeasonalTheme = .normal

    func get() -> SeasonalTheme {
        lock.withLock { value }
    }

    func set(_ next: SeasonalTheme) {
        lock.withLock { value = next }
    }
}

@MainActor
@Observable
public final class SeasonalColorStore {
    public static let shared = SeasonalColorStore()
    private nonisolated static let mirror = SeasonalMirrorBox()

    public var season: SeasonalTheme = .normal {
        didSet {
            Self.mirror.set(season)
        }
    }

    public nonisolated static var currentSeason: SeasonalTheme {
        mirror.get()
    }

    private init() {}
}

public extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }

    static func adaptive(light: UInt32, dark: UInt32, alpha: Double = 1.0) -> Color {
        Color(uiColor: UIColor { traits in
            let hex = traits.userInterfaceStyle == .dark ? dark : light
            return UIColor(
                red: CGFloat((hex >> 16) & 0xFF) / 255.0,
                green: CGFloat((hex >> 8) & 0xFF) / 255.0,
                blue: CGFloat(hex & 0xFF) / 255.0,
                alpha: alpha
            )
        })
    }
}

private struct SeasonalHexPalette {
    let primaryLight: UInt32, primaryDark: UInt32
    let primaryHoverLight: UInt32, primaryHoverDark: UInt32
    let primarySoftLight: UInt32, primarySoftDark: UInt32
    let primaryInkLight: UInt32, primaryInkDark: UInt32
    let btnBgLight: UInt32, btnBgDark: UInt32
    let btnInkLight: UInt32, btnInkDark: UInt32
    let bgLight: UInt32, bgDark: UInt32
    let surface2Light: UInt32, surface2Dark: UInt32
    let surfaceLowestLight: UInt32, surfaceLowestDark: UInt32
    let surfaceLowLight: UInt32, surfaceLowDark: UInt32
    let surfaceContainerLight: UInt32, surfaceContainerDark: UInt32
    let surfaceHighLight: UInt32, surfaceHighDark: UInt32
    let surfaceHighestLight: UInt32, surfaceHighestDark: UInt32
    let borderLight: UInt32, borderDark: UInt32
    let accent2Light: UInt32, accent2Dark: UInt32
    let particleLight: [UInt32]
    let particleDark: [UInt32]
    let garlandLight: [UInt32]
    let garlandDark: [UInt32]
    let cordLight: UInt32, cordDark: UInt32
    let glowLight: UInt32, glowDark: UInt32

    static func forSeason(_ season: SeasonalTheme) -> SeasonalHexPalette {
        switch season {
        case .normal:
            return SeasonalHexPalette(
                primaryLight: 0x1F5DB4, primaryDark: 0x7AA7EE,
                primaryHoverLight: 0x194E9C, primaryHoverDark: 0x9ABDF3,
                primarySoftLight: 0xEEF3FB, primarySoftDark: 0x1B2432,
                primaryInkLight: 0xFFFFFF, primaryInkDark: 0x0B1730,
                btnBgLight: 0x1F5DB4, btnBgDark: 0x7AA7EE,
                btnInkLight: 0xFFFFFF, btnInkDark: 0x0B1730,
                bgLight: 0xFFFFFF, bgDark: 0x141517,
                surface2Light: 0xF4F4F3, surface2Dark: 0x1F2124,
                surfaceLowestLight: 0xFFFFFF, surfaceLowestDark: 0x0E0F11,
                surfaceLowLight: 0xFAF9F7, surfaceLowDark: 0x191B1E,
                surfaceContainerLight: 0xF5F5F4, surfaceContainerDark: 0x1F2124,
                surfaceHighLight: 0xEFEFEE, surfaceHighDark: 0x272A2E,
                surfaceHighestLight: 0xE8E8E6, surfaceHighestDark: 0x30343A,
                borderLight: 0xE6E6E6, borderDark: 0x2E3135,
                accent2Light: 0xE8462F, accent2Dark: 0xE8462F,
                particleLight: [],
                particleDark: [],
                garlandLight: [],
                garlandDark: [],
                cordLight: 0xE6E6E6, cordDark: 0x2E3135,
                glowLight: 0xFFFFFF, glowDark: 0x141517
            )
        case .christmas:
            return SeasonalHexPalette(
                primaryLight: 0x1E5B73, primaryDark: 0x7BD3F7,
                primaryHoverLight: 0x17495D, primaryHoverDark: 0x9FE0FA,
                primarySoftLight: 0xE5F1F7, primarySoftDark: 0x102638,
                primaryInkLight: 0xFFFFFF, primaryInkDark: 0x071923,
                btnBgLight: 0x1E5B73, btnBgDark: 0x1E6D8C,
                btnInkLight: 0xFFFFFF, btnInkDark: 0xFFFFFF,
                bgLight: 0xF3F8FC, bgDark: 0x0B1520,
                surface2Light: 0xE7F1F8, surface2Dark: 0x122131,
                surfaceLowestLight: 0xFCFEFF, surfaceLowestDark: 0x101E2D,
                surfaceLowLight: 0xF6FBFE, surfaceLowDark: 0x142536,
                surfaceContainerLight: 0xECF5FA, surfaceContainerDark: 0x182C40,
                surfaceHighLight: 0xE2EEF6, surfaceHighDark: 0x1D3146,
                surfaceHighestLight: 0xD8E7F2, surfaceHighestDark: 0x253C54,
                borderLight: 0xCBE0EE, borderDark: 0x20374D,
                accent2Light: 0x7BD3F7, accent2Dark: 0xB8ECFF,
                particleLight: [0xFFFFFF, 0xE2F3FD, 0x8CC9E8],
                particleDark: [0xFFFFFF, 0xE2F6FF, 0x7BD3F7],
                garlandLight: [0x9EDDF9, 0xE8F7FF, 0x5CA9CE, 0xC7EBFC],
                garlandDark: [0x7BD3F7, 0xD8F5FF, 0x56B8A8, 0xA6D8FF],
                cordLight: 0x4E86A0, cordDark: 0x3A6B82,
                glowLight: 0xBFE6FA, glowDark: 0x3A88AE
            )
        case .hariRaya:
            return SeasonalHexPalette(
                primaryLight: 0x165B4B, primaryDark: 0x6BC7A8,
                primaryHoverLight: 0x10473A, primaryHoverDark: 0x8AD7BD,
                primarySoftLight: 0xE5EFEA, primarySoftDark: 0x122922,
                primaryInkLight: 0xFFFFFF, primaryInkDark: 0x072219,
                btnBgLight: 0x165B4B, btnBgDark: 0x165B4B,
                btnInkLight: 0xFFFFFF, btnInkDark: 0xFFFFFF,
                bgLight: 0xF5F7F5, bgDark: 0x0D1613,
                surface2Light: 0xEAEFEA, surface2Dark: 0x15221E,
                surfaceLowestLight: 0xFCFDFC, surfaceLowestDark: 0x12201B,
                surfaceLowLight: 0xF3F7F4, surfaceLowDark: 0x162520,
                surfaceContainerLight: 0xEBF1EC, surfaceContainerDark: 0x1A2C26,
                surfaceHighLight: 0xE2EBE4, surfaceHighDark: 0x1F332C,
                surfaceHighestLight: 0xD7E2D9, surfaceHighestDark: 0x283E36,
                borderLight: 0xCEDCCF, borderDark: 0x243831,
                accent2Light: 0xC9A66B, accent2Dark: 0xE2C384,
                particleLight: [0xC9A66B, 0xDFC38E, 0x2E7D67],
                particleDark: [0xE2C384, 0xF2DFB4, 0x6BC7A8],
                garlandLight: [0xC9A66B, 0x2E7D67, 0xE0C694, 0x165B4B],
                garlandDark: [0xE2C384, 0x6BC7A8, 0xF2DFB4, 0x8AD7BD],
                cordLight: 0x4E7F70, cordDark: 0x3D6B5B,
                glowLight: 0xDEC592, glowDark: 0x587C64
            )
        case .chineseNewYear:
            return SeasonalHexPalette(
                primaryLight: 0x8C2D2B, primaryDark: 0xE0867E,
                primaryHoverLight: 0x702220, primaryHoverDark: 0xEC9E97,
                primarySoftLight: 0xF5E8E6, primarySoftDark: 0x2C1919,
                primaryInkLight: 0xFFFFFF, primaryInkDark: 0x270B0A,
                btnBgLight: 0x8C2D2B, btnBgDark: 0x8C2D2B,
                btnInkLight: 0xFFFFFF, btnInkDark: 0xFFFFFF,
                bgLight: 0xFAF6F3, bgDark: 0x171010,
                surface2Light: 0xF2EAE4, surface2Dark: 0x221717,
                surfaceLowestLight: 0xFEFBF9, surfaceLowestDark: 0x1E1414,
                surfaceLowLight: 0xF8F2EE, surfaceLowDark: 0x231818,
                surfaceContainerLight: 0xF1E9E3, surfaceContainerDark: 0x281C1C,
                surfaceHighLight: 0xE9DFD8, surfaceHighDark: 0x302121,
                surfaceHighestLight: 0xE0D4CB, surfaceHighestDark: 0x3A2929,
                borderLight: 0xE2D0C5, borderDark: 0x3B2828,
                accent2Light: 0xC9A25B, accent2Dark: 0xE6C17A,
                particleLight: [0xC9A25B, 0xDFBD80, 0xA84441],
                particleDark: [0xE6C17A, 0xF3D9A6, 0xE0867E],
                garlandLight: [0xC9A25B, 0x8C2D2B, 0xE2C692, 0xB44D49],
                garlandDark: [0xE6C17A, 0xE0867E, 0xF3D9A6, 0xC96A62],
                cordLight: 0x9A554E, cordDark: 0x7A4340,
                glowLight: 0xE6CB9A, glowDark: 0x7E563B
            )
        case .deepavali:
            return SeasonalHexPalette(
                primaryLight: 0x4A3870, primaryDark: 0xB49EE6,
                primaryHoverLight: 0x3B2C5B, primaryHoverDark: 0xC8B7EE,
                primarySoftLight: 0xECE6F6, primarySoftDark: 0x211B33,
                primaryInkLight: 0xFFFFFF, primaryInkDark: 0x19112A,
                btnBgLight: 0x4A3870, btnBgDark: 0x4A3870,
                btnInkLight: 0xFFFFFF, btnInkDark: 0xFFFFFF,
                bgLight: 0xF6F4FA, bgDark: 0x120F1C,
                surface2Light: 0xEDE9F5, surface2Dark: 0x1B1729,
                surfaceLowestLight: 0xFDFCFF, surfaceLowestDark: 0x181425,
                surfaceLowLight: 0xF4F0FA, surfaceLowDark: 0x1D182C,
                surfaceContainerLight: 0xECE7F5, surfaceContainerDark: 0x221C33,
                surfaceHighLight: 0xE3DDF0, surfaceHighDark: 0x28213B,
                surfaceHighestLight: 0xD8D0E8, surfaceHighestDark: 0x322A48,
                borderLight: 0xD5CDE4, borderDark: 0x312945,
                accent2Light: 0xD69B4D, accent2Dark: 0xEAB86D,
                particleLight: [0xD69B4D, 0xE8BC7C, 0x7A63A8],
                particleDark: [0xEAB86D, 0xF7D49A, 0xB49EE6],
                garlandLight: [0xD69B4D, 0x6B5399, 0xEBC88E, 0x4A3870],
                garlandDark: [0xEAB86D, 0xB49EE6, 0xF7D49A, 0x8E78C4],
                cordLight: 0x6B598C, cordDark: 0x594B7A,
                glowLight: 0xE8CA98, glowDark: 0x755D43
            )
        }
    }
}

/// Design tokens matching `frontend/src/styles.css` and `android/.../ui/theme/Color.kt` —
/// one background, one accent, borders instead of heavy shadows, with reactive seasonal overrides.
public enum GrColors {
    private static var palette: SeasonalHexPalette {
        SeasonalHexPalette.forSeason(SeasonalColorStore.currentSeason)
    }

    public static var primary: Color {
        let p = palette
        return Color.adaptive(light: p.primaryLight, dark: p.primaryDark)
    }
    public static var primaryHover: Color {
        let p = palette
        return Color.adaptive(light: p.primaryHoverLight, dark: p.primaryHoverDark)
    }
    public static var primarySoft: Color {
        let p = palette
        return Color.adaptive(light: p.primarySoftLight, dark: p.primarySoftDark)
    }
    public static var primaryInk: Color {
        let p = palette
        return Color.adaptive(light: p.primaryInkLight, dark: p.primaryInkDark)
    }
    public static var btnBg: Color {
        let p = palette
        return Color.adaptive(light: p.btnBgLight, dark: p.btnBgDark)
    }
    public static var btnInk: Color {
        let p = palette
        return Color.adaptive(light: p.btnInkLight, dark: p.btnInkDark)
    }

    public static var bg: Color {
        let p = palette
        return Color.adaptive(light: p.bgLight, dark: p.bgDark)
    }
    public static var surface2: Color {
        let p = palette
        return Color.adaptive(light: p.surface2Light, dark: p.surface2Dark)
    }
    public static var surfaceLowest: Color {
        let p = palette
        return Color.adaptive(light: p.surfaceLowestLight, dark: p.surfaceLowestDark)
    }
    public static var surfaceLow: Color {
        let p = palette
        return Color.adaptive(light: p.surfaceLowLight, dark: p.surfaceLowDark)
    }
    public static var surfaceContainer: Color {
        let p = palette
        return Color.adaptive(light: p.surfaceContainerLight, dark: p.surfaceContainerDark)
    }
    public static var surfaceHigh: Color {
        let p = palette
        return Color.adaptive(light: p.surfaceHighLight, dark: p.surfaceHighDark)
    }
    public static var surfaceHighest: Color {
        let p = palette
        return Color.adaptive(light: p.surfaceHighestLight, dark: p.surfaceHighestDark)
    }
    public static var border: Color {
        let p = palette
        return Color.adaptive(light: p.borderLight, dark: p.borderDark)
    }
    public static var seasonAccent2: Color {
        let p = palette
        return Color.adaptive(light: p.accent2Light, dark: p.accent2Dark)
    }

    public static func seasonalParticleColors(for season: SeasonalTheme, dark: Bool) -> [Color] {
        let p = SeasonalHexPalette.forSeason(season)
        return (dark ? p.particleDark : p.particleLight).map { Color(hex: $0) }
    }

    public static func seasonalGarlandColors(for season: SeasonalTheme, dark: Bool) -> [Color] {
        let p = SeasonalHexPalette.forSeason(season)
        return (dark ? p.garlandDark : p.garlandLight).map { Color(hex: $0) }
    }

    public static func seasonalCordColor(for season: SeasonalTheme, dark: Bool) -> Color {
        let p = SeasonalHexPalette.forSeason(season)
        return Color(hex: dark ? p.cordDark : p.cordLight)
    }

    public static func seasonalGlowColor(for season: SeasonalTheme, dark: Bool) -> Color {
        let p = SeasonalHexPalette.forSeason(season)
        return Color(hex: dark ? p.glowDark : p.glowLight)
    }

    public static func seasonalAuroraColors(for season: SeasonalTheme, dark: Bool) -> [Color] {
        switch season {
        case .normal: return []
        case .christmas:
            return (dark ? [0x4DD7D0, 0x7BD3F7, 0x8EB8FF] : [0x9CDDF8, 0xC2EBF9, 0x7BBCE6]).map { Color(hex: $0) }
        case .hariRaya:
            return (dark ? [0x3F9E7D, 0xB99757, 0x57B894] : [0xA5D1BE, 0xDFC79A, 0x7BB79E]).map { Color(hex: $0) }
        case .chineseNewYear:
            return (dark ? [0x9E4A45, 0xB88E4A, 0xBA665E] : [0xE2B8AE, 0xE5CFA2, 0xD49C95]).map { Color(hex: $0) }
        case .deepavali:
            return (dark ? [0x6A529B, 0xC2914C, 0x836AB5] : [0xC2B5DF, 0xE6CA9E, 0xA695CB]).map { Color(hex: $0) }
        }
    }

    public static func seasonalRibbonColors(for season: SeasonalTheme, dark: Bool) -> (core: Color, glow: Color, spark: Color) {
        switch season {
        case .normal:
            return (primary, .clear, primary)
        case .christmas:
            return (
                Color(hex: dark ? 0xB9ECFF : 0x67B9E0),
                Color(hex: dark ? 0x58BFEA : 0xBDE8FA),
                Color(hex: dark ? 0xE8F9FF : 0x1E5B73)
            )
        case .hariRaya:
            return (
                Color(hex: dark ? 0xE2C384 : 0xC9A66B),
                Color(hex: dark ? 0x92C7AE : 0xE6D0A3),
                Color(hex: dark ? 0xF3E5BE : 0x165B4B)
            )
        case .chineseNewYear:
            return (
                Color(hex: dark ? 0xE6C17A : 0xC9A25B),
                Color(hex: dark ? 0xCC8075 : 0xE4BD8C),
                Color(hex: dark ? 0xF6E2B8 : 0x8C2D2B)
            )
        case .deepavali:
            return (
                Color(hex: dark ? 0xEAB86D : 0xD69B4D),
                Color(hex: dark ? 0x9E87D4 : 0xBBA8DF),
                Color(hex: dark ? 0xFAF0D8 : 0x4A3870)
            )
        }
    }

    public static func seasonalSnowColors(for season: SeasonalTheme, dark: Bool) -> (top: Color, mid: Color, shadow: Color, ridge: Color) {
        if season == .christmas && dark {
            return (Color(hex: 0xF2F9FD), Color(hex: 0xD1E7F5), Color(hex: 0x6F9AB6), Color(hex: 0x456D89))
        }
        return (Color(hex: 0xFFFFFF), Color(hex: 0xEAF4FA), Color(hex: 0xC4DBE8), Color(hex: 0xD7EAF5))
    }

    public static let text = Color.adaptive(light: 0x1A1A1A, dark: 0xEDEDED)
    public static let muted = Color.adaptive(light: 0x6B6B6B, dark: 0xA3A3A3)

    public static let success = Color.adaptive(light: 0x2B7549, dark: 0x8FD4AC)
    public static let successSoft = Color.adaptive(light: 0xEEF6F1, dark: 0x1B2A22)
    public static let warning = Color.adaptive(light: 0x8A5800, dark: 0xE0B36A)
    public static let warningSoft = Color.adaptive(light: 0xFBF4E6, dark: 0x2C2417)
    public static let danger = Color.adaptive(light: 0xB4372F, dark: 0xF0938B)
    public static let dangerSoft = Color.adaptive(light: 0xFBEEEC, dark: 0x2E1D1B)
    public static let info = Color.adaptive(light: 0x2C5D9C, dark: 0x9DBCE8)
    public static let infoSoft = Color.adaptive(light: 0xEEF3FB, dark: 0x1B2432)

    public static let brandRed = Color(hex: 0xE8462F)
}

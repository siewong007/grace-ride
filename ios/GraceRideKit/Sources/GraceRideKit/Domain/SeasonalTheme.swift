import Foundation

public enum SeasonalTheme: String, CaseIterable, Codable, Sendable, Equatable {
    case normal
    case christmas
    case hariRaya = "hari_raya"
    case chineseNewYear = "chinese_new_year"
    case deepavali

    public static func parse(_ raw: String?) -> SeasonalTheme {
        guard let raw else { return .normal }
        let normalized = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return SeasonalTheme(rawValue: normalized) ?? .normal
    }
}

public struct ThemeConfigDto: Codable, Sendable, Equatable {
    public let seasonalTheme: String
    public let available: [String]?

    enum CodingKeys: String, CodingKey {
        case seasonalTheme = "seasonal_theme"
        case available
    }

    public init(seasonalTheme: String = "normal", available: [String]? = nil) {
        self.seasonalTheme = seasonalTheme
        self.available = available
    }
}

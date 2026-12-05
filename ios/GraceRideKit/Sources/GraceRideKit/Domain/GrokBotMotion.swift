import Foundation

public struct GrokEllipse: Equatable, Sendable {
    public let cx: Float
    public let cy: Float
    public let rx: Float
    public let ry: Float
    public let tilt: Float
    public let width: Float
    public let x1: Float
    public let y1: Float
    public let x2: Float
    public let y2: Float
    public let stops: [UInt32]

    public init(
        _ cx: Float, _ cy: Float, _ rx: Float, _ ry: Float, _ tilt: Float,
        _ width: Float, _ x1: Float, _ y1: Float, _ x2: Float, _ y2: Float,
        _ stops: [UInt32]
    ) {
        self.cx = cx
        self.cy = cy
        self.rx = rx
        self.ry = ry
        self.tilt = tilt
        self.width = width
        self.x1 = x1
        self.y1 = y1
        self.x2 = x2
        self.y2 = y2
        self.stops = stops
    }
}

public struct GrokArc: Equatable, Sendable {
    public let back: [[Float]]
    public let front: [[Float]]
}

public struct GrokStroke: Equatable, Sendable {
    public let points: [Float]
    public let ellipse: GrokEllipse
    public let alpha: Float
}

public struct GrokDot: Equatable, Sendable {
    public let x: Float
    public let y: Float
    public let r: Float
    public let argb: UInt32
    public let alpha: Float
}

public struct GrokAlertDot: Equatable, Sendable {
    public let x: Float
    public let y: Float
    public let argb: UInt32
    public let alpha: Float
}

public struct GrokEyePose: Equatable, Sendable {
    public var pill: GrokEyePill
    public var x: Float
    public var y: Float
    public var deg: Float
    public var sy: Float

    public init(pill: GrokEyePill, x: Float, y: Float, deg: Float, sy: Float = 1) {
        self.pill = pill
        self.x = x
        self.y = y
        self.deg = deg
        self.sy = sy
    }
}

public struct GrokMoveFrame: Equatable, Sendable {
    public let body: [Float]
    public let eyes: (GrokEyePose, GrokEyePose)
    public let eyeOpacity: Float
    public let backStrokes: [GrokStroke]
    public let frontStrokes: [GrokStroke]
    public let dotsBack: [GrokDot]
    public let dotsFront: [GrokDot]
    public let alertDot: GrokAlertDot?

    public static func == (lhs: GrokMoveFrame, rhs: GrokMoveFrame) -> Bool {
        lhs.body == rhs.body
            && lhs.eyes.0 == rhs.eyes.0
            && lhs.eyes.1 == rhs.eyes.1
            && lhs.eyeOpacity == rhs.eyeOpacity
            && lhs.backStrokes == rhs.backStrokes
            && lhs.frontStrokes == rhs.frontStrokes
            && lhs.dotsBack == rhs.dotsBack
            && lhs.dotsFront == rhs.dotsFront
            && lhs.alertDot == rhs.alertDot
    }
}

public enum GrokBotMotion {
    private static let coordCount = 386
    private static let tau = Double.pi * 2.0
    private static let degToRad = Double.pi / 180.0

    public static let oneShotMoves: Set<String> = [
        "thinking", "alert", "exclamation", "sleep", "orbit", "swirl", "burst", "comet",
    ]

    public static func clamp01(_ v: Float) -> Float {
        min(max(v, 0), 1)
    }

    private static func lerp(_ a: Float, _ b: Float, _ t: Float) -> Float {
        a + (b - a) * t
    }

    public static func easeOutCubic(_ x: Float) -> Float {
        1 - powf(1 - x, 3)
    }

    public static func easeInOutSine(_ x: Float) -> Float {
        Float(-(cos(Double.pi * Double(x)) - 1.0) / 2.0)
    }

    private static func easeOutQuart(_ x: Float) -> Float {
        1 - powf(1 - x, 4)
    }

    private static func bump(_ x: Float) -> Float {
        abs(x) >= 1 ? 0 : Float(0.5 * (1.0 + cos(Double.pi * Double(x))))
    }

    public static func pl(_ x: Float, _ tbl: [Float]) -> Float {
        if x <= tbl[0] { return tbl[1] }
        var i = 2
        while i < tbl.count {
            if x <= tbl[i] {
                let x0 = tbl[i - 2]
                let y0 = tbl[i - 1]
                return y0 + (tbl[i + 1] - y0) * (x - x0) / (tbl[i] - x0)
            }
            i += 2
        }
        return tbl[tbl.count - 1]
    }

    public static func thinkSwell(_ t: Float, _ idx: Int) -> Float {
        let ph = ((t - 0.05 - Float(idx) * 0.5).truncatingRemainder(dividingBy: 1.5) + 1.5)
            .truncatingRemainder(dividingBy: 1.5)
        if ph < 0.35 { return powf(ph / 0.35, 1.4) }
        return ph < 0.7 ? 1 : 0
    }

    public static func orbitRound(_ t: Float) -> Float {
        easeInOutSine(clamp01((t - 1.75) / 0.6))
    }

    public static func alertX(_ t: Float) -> Float {
        pl(t, alertXTable)
    }

    public static func mixArgb(_ a: UInt32, _ b: UInt32, _ t: Float) -> UInt32 {
        func ch(_ shift: UInt32) -> UInt32 {
            let ca = Float((a >> shift) & 255)
            let cb = Float((b >> shift) & 255)
            let mixed = Int(lerp(ca, cb, t).rounded())
            return UInt32(min(max(mixed, 0), 255))
        }
        return (0xFF << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
    }

    private static let inkStroke: UInt32 = 0xFF52525B
    private static let black: UInt32 = 0xFF000000

    public static func paletteInk(_ color: String) -> (solid: UInt32, deep: UInt32) {
        let p = GrokBotGeometry.colorPalettes[color] ?? GrokBotGeometry.colorPalettes["blue"]!
        let solid = color == "ink" ? inkStroke : p.stopColors[2]
        return (solid, mixArgb(p.stopColors[3], black, 0.55))
    }

    public static func ellArc(_ e: GrokEllipse, _ u0: Float, _ u1: Float) -> GrokArc {
        var back: [[Float]] = []
        var front: [[Float]] = []
        if u1 - u0 <= 0.002 { return GrokArc(back: back, front: front) }
        let cs = cos(Double(e.tilt) * degToRad)
        let sn = sin(Double(e.tilt) * degToRad)
        let n = max(2, Int(ceil(128.0 * Double(u1 - u0))))
        var pts: [Float] = []
        var runFront = false
        var side: Bool?
        var px: Float = 0
        var py: Float = 0

        func flush() {
            if pts.count >= 4 {
                if runFront { front.append(pts) } else { back.append(pts) }
            }
        }

        for i in 0...n {
            let th = tau * (Double(u0) + Double(u1 - u0) * Double(i) / Double(n))
            let lx = Double(e.rx) * cos(th)
            let ly = Double(e.ry) * sin(th)
            let x = Float(lx * cs - ly * sn + Double(e.cx))
            let y = Float(lx * sn + ly * cs + Double(e.cy))
            let isFront = cos(th) < 0.0
            if isFront != side {
                flush()
                pts = []
                if side != nil {
                    pts.append(px)
                    pts.append(py)
                }
                runFront = isFront
                side = isFront
            }
            pts.append(x)
            pts.append(y)
            px = x
            py = y
        }
        flush()
        return GrokArc(back: back, front: front)
    }

    public static let orbitRingIn: [[Float]] = [
        [0.07, 0, 0.1, 0.02, 0.15, 0.07, 0.2, 0.14, 0.25, 0.24, 0.3, 0.36, 0.35, 0.43, 0.4, 0.5, 0.45, 0.56, 0.5, 0.62, 0.55, 0.69, 0.6, 0.75, 0.65, 0.81, 0.7, 0.87, 0.75, 0.94, 0.8, 1],
        [0.17, 0, 0.2, 0.05, 0.25, 0.12, 0.3, 0.21, 0.35, 0.32, 0.4, 0.45, 0.45, 0.56, 0.5, 0.62, 0.55, 0.69, 0.6, 0.75, 0.65, 0.81, 0.7, 0.87, 0.75, 0.94, 0.8, 1],
        [0.28, 0, 0.3, 0.05, 0.35, 0.13, 0.4, 0.23, 0.45, 0.36, 0.5, 0.5, 0.55, 0.66, 0.6, 0.75, 0.65, 0.81, 0.7, 0.87, 0.75, 0.94, 0.8, 1],
        [0.39, 0, 0.4, 0.02, 0.45, 0.11, 0.5, 0.23, 0.55, 0.37, 0.6, 0.52, 0.65, 0.7, 0.7, 0.87, 0.75, 0.94, 0.8, 1],
        [0.53, 0, 0.55, 0.07, 0.6, 0.2, 0.65, 0.35, 0.7, 0.52, 0.75, 0.72, 0.8, 0.93, 0.85, 1],
        [0.655, 0, 0.7, 0.15, 0.75, 0.31, 0.8, 0.5, 0.85, 0.67, 0.92, 0.89, 0.95, 1],
    ]

    public static let orbitEyeL: [Float] = [0, 2.4, 7.5, -1.1, 17.5, -3.5, 22.5, -3.7, 30, -1.1, 37.5, 1.3, 47.5, 3.2, 52.5, 5.4, 62.5, 6.4, 72.5, 7.4, 82.5, 7.3, 90, 6.7, 97.5, 6.4, 105, 5.1, 112.5, 3.4, 120, 2.4]
    public static let orbitEyeR: [Float] = [0, -6.5, 7.5, -7.4, 17.5, -8.1, 22.5, -8.3, 30, -7.45, 37.5, -7.2, 47.5, -6.3, 52.5, -4, 62.5, -2.2, 67.5, -0.1, 72.5, 2.7, 82.5, 2.7, 90, 0.65, 97.5, -2.1, 105, -4.05, 112.5, -5.8, 120, -6.5]
    public static let orbitSpinLag: [Float] = [0, 0, 0.05, 22, 0.1, 42, 0.15, 46, 0.2, 34, 0.25, 16, 0.3, 6, 0.35, 2, 0.45, 0]
    public static let alertXTable: [Float] = [0, -8.4, 0.2, -7.97, 0.3, -6.8, 0.4, -4.18, 0.5, 0.6, 0.6, 7.79, 0.7, 18.29, 0.8, 32.58, 0.9, 46.9, 1.0, 57.4, 1.1, 64.72, 1.2, 69.41, 1.3, 72.06, 1.4, 73.24, 1.5, 73.56, 1.65, 73.57, 2.05, 10.25]

    public static let burstParticles: [[Float]] = [
        [0.035, -116, 57.5],
        [0.205, -128, 61],
        [0.405, -7.5, 60],
        [0.615, -102, 61],
        [0.815, 53, 64],
    ]

    private static let glyphAlertPath = "M59.62 -28.65C59.49 -28.23 59.35 -27.81 59.22 -27.38C59.08 -26.95 58.95 -26.53 58.81 -26.09C58.67 -25.65 58.53 -25.21 58.38 -24.74C58.23 -24.28 58.09 -23.81 57.93 -23.32C57.77 -22.82 57.61 -22.31 57.44 -21.77C57.26 -21.22 57.08 -20.66 56.89 -20.05C56.69 -19.43 56.49 -18.8 56.27 -18.08C56.04 -17.37 55.8 -16.63 55.53 -15.78C55.26 -14.92 54.98 -14.03 54.64 -12.96C54.3 -11.9 53.95 -10.78 53.5 -9.38C53.06 -7.98 52.63 -6.13 51.97 -4.57C51.31 -3 50.49 -1.24 49.55 0.01C48.6 1.25 47.45 2.16 46.3 2.91C45.14 3.67 43.87 4.2 42.61 4.54C41.36 4.89 40.03 5.03 38.77 5.01C37.5 4.98 36.21 4.76 35.01 4.38C33.82 3.99 32.64 3.42 31.59 2.71C30.54 1.99 29.54 1.11 28.72 0.09C27.9 -0.92 27.16 -2.09 26.66 -3.38C26.15 -4.67 25.74 -6.08 25.68 -7.64C25.63 -9.21 25.98 -11.12 26.34 -12.78C26.71 -14.44 27.43 -16.2 27.88 -17.6C28.32 -19 28.67 -20.11 29.01 -21.18C29.35 -22.25 29.63 -23.14 29.91 -23.99C30.18 -24.85 30.41 -25.59 30.64 -26.3C30.87 -27.01 31.07 -27.65 31.26 -28.26C31.46 -28.88 31.64 -29.44 31.81 -29.98C31.98 -30.53 32.14 -31.04 32.3 -31.53C32.46 -32.03 32.61 -32.5 32.75 -32.96C32.9 -33.42 33.04 -33.87 33.18 -34.31C33.32 -34.74 33.46 -35.17 33.59 -35.6C33.73 -36.02 33.86 -36.44 34 -36.87C34.13 -37.29 34.26 -37.71 34.4 -38.13C34.53 -38.56 34.67 -38.99 34.81 -39.43C34.95 -39.87 35.09 -40.31 35.24 -40.77C35.38 -41.23 35.53 -41.7 35.69 -42.2C35.85 -42.69 36.01 -43.2 36.18 -43.75C36.35 -44.29 36.53 -44.85 36.73 -45.47C36.92 -46.08 37.13 -46.72 37.35 -47.43C37.58 -48.14 37.81 -48.89 38.08 -49.74C38.36 -50.59 38.64 -51.49 38.98 -52.55C39.32 -53.62 39.67 -54.73 40.12 -56.13C40.56 -57.53 40.99 -59.38 41.65 -60.95C42.3 -62.51 43.12 -64.28 44.07 -65.52C45.02 -66.77 46.16 -67.67 47.32 -68.43C48.48 -69.18 49.75 -69.71 51.01 -70.06C52.26 -70.41 53.58 -70.55 54.85 -70.52C56.12 -70.49 57.41 -70.28 58.61 -69.89C59.8 -69.51 60.98 -68.93 62.03 -68.22C63.08 -67.51 64.07 -66.62 64.9 -65.61C65.72 -64.59 66.45 -63.42 66.96 -62.13C67.47 -60.84 67.88 -59.44 67.93 -57.87C67.99 -56.3 67.64 -54.39 67.27 -52.73C66.91 -51.07 66.19 -49.31 65.74 -47.91C65.3 -46.52 64.94 -45.4 64.6 -44.33C64.27 -43.27 63.98 -42.38 63.71 -41.52C63.44 -40.67 63.2 -39.93 62.98 -39.21C62.75 -38.5 62.55 -37.86 62.35 -37.25C62.16 -36.64 61.98 -36.07 61.81 -35.53C61.63 -34.98 61.47 -34.48 61.32 -33.98C61.16 -33.49 61.01 -33.02 60.86 -32.55C60.72 -32.09 60.57 -31.65 60.44 -31.21C60.3 -30.77 60.16 -30.34 60.02 -29.92C59.89 -29.49 59.76 -29.07 59.62 -28.65Z"
    private static let glyphExclamationPath = "M9.86 -18.48C9.83 -18.14 9.8 -17.81 9.77 -17.47C9.74 -17.13 9.71 -16.8 9.68 -16.45C9.65 -16.11 9.62 -15.77 9.58 -15.42C9.55 -15.06 9.52 -14.71 9.49 -14.34C9.45 -13.96 9.42 -13.59 9.38 -13.19C9.35 -12.79 9.31 -12.38 9.27 -11.94C9.23 -11.5 9.19 -11.04 9.15 -10.54C9.1 -10.05 9.05 -9.53 9 -8.95C8.95 -8.37 8.9 -7.77 8.83 -7.08C8.77 -6.38 8.7 -5.65 8.63 -4.78C8.55 -3.91 8.47 -3 8.36 -1.85C8.26 -0.7 8.15 0.49 8 2.12C7.86 3.75 7.75 5.58 7.48 7.93C7.21 10.27 7.08 14.23 6.37 16.2C5.66 18.17 4.38 18.99 3.23 19.75C2.08 20.51 0.72 20.77 -0.53 20.77C-1.79 20.77 -3.15 20.51 -4.3 19.75C-5.45 18.99 -6.72 18.17 -7.43 16.2C-8.14 14.23 -8.27 10.27 -8.54 7.93C-8.81 5.58 -8.92 3.75 -9.07 2.12C-9.21 0.49 -9.32 -0.7 -9.42 -1.85C-9.53 -3 -9.61 -3.91 -9.69 -4.78C-9.77 -5.65 -9.83 -6.38 -9.89 -7.08C-9.96 -7.77 -10.01 -8.37 -10.06 -8.95C-10.12 -9.53 -10.16 -10.05 -10.21 -10.54C-10.25 -11.04 -10.29 -11.5 -10.33 -11.94C-10.37 -12.38 -10.41 -12.79 -10.44 -13.19C-10.48 -13.59 -10.52 -13.96 -10.55 -14.34C-10.58 -14.71 -10.61 -15.06 -10.65 -15.42C-10.68 -15.77 -10.71 -16.11 -10.74 -16.45C-10.77 -16.8 -10.8 -17.13 -10.83 -17.47C-10.86 -17.81 -10.89 -18.14 -10.92 -18.48C-10.95 -18.83 -10.98 -19.17 -11.02 -19.52C-11.05 -19.87 -11.08 -20.22 -11.11 -20.59C-11.15 -20.96 -11.18 -21.33 -11.21 -21.73C-11.25 -22.12 -11.29 -22.52 -11.33 -22.96C-11.36 -23.39 -11.4 -23.83 -11.45 -24.32C-11.49 -24.81 -11.54 -25.31 -11.59 -25.87C-11.64 -26.44 -11.69 -27.02 -11.75 -27.69C-11.81 -28.37 -11.88 -29.07 -11.95 -29.91C-12.03 -30.74 -12.11 -31.62 -12.2 -32.71C-12.3 -33.8 -12.41 -34.94 -12.54 -36.46C-12.68 -37.99 -12.83 -39.56 -13.03 -41.87C-13.23 -44.18 -13.88 -47.88 -13.72 -50.33C-13.57 -52.79 -12.9 -54.91 -12.09 -56.59C-11.28 -58.28 -10.08 -59.44 -8.88 -60.46C-7.68 -61.47 -6.28 -62.2 -4.88 -62.69C-3.49 -63.19 -1.98 -63.44 -0.53 -63.44C0.92 -63.44 2.43 -63.19 3.82 -62.69C5.21 -62.2 6.62 -61.47 7.82 -60.46C9.02 -59.44 10.22 -58.28 11.03 -56.59C11.84 -54.91 12.5 -52.79 12.66 -50.33C12.82 -47.88 12.17 -44.18 11.97 -41.87C11.77 -39.56 11.62 -37.99 11.48 -36.46C11.34 -34.94 11.24 -33.8 11.14 -32.71C11.04 -31.62 10.97 -30.74 10.89 -29.91C10.82 -29.07 10.75 -28.37 10.69 -27.69C10.63 -27.02 10.58 -26.44 10.53 -25.87C10.48 -25.31 10.43 -24.81 10.39 -24.32C10.34 -23.83 10.3 -23.39 10.26 -22.96C10.23 -22.52 10.19 -22.12 10.15 -21.73C10.12 -21.33 10.08 -20.96 10.05 -20.59C10.02 -20.22 9.99 -19.87 9.95 -19.52C9.92 -19.17 9.89 -18.83 9.86 -18.48Z"
    private static let glyphOrbitPath = "M21.18 -78.27C23.75 -79.4 26.38 -80.53 29.23 -81.8C32.07 -83.08 35.02 -84.45 38.24 -85.89C41.47 -87.34 44.9 -89.01 48.58 -90.46C52.26 -91.91 56.26 -93.53 60.3 -94.59C64.34 -95.65 68.81 -96.75 72.84 -96.81C76.88 -96.87 81.14 -96.44 84.52 -94.94C87.9 -93.43 90.94 -90.85 93.12 -87.77C95.3 -84.7 96.65 -80.5 97.6 -76.49C98.56 -72.49 98.74 -67.93 98.84 -63.76C98.94 -59.58 98.51 -55.32 98.21 -51.44C97.91 -47.56 97.41 -43.9 97.05 -40.48C96.69 -37.06 96.37 -33.93 96.05 -30.9C95.73 -27.87 95.45 -25.05 95.15 -22.29C94.85 -19.54 94.51 -16.92 94.25 -14.36C93.98 -11.79 93.82 -9.35 93.56 -6.92C93.3 -4.49 92.94 -2.12 92.69 0.24C92.43 2.6 92.25 4.91 92.01 7.24C91.78 9.57 91.53 11.88 91.28 14.24C91.03 16.59 90.76 18.93 90.51 21.35C90.26 23.77 90.06 26.23 89.79 28.77C89.53 31.31 89.21 33.87 88.91 36.58C88.61 39.3 88.32 42.08 88 45.06C87.69 48.05 87.38 51.14 87.02 54.49C86.67 57.84 86.4 61.45 85.86 65.18C85.33 68.91 84.81 72.98 83.83 76.88C82.85 80.78 81.72 85.01 79.97 88.58C78.23 92.15 76.09 95.83 73.37 98.28C70.66 100.73 67.23 102.54 63.69 103.28C60.15 104.02 56 103.58 52.14 102.72C48.29 101.86 44.23 99.93 40.57 98.11C36.91 96.29 33.39 93.92 30.16 91.8C26.93 89.68 23.97 87.42 21.18 85.39C18.38 83.37 15.84 81.44 13.39 79.65C10.93 77.85 8.65 76.24 6.44 74.63C4.22 73.02 2.14 71.49 0.1 69.99C-1.94 68.5 -3.9 67.09 -5.82 65.68C-7.75 64.28 -9.62 62.92 -11.47 61.55C-13.32 60.19 -15.11 58.83 -16.93 57.49C-18.75 56.16 -20.57 54.88 -22.4 53.54C-24.22 52.21 -26.02 50.85 -27.88 49.49C-29.75 48.12 -31.64 46.77 -33.58 45.35C-35.53 43.94 -37.5 42.49 -39.56 40.98C-41.63 39.47 -43.72 37.92 -45.98 36.27C-48.24 34.63 -50.59 32.96 -53.1 31.13C-55.62 29.29 -58.23 27.39 -61.07 25.28C-63.91 23.18 -67.11 20.99 -70.14 18.47C-73.17 15.95 -76.49 13.21 -79.26 10.17C-82.02 7.13 -84.94 3.72 -86.73 0.24C-88.52 -3.25 -89.91 -7.15 -89.99 -10.76C-90.08 -14.37 -89.02 -18.15 -87.24 -21.42C-85.46 -24.68 -82.32 -27.72 -79.31 -30.37C-76.3 -33.02 -72.61 -35.3 -69.17 -37.34C-65.72 -39.37 -61.98 -41 -58.64 -42.6C-55.29 -44.19 -52.09 -45.55 -49.08 -46.9C-46.07 -48.24 -43.27 -49.45 -40.59 -50.65C-37.9 -51.86 -35.41 -53.01 -32.96 -54.12C-30.5 -55.22 -28.15 -56.26 -25.85 -57.3C-23.55 -58.33 -21.36 -59.37 -19.15 -60.35C-16.93 -61.33 -14.74 -62.21 -12.57 -63.16C-10.41 -64.11 -8.31 -65.08 -6.17 -66.05C-4.03 -67.02 -1.91 -67.99 0.27 -68.98C2.44 -69.96 4.62 -70.94 6.88 -71.94C9.13 -72.94 11.42 -73.93 13.8 -74.98C16.18 -76.03 18.61 -77.13 21.18 -78.27Z"
    private static let alertDotPath = "M-0.09 0.07L-0.1 0.06L-0.1 0.05L-0.11 0.04L-0.11 0.03L-0.12 0.02L-0.12 0.01L-0.12 0L-0.12 -0.01L-0.12 -0.02L-0.11 -0.03L-0.11 -0.04L-0.11 -0.05L-0.1 -0.06L-0.09 -0.07L-0.09 -0.08L-0.08 -0.09L-0.07 -0.09L-0.06 -0.1L-0.05 -0.11L-0.04 -0.11L-0.03 -0.11L-0.02 -0.12L-0.01 -0.12L0 -0.12L0.01 -0.12L0.02 -0.12L0.03 -0.11L0.04 -0.11L0.05 -0.11L0.06 -0.1L0.07 -0.09L0.08 -0.09L0.09 -0.08L0.09 -0.07L0.1 -0.06L0.11 -0.05L0.11 -0.04L0.11 -0.03L0.12 -0.02L0.12 -0.01L0.12 0L0.12 0.01L0.12 0.02L0.11 0.03L0.11 0.04L0.1 0.05L0.1 0.06L0.09 0.07L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0.01 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L0 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18L-0.01 0.18Z"

    public static let rings: [GrokEllipse] = [
        GrokEllipse(0, 10, 37.78, 137.43, -83.6, 5.26, -136.58, -5.31, 136.58, 25.31, [0xFFD37169, 0xFFD3A969, 0xFFC5D369]),
        GrokEllipse(0, 10, 42.72, 134.78, -32.17, 6.02, -71.76, -104.09, 71.76, 124.09, [0xFFADD369, 0xFF72D369, 0xFF69D39B]),
        GrokEllipse(0, 10, 56.87, 139.6, -26.75, 5.62, -62.83, -114.67, 62.83, 134.67, [0xFF69D39E, 0xFF69D2D3, 0xFF699CD3]),
        GrokEllipse(0, 10, 54.89, 138.54, 24.37, 5.17, 57.16, -116.2, -57.16, 136.2, [0xFF69C9D3, 0xFF6969D3, 0xFFCA69D3]),
        GrokEllipse(0, 10, 56.83, 137.51, 56.35, 5.26, 114.47, -66.2, -114.47, 86.2, [0xFF9E69D3, 0xFFD369C8, 0xFFD36987]),
        GrokEllipse(0, 10, 46.92, 130.38, 82.79, 5.55, 129.35, -6.36, -129.35, 26.36, [0xFFD369A3, 0xFFD37C69, 0xFFD3CA69]),
    ]

    public static let comet: [GrokEllipse] = [
        GrokEllipse(0, 0, 10.89, 81.17, -59.01, 9.5, -69.59, -41.8, 69.59, 41.8, [0xFFD37069, 0xFFD3B769, 0xFFA9D369]),
        GrokEllipse(0, 0, 13.59, 83.73, -57, 9.5, -70.22, -45.6, 70.22, 45.6, [0xFF93D369, 0xFF69D386, 0xFF69D3CD]),
        GrokEllipse(0, 0, 16.44, 86.28, -55, 9.5, -70.67, -49.49, 70.67, 49.49, [0xFF69C7D3, 0xFF6980D3, 0xFF9969D3]),
        GrokEllipse(0, 0, 19.44, 88.83, -52.99, 9.5, -70.93, -53.47, 70.93, 53.47, [0xFF9969D3, 0xFFD369C7, 0xFFD36980]),
    ]

    public static let glyphAlert: [Float] = GrokBotGeometry.parseBezier64Coords(glyphAlertPath)
    public static let glyphExclamation: [Float] = GrokBotGeometry.parseBezier64Coords(glyphExclamationPath)
    public static let glyphOrbit: [Float] = GrokBotGeometry.parseBezier64Coords(glyphOrbitPath)
    public static let alertDotPoints: [Float] = GrokBotGeometry.parseBezier64Coords(alertDotPath)
    public static let ringArcs: [GrokArc] = rings.map { ellArc($0, 0, 1) }

    private static var circle: [Float] { GrokBotGeometry.shapeCoords["circle"]! }

    private struct Fx {
        var back: [GrokStroke] = []
        var front: [GrokStroke] = []
        var dots: [GrokDot] = []
        var dotsBack: [GrokDot] = []
        var alertDot: GrokAlertDot?
    }

    private struct MoveDef {
        let dur: Float
        let inDur: Float
        let outDur: Float
        var inDelay: Float = 0
        var eyeInDelay: Float
        var morphEyes: Bool = false
        let preview: Float
        var hideEyes: Bool = false
        var eyeReturn: (@Sendable (Float) -> Float)?
        var body: (@Sendable (Float) -> [Float])?
        var eyes: (@Sendable (Float, (GrokEyePose, GrokEyePose)) -> (GrokEyePose, GrokEyePose))?
        var fx: (@Sendable (Float, Float, UInt32, UInt32) -> Fx)?

        init(
            dur: Float,
            inDur: Float,
            outDur: Float,
            inDelay: Float = 0,
            eyeInDelay: Float? = nil,
            morphEyes: Bool = false,
            preview: Float,
            hideEyes: Bool = false,
            eyeReturn: (@Sendable (Float) -> Float)? = nil,
            body: (@Sendable (Float) -> [Float])? = nil,
            eyes: (@Sendable (Float, (GrokEyePose, GrokEyePose)) -> (GrokEyePose, GrokEyePose))? = nil,
            fx: (@Sendable (Float, Float, UInt32, UInt32) -> Fx)? = nil
        ) {
            self.dur = dur
            self.inDur = inDur
            self.outDur = outDur
            self.inDelay = inDelay
            self.eyeInDelay = eyeInDelay ?? inDelay
            self.morphEyes = morphEyes
            self.preview = preview
            self.hideEyes = hideEyes
            self.eyeReturn = eyeReturn
            self.body = body
            self.eyes = eyes
            self.fx = fx
        }
    }

    private static func dotCoords(r: Float, cx: Float, cy: Float) -> [Float] {
        var out = [Float](repeating: 0, count: coordCount)
        GrokBotGeometry.lerpCoords(circle, circle, t: 0, out: &out, scale: r / 100.0, rotDeg: 0, tx: cx, ty: cy)
        return out
    }

    private static func popCircle(t: Float, rFrom: Float, t0: Float, cx: Float, cy: Float) -> [Float]? {
        guard t >= t0 else { return nil }
        let k = easeOutCubic(clamp01((t - t0) / 0.45))
        return dotCoords(r: lerp(rFrom, 100, k), cx: cx * (1 - k), cy: cy * (1 - k))
    }

    private static func ringStrokes(
        _ arc: GrokArc,
        _ e: GrokEllipse,
        _ alpha: Float,
        _ back: inout [GrokStroke],
        _ front: inout [GrokStroke]
    ) {
        for pts in arc.back { back.append(GrokStroke(points: pts, ellipse: e, alpha: alpha)) }
        for pts in arc.front { front.append(GrokStroke(points: pts, ellipse: e, alpha: alpha)) }
    }

    private static let swirlStart: [Float] = [0.075, 0.12, 0.17]

    private static let moves: [String: MoveDef] = [
        "thinking": MoveDef(
            dur: 2.915, inDur: 0.27, outDur: 0.3, preview: 1.0, hideEyes: true,
            body: { t in dotCoords(r: 16.5 + 4.13 * thinkSwell(t, 1), cx: -1.7, cy: -0.4) },
            fx: { t, env, solid, _ in
                let slide = easeOutQuart(clamp01(t / 0.3))
                let side: [(Float, Int)] = [(-56.2, 0), (52.7, 2)]
                let dots = side.map { (x, idx) in
                    let w = thinkSwell(t, idx)
                    return GrokDot(
                        x: -1.7 + (x + 1.7) * slide,
                        y: -0.4,
                        r: 16.5 + 4.13 * w,
                        argb: solid,
                        alpha: (0.55 + 0.45 * w) * env
                    )
                }
                return Fx(dots: dots)
            }
        ),
        "alert": MoveDef(
            dur: 2.367, inDur: 0.3, outDur: 0.3, inDelay: 0.05, preview: 0.3, hideEyes: true,
            body: { t in
                let x = alertX(t)
                let y = -32.4 - 0.5 * Float(cos(tau * Double(t - 0.95) / 0.4))
                var out = [Float](repeating: 0, count: coordCount)
                GrokBotGeometry.lerpCoords(glyphAlert, glyphAlert, t: 0, out: &out, scale: 1, rotDeg: 0, tx: x - 46.9, ty: y + 32.7)
                return out
            },
            fx: { t, env, solid, _ in
                let x = alertX(t) - 17.72
                let y = 22.83 + 1.42 * Float(cos(tau * Double(t - 0.95) / 0.4))
                return Fx(alertDot: GrokAlertDot(x: x, y: y, argb: solid, alpha: env))
            }
        ),
        "exclamation": MoveDef(
            dur: 2.367, inDur: 0.3, outDur: 0.3, inDelay: 0.05, preview: 1.0, hideEyes: true,
            body: { _ in glyphExclamation },
            fx: { _, env, solid, _ in Fx(dots: [GrokDot(x: -1.2, y: 52.6, r: 11.3, argb: solid, alpha: env)]) }
        ),
        "sleep": MoveDef(
            dur: 2.767, inDur: 0.3, outDur: 0.3, inDelay: 0.05, preview: 0.95, hideEyes: true,
            body: { t in
                dotCoords(r: 15.85, cx: 0.05, cy: 11.15 + 19.05 * Float(cos(tau * Double(t - 0.767) / 0.6)))
            }
        ),
        "orbit": MoveDef(
            dur: 2.87, inDur: 0.35, outDur: 0.3, morphEyes: true, preview: 1.0,
            body: { t in
                let tc = min(t, 2.52)
                let rotDeg = (1.001 - tc) * 450 + pl(tc, orbitSpinLag)
                var out = [Float](repeating: 0, count: coordCount)
                GrokBotGeometry.lerpCoords(glyphOrbit, glyphOrbit, t: 0, out: &out, scale: 1, rotDeg: rotDeg)
                let k = orbitRound(tc)
                if k > 0 {
                    var scratch = [Float](repeating: 0, count: coordCount)
                    GrokBotGeometry.lerpCoords(circle, circle, t: 0, out: &scratch, scale: 1, rotDeg: rotDeg - 90)
                    GrokBotGeometry.lerpCoords(out, scratch, t: k, out: &out)
                }
                return out
            },
            eyes: { t, faceEyes in
                let k = orbitRound(t)
                let ph = ((t - 1.001) * 450.0).truncatingRemainder(dividingBy: 120.0)
                let normPh = (ph + 120.0).truncatingRemainder(dividingBy: 120.0)
                let dl = pl(normPh, orbitEyeL) * (1 - k)
                let dr = pl(normPh, orbitEyeR) * (1 - k)
                let pill = GrokBotGeometry.pill(9, lerp(8, 11.5, k))
                let (l, r) = faceEyes
                return (
                    GrokEyePose(pill: pill, x: l.x + dl, y: l.y - 0.24 * dl, deg: l.deg, sy: l.sy),
                    GrokEyePose(pill: pill, x: r.x + dr, y: r.y - 0.24 * dr, deg: r.deg, sy: r.sy)
                )
            },
            fx: { t, _, _, _ in
                let fade = 1 - easeOutCubic(clamp01((t - 2.53) / 0.3))
                var back: [GrokStroke] = []
                var front: [GrokStroke] = []
                for (i, r) in rings.enumerated() {
                    let op = pl(t, orbitRingIn[i]) * fade
                    if op > 0.005 { ringStrokes(ringArcs[i], r, op, &back, &front) }
                }
                return Fx(back: back, front: front)
            }
        ),
        "swirl": MoveDef(
            dur: 1.3, inDur: 0.05, outDur: 0.05, preview: 0.6,
            eyes: { t, faceEyes in
                let blink = 1 - 0.77 * bump((t - 0.13) / 0.1)
                var (l, r) = faceEyes
                l.sy *= blink
                r.sy *= blink
                return (l, r)
            },
            fx: { t, _, _, _ in
                let fade = clamp01((1.27 - t) / 0.34)
                var back: [GrokStroke] = []
                var front: [GrokStroke] = []
                for i in 0..<3 {
                    let op = clamp01((t - swirlStart[i]) / 0.125) * fade
                    if op > 0.005 { ringStrokes(ringArcs[i], rings[i], op, &back, &front) }
                }
                return Fx(back: back, front: front)
            }
        ),
        "burst": MoveDef(
            dur: 2.767, inDur: 0.42, outDur: 0.3, inDelay: 0.05, eyeInDelay: 0, preview: 0.7, hideEyes: true,
            eyeReturn: { t in clamp01((t - 1.86) / 0.385) },
            body: { t in popCircle(t: t, rFrom: 16.6, t0: 1.698, cx: 0.3, cy: 0) ?? dotCoords(r: 16.6, cx: 0.3, cy: 0) },
            fx: { t, _, solid, deep in
                let light = mixArgb(solid, black, 0.12)
                var dots: [GrokDot] = []
                for p in burstParticles {
                    let age = t - p[0]
                    if age < 0 || age > 0.6 { continue }
                    let u = age / 0.6
                    let ang = Double(p[1] + 60 * u) * degToRad
                    let dist = Double(11 + (p[2] - 11) * powf(1 - u, 1.8))
                    let r = 4 + 2.8 * min(1, age / 0.53)
                    let op = min(1, min(age / 0.06, (0.6 - age) / 0.1))
                    dots.append(GrokDot(
                        x: Float(cos(ang) * dist),
                        y: Float(sin(ang) * dist),
                        r: r,
                        argb: mixArgb(deep, light, powf(u, 0.75)),
                        alpha: op
                    ))
                }
                return Fx(dotsBack: dots)
            }
        ),
        "comet": MoveDef(
            dur: 2.75, inDur: 0.36, outDur: 0.3, inDelay: 0.04, eyeInDelay: 0, preview: 0.9, hideEyes: true,
            eyeReturn: { t in clamp01((t - 2.0) / 0.35) },
            body: { t in popCircle(t: t, rFrom: 13, t0: 1.85, cx: -0.4, cy: 2) ?? dotCoords(r: 13, cx: -0.4, cy: 2) },
            fx: { t, _, _, _ in
                let op = clamp01((t - 0.15) / 0.25) * clamp01((1.95 - t) / 0.3)
                if op <= 0.005 { return Fx() }
                let u0 = 0.367 + 0.5835 * (t - 0.201)
                var back: [GrokStroke] = []
                var front: [GrokStroke] = []
                for e in comet { ringStrokes(ellArc(e, u0, u0 + 0.341), e, op, &back, &front) }
                return Fx(back: back, front: front)
            }
        ),
    ]

    public static func duration(_ move: String) -> Float {
        moves[move]?.dur ?? 0
    }

    public static func previewTime(_ move: String) -> Float {
        moves[move]?.preview ?? 0
    }

    private static func isVerticalPill(_ p: GrokEyePill) -> Bool {
        p.halfH > p.halfW + 1e-3 && abs(p.rx - p.halfW) < 1e-3 && abs(p.ry - p.rx) < 1e-3
    }

    public static func blendEyes(
        _ a: (GrokEyePose, GrokEyePose),
        _ b: (GrokEyePose, GrokEyePose),
        _ w: Float,
        morph: Bool = false
    ) -> (GrokEyePose, GrokEyePose) {
        if w <= 0 { return a }
        if w >= 1 { return b }
        func one(_ p: GrokEyePose, _ q: GrokEyePose) -> GrokEyePose {
            let same = p.pill == q.pill
            if morph && !same && isVerticalPill(p.pill) && isVerticalPill(q.pill) {
                let rx = lerp(p.pill.rx, q.pill.rx, w)
                let straight = lerp(p.pill.halfH - p.pill.rx, q.pill.halfH - q.pill.rx, w)
                return GrokEyePose(
                    pill: GrokBotGeometry.pill(rx, straight),
                    x: lerp(p.x, q.x, w),
                    y: lerp(p.y, q.y, w),
                    deg: lerp(p.deg, q.deg, w),
                    sy: lerp(p.sy, q.sy, w)
                )
            }
            let squash = same ? Float(1) : max(0.04, abs(1 - 2 * w))
            return GrokEyePose(
                pill: (same || w < 0.5) ? p.pill : q.pill,
                x: lerp(p.x, q.x, w),
                y: lerp(p.y, q.y, w),
                deg: lerp(p.deg, q.deg, w),
                sy: lerp(p.sy, q.sy, w) * squash
            )
        }
        return (one(a.0, b.0), one(a.1, b.1))
    }

    public static func frame(
        move: String,
        t: Float,
        rest: [Float],
        faceEyes: (GrokEyePose, GrokEyePose),
        color: String,
        tile: Bool = false
    ) -> GrokMoveFrame? {
        guard let def = moves[move] else { return nil }
        let (solid, deep) = paletteInk(color)
        let outStart = def.dur - def.outDur
        let envIn = def.inDur > 0 ? easeOutCubic(clamp01((t - def.inDelay) / def.inDur)) : 1
        let envOut = def.outDur > 0 ? 1 - easeOutCubic(clamp01((t - outStart) / def.outDur)) : 1
        let env = min(envIn, envOut)
        let target = def.body?(t) ?? rest
        var body = [Float](repeating: 0, count: coordCount)
        GrokBotGeometry.lerpCoords(rest, target, t: t < outStart ? envIn : envOut, out: &body)

        let eyes: (GrokEyePose, GrokEyePose)
        var eyeOpacity: Float = 1
        if def.hideEyes {
            let eyeIn = easeOutCubic(clamp01((t - def.eyeInDelay) / 0.3))
            let k = t < outStart ? eyeIn : envOut
            let back = def.eyeReturn?(t) ?? 0
            let squeeze = back > 0 ? Float(1) : 1 - 0.78 * k
            var l = faceEyes.0
            var r = faceEyes.1
            l.x *= squeeze; l.y *= squeeze
            r.x *= squeeze; r.y *= squeeze
            eyes = (l, r)
            eyeOpacity = tile ? 0 : max(1 - k, back)
        } else if let moveEyes = def.eyes?(t, faceEyes) {
            eyes = blendEyes(faceEyes, moveEyes, env, morph: def.morphEyes)
        } else {
            eyes = faceEyes
        }

        let fx = def.fx?(t, env, solid, deep) ?? Fx()
        return GrokMoveFrame(
            body: body,
            eyes: eyes,
            eyeOpacity: eyeOpacity,
            backStrokes: tile ? [] : fx.back,
            frontStrokes: tile ? [] : fx.front,
            dotsBack: fx.dotsBack,
            dotsFront: fx.dots,
            alertDot: fx.alertDot
        )
    }
}

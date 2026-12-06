import GraceRideKit
import SwiftUI
import UIKit

/// Procedural Canvas + TimelineView renderer for `GrokBotSpec` (8 shapes, 16 faces, 12 clay palettes, 15 moves).
public struct GrokBotCanvasView: View {
    public let spec: GrokBotSpec
    public var move: String = "idle"
    public var interactiveGaze: CGPoint = .zero
    public var animated: Bool = true
    public var tile: Bool = false
    public var size: CGFloat = 120

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase

    public init(
        spec: GrokBotSpec,
        move: String = "idle",
        interactiveGaze: CGPoint = .zero,
        animated: Bool = true,
        tile: Bool = false,
        size: CGFloat = 120
    ) {
        self.spec = spec
        self.move = move
        self.interactiveGaze = interactiveGaze
        self.animated = animated
        self.tile = tile
        self.size = size
    }

    public var body: some View {
        let motionAllowed = animated
            && !tile
            && MotionPolicy.allowsContinuousMotion(reduceMotion: reduceMotion)
            && !ProcessInfo.processInfo.isLowPowerModeEnabled

        Group {
            if motionAllowed {
                TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: scenePhase != .active)) { context in
                    let t = Float(context.date.timeIntervalSinceReferenceDate)
                    Canvas { gc, canvasSize in
                        GrokBotRenderer.draw(
                            in: &gc,
                            size: canvasSize,
                            spec: spec,
                            move: move,
                            gaze: interactiveGaze,
                            time: t,
                            tile: false
                        )
                    }
                }
            } else {
                let staticTime: Float = tile && GrokBotMotion.oneShotMoves.contains(move)
                    ? GrokBotMotion.previewTime(move)
                    : 0
                Canvas { gc, canvasSize in
                    GrokBotRenderer.draw(
                        in: &gc,
                        size: canvasSize,
                        spec: spec,
                        move: move,
                        gaze: interactiveGaze,
                        time: staticTime,
                        tile: tile
                    )
                }
            }
        }
        .frame(width: size, height: size)
        .accessibilityLabel("Grok Bot \(spec.shape) \(spec.face)")
    }
}

public enum GrokBotExporter {
    @MainActor
    public static func renderPNG(spec: GrokBotSpec, pixelSize: CGFloat = 512) -> Data? {
        let view = Canvas { gc, canvasSize in
            GrokBotRenderer.draw(in: &gc, size: canvasSize, spec: spec, move: "idle", gaze: .zero, time: 0)
        }
        .frame(width: pixelSize, height: pixelSize)

        let renderer = ImageRenderer(content: view)
        renderer.scale = 1.0
        return renderer.uiImage?.pngData()
    }

    public static func renderSVG(spec: GrokBotSpec, size: Int = 512) -> String {
        GrokBotGeometry.buildStandaloneSvg(spec: spec, size: size)
    }
}

public enum GrokBotRenderer {
    public static func draw(
        in gc: inout GraphicsContext,
        size: CGSize,
        spec: GrokBotSpec,
        move: String,
        gaze: CGPoint,
        time: Float,
        tile: Bool = false
    ) {
        let minDim = min(size.width, size.height)
        guard minDim > 0 else { return }
        let scaleFactor = minDim / 250.0
        let cx = size.width / 2
        let cy = size.height / 2

        let palette = GrokBotGeometry.colorPalettes[spec.color] ?? GrokBotGeometry.colorPalettes["blue"]!
        let faceDef = GrokBotGeometry.faceDefs[spec.face] ?? GrokBotGeometry.faceDefs["neutral"]!
        let baseCoords = GrokBotGeometry.shapeCoords[spec.shape] ?? GrokBotGeometry.shapeCoords["circle"]!
        let canvasTransform = CGAffineTransform(translationX: cx, y: cy)
            .scaledBy(x: scaleFactor, y: scaleFactor)

        if GrokBotMotion.oneShotMoves.contains(move), (time > 0 || tile) {
            let dur = GrokBotMotion.duration(move)
            let localT: Float
            if tile {
                localT = time
            } else {
                let cycle = max(dur + 0.5, 0.5)
                let phase = abs(time).truncatingRemainder(dividingBy: cycle)
                localT = min(phase, dur)
            }
            let (leftM, rightM) = GrokBotGeometry.computeFaceEyeTransforms(
                face: spec.face,
                gazeX: Float(gaze.x),
                gazeY: Float(gaze.y),
                blinkScaleY: 1,
                shape: spec.shape
            )
            let restEyes = (
                GrokEyePose(pill: faceDef.left, x: leftM.tx, y: leftM.ty, deg: faceDef.lDeg + Float(gaze.x) * 6, sy: faceDef.lSy),
                GrokEyePose(pill: faceDef.right, x: rightM.tx, y: rightM.ty, deg: faceDef.rDeg + Float(gaze.x) * 6, sy: faceDef.rSy)
            )
            if let frame = GrokBotMotion.frame(
                move: move,
                t: localT,
                rest: baseCoords,
                faceEyes: restEyes,
                color: spec.color,
                tile: tile
            ) {
                drawStrokes(frame.backStrokes, in: &gc, transform: canvasTransform, scaleFactor: scaleFactor)
                drawDots(frame.dotsBack, in: &gc, cx: cx, cy: cy, scaleFactor: scaleFactor)
                fillClayBody(coords: frame.body, palette: palette, cx: cx, cy: cy, scaleFactor: scaleFactor, in: &gc)
                if frame.eyeOpacity > 0.01 {
                    drawEyePose(frame.eyes.0, opacity: frame.eyeOpacity, in: &gc, transform: canvasTransform)
                    drawEyePose(frame.eyes.1, opacity: frame.eyeOpacity, in: &gc, transform: canvasTransform)
                }
                drawStrokes(frame.frontStrokes, in: &gc, transform: canvasTransform, scaleFactor: scaleFactor)
                drawDots(frame.dotsFront, in: &gc, cx: cx, cy: cy, scaleFactor: scaleFactor)
                if let alertDot = frame.alertDot {
                    drawAlertDot(alertDot, in: &gc, transform: canvasTransform)
                }
                return
            }
        }

        // Standard / idle & shape-morph moves
        var targetCoords = baseCoords
        var morphT: Float = 0
        var bodyScale: Float = 1
        var rotDeg: Float = 0
        var offsetX: Float = 0
        var offsetY: Float = 0
        var gazeX = Float(gaze.x)
        var gazeY = Float(gaze.y)
        var blinkScaleY: Float = 1
        var leftScaleY: Float = 1
        var rightScaleY: Float = 1

        if time > 0 {
            let breath = sin(time * 2.1) * 0.016
            bodyScale += breath
            let blinkCycle = time.truncatingRemainder(dividingBy: 3.8)
            if blinkCycle > 3.62 {
                blinkScaleY = 0.08
            }

            switch move {
            case "wink":
                let wCycle = time.truncatingRemainder(dividingBy: 2.2)
                if wCycle < 0.32 { rightScaleY = 0.08 }
                rotDeg = 5 * sin(time * 2.5)
            case "wide_eyes":
                leftScaleY = 1.25
                rightScaleY = 1.25
                bodyScale += 0.04 * abs(sin(time * 4))
            case "notification":
                rotDeg = 10 * sin(time * 8) * max(0, 1 - (time.truncatingRemainder(dividingBy: 1.5)))
                offsetY = -3 * abs(sin(time * 6))
            case "egg":
                targetCoords = GrokBotGeometry.eggCoords
                morphT = 0.5 + 0.5 * sin(time * 2.0)
            case "hexagon":
                targetCoords = GrokBotGeometry.shapeCoords["hexagon"] ?? baseCoords
                morphT = 0.5 + 0.5 * sin(time * 2.0)
            case "play":
                rotDeg = sin(time * 3) * 8
                offsetY = -4 * sin(time * 4)
            default:
                gazeX += 0.15 * sin(time * 0.9)
                offsetY = 2.0 * sin(time * 1.8)
            }
        }

        var morphed = [Float](repeating: 0, count: min(baseCoords.count, targetCoords.count))
        GrokBotGeometry.lerpCoords(
            baseCoords,
            targetCoords,
            t: morphT,
            out: &morphed,
            scale: bodyScale,
            rotDeg: rotDeg,
            tx: offsetX,
            ty: offsetY
        )

        fillClayBody(coords: morphed, palette: palette, cx: cx, cy: cy, scaleFactor: scaleFactor, in: &gc)

        let (leftM, rightM) = GrokBotGeometry.computeFaceEyeTransforms(
            face: spec.face,
            gazeX: gazeX,
            gazeY: gazeY,
            blinkScaleY: blinkScaleY,
            shape: spec.shape
        )

        let bodyFollow = CGAffineTransform(translationX: cx + CGFloat(offsetX) * scaleFactor, y: cy + CGFloat(offsetY) * scaleFactor)
            .scaledBy(x: scaleFactor, y: scaleFactor)
            .rotated(by: CGFloat(rotDeg) * .pi / 180.0)

        let leftPath = eyePath(pill: faceDef.left, extraScaleY: leftScaleY)
            .applying(affine(from: leftM))
            .applying(bodyFollow)
        let rightPath = eyePath(pill: faceDef.right, extraScaleY: rightScaleY)
            .applying(affine(from: rightM))
            .applying(bodyFollow)

        let eyeColor = Color(hex: 0x090C15, alpha: 0.92)
        gc.fill(leftPath, with: .color(eyeColor))
        gc.fill(rightPath, with: .color(eyeColor))

        if blinkScaleY > 0.3 && min(leftScaleY, rightScaleY) > 0.3 {
            let dotR = max(1.0, CGFloat(2.2) * scaleFactor)
            let lCenter = CGPoint(x: CGFloat(leftM.tx) - 1.5, y: CGFloat(leftM.ty) - 2.0).applying(bodyFollow)
            let rCenter = CGPoint(x: CGFloat(rightM.tx) - 1.5, y: CGFloat(rightM.ty) - 2.0).applying(bodyFollow)
            gc.fill(SwiftUI.Path(ellipseIn: CGRect(x: lCenter.x - dotR, y: lCenter.y - dotR, width: dotR * 2, height: dotR * 2)), with: .color(.white.opacity(0.65)))
            gc.fill(SwiftUI.Path(ellipseIn: CGRect(x: rCenter.x - dotR, y: rCenter.y - dotR, width: dotR * 2, height: dotR * 2)), with: .color(.white.opacity(0.65)))
        }
    }

    private static func fillClayBody(
        coords: [Float],
        palette: GrokClayPalette,
        cx: CGFloat,
        cy: CGFloat,
        scaleFactor: CGFloat,
        in gc: inout GraphicsContext
    ) {
        let bodyPath = pathFromClosedCubicCoords(coords).applying(
            CGAffineTransform(translationX: cx, y: cy)
                .scaledBy(x: scaleFactor, y: scaleFactor)
        )
        gc.drawLayer { layer in
            let glowColor = Color(hex: palette.glowColor, alpha: 0.22)
            layer.addFilter(.shadow(color: glowColor, radius: 10 * scaleFactor, x: 0, y: 4 * scaleFactor))
            let stops = zip([0.0, 0.32, 0.72, 1.0], palette.stopColors).map { loc, hex in
                Gradient.Stop(color: Color(hex: hex), location: loc)
            }
            let gradStart = CGPoint(x: cx - 40 * scaleFactor, y: cy - 50 * scaleFactor)
            layer.fill(
                bodyPath,
                with: .radialGradient(
                    Gradient(stops: stops),
                    center: gradStart,
                    startRadius: 0,
                    endRadius: 193.75 * scaleFactor
                )
            )
        }
    }

    private static func drawEyePose(_ pose: GrokEyePose, opacity: Float, in gc: inout GraphicsContext, transform: CGAffineTransform) {
        let m = GrokBotGeometry.buildEyeTransform(tx: pose.x, ty: pose.y, deg: pose.deg, sy: pose.sy)
        let path = eyePath(pill: pose.pill, extraScaleY: 1)
            .applying(affine(from: m))
            .applying(transform)
        gc.fill(path, with: .color(Color(hex: 0x090C15, alpha: 0.92 * Double(opacity))))
    }

    private static func drawStrokes(_ strokes: [GrokStroke], in gc: inout GraphicsContext, transform: CGAffineTransform, scaleFactor: CGFloat) {
        for stroke in strokes {
            guard stroke.points.count >= 4, stroke.alpha > 0.005 else { continue }
            var path = SwiftUI.Path()
            path.move(to: CGPoint(x: CGFloat(stroke.points[0]), y: CGFloat(stroke.points[1])))
            var idx = 2
            while idx + 1 < stroke.points.count {
                path.addLine(to: CGPoint(x: CGFloat(stroke.points[idx]), y: CGFloat(stroke.points[idx + 1])))
                idx += 2
            }
            let mapped = path.applying(transform)
            let e = stroke.ellipse
            let p1 = CGPoint(x: CGFloat(e.x1), y: CGFloat(e.y1)).applying(transform)
            let p2 = CGPoint(x: CGFloat(e.x2), y: CGFloat(e.y2)).applying(transform)
            let stops = zip([0.0, 0.5, 1.0], e.stops).map { loc, argb in
                Gradient.Stop(color: Color(hex: argb, alpha: Double(stroke.alpha)), location: loc)
            }
            gc.stroke(
                mapped,
                with: .linearGradient(Gradient(stops: stops), startPoint: p1, endPoint: p2),
                style: StrokeStyle(lineWidth: max(1, CGFloat(e.width) * scaleFactor), lineCap: .round, lineJoin: .round)
            )
        }
    }

    private static func drawDots(_ dots: [GrokDot], in gc: inout GraphicsContext, cx: CGFloat, cy: CGFloat, scaleFactor: CGFloat) {
        for dot in dots where dot.alpha > 0.005 {
            let center = CGPoint(x: cx + CGFloat(dot.x) * scaleFactor, y: cy + CGFloat(dot.y) * scaleFactor)
            let r = CGFloat(dot.r) * scaleFactor
            let rect = CGRect(x: center.x - r, y: center.y - r, width: r * 2, height: r * 2)
            gc.fill(SwiftUI.Path(ellipseIn: rect), with: .color(Color(hex: dot.argb, alpha: Double(dot.alpha))))
        }
    }

    private static func drawAlertDot(_ alertDot: GrokAlertDot, in gc: inout GraphicsContext, transform: CGAffineTransform) {
        let pts = GrokBotMotion.alertDotPoints
        guard pts.count >= 6 else { return }
        var local = SwiftUI.Path()
        local.move(to: CGPoint(x: CGFloat(pts[0]), y: CGFloat(pts[1])))
        var idx = 2
        while idx + 1 < pts.count {
            local.addLine(to: CGPoint(x: CGFloat(pts[idx]), y: CGFloat(pts[idx + 1])))
            idx += 2
        }
        local.closeSubpath()
        let xform = CGAffineTransform(translationX: CGFloat(alertDot.x), y: CGFloat(alertDot.y))
            .rotated(by: CGFloat(17.7 * .pi / 180.0))
            .scaledBy(x: 100, y: 100)
            .concatenating(transform)
        gc.fill(local.applying(xform), with: .color(Color(hex: alertDot.argb, alpha: Double(alertDot.alpha))))
    }

    private static func affine(from m: GrokEyeTransform) -> CGAffineTransform {
        CGAffineTransform(
            a: CGFloat(m.a),
            b: CGFloat(m.b),
            c: CGFloat(m.c),
            d: CGFloat(m.d),
            tx: CGFloat(m.tx),
            ty: CGFloat(m.ty)
        )
    }

    private static func eyePath(pill: GrokEyePill, extraScaleY: Float) -> SwiftUI.Path {
        let w = CGFloat(pill.halfW * 2)
        let h = CGFloat(max(2.0, pill.halfH * 2 * extraScaleY))
        let rx = min(CGFloat(pill.rx), w / 2)
        let ry = min(CGFloat(pill.ry) * CGFloat(extraScaleY), h / 2)
        let rect = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
        return SwiftUI.Path(roundedRect: rect, cornerSize: CGSize(width: rx, height: ry))
    }

    private static func pathFromClosedCubicCoords(_ coords: [Float]) -> SwiftUI.Path {
        var path = SwiftUI.Path()
        guard coords.count >= 8 else { return path }
        path.move(to: CGPoint(x: CGFloat(coords[0]), y: CGFloat(coords[1])))
        var i = 2
        while i + 5 < coords.count {
            let c1 = CGPoint(x: CGFloat(coords[i]), y: CGFloat(coords[i + 1]))
            let c2 = CGPoint(x: CGFloat(coords[i + 2]), y: CGFloat(coords[i + 3]))
            let end = CGPoint(x: CGFloat(coords[i + 4]), y: CGFloat(coords[i + 5]))
            path.addCurve(to: end, control1: c1, control2: c2)
            i += 6
        }
        path.closeSubpath()
        return path
    }
}

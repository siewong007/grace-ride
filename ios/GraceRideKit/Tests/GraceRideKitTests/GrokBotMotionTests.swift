import XCTest
@testable import GraceRideKit

final class GrokBotMotionTests: XCTestCase {

    private func makeFaceEyes(_ name: String) -> (GrokEyePose, GrokEyePose) {
        let def = GrokBotGeometry.faceDefs[name]!
        return (
            GrokEyePose(pill: def.left, x: -24, y: 0, deg: def.lDeg, sy: def.lSy),
            GrokEyePose(pill: def.right, x: 24, y: 0, deg: def.rDeg, sy: def.rSy)
        )
    }

    func testAllEightComplexMovesProduceFiniteFramesAndTileModeStripsStrokes() throws {
        let rest = try XCTUnwrap(GrokBotGeometry.shapeCoords["circle"])
        let face = makeFaceEyes("neutral")

        let expectedDurations: [String: Float] = [
            "thinking": 2.915,
            "alert": 2.367,
            "exclamation": 2.367,
            "sleep": 2.767,
            "orbit": 2.87,
            "swirl": 1.3,
            "burst": 2.767,
            "comet": 2.75,
        ]

        for (move, dur) in expectedDurations {
            XCTAssertEqual(GrokBotMotion.duration(move), dur, accuracy: 0.001, "move=\(move)")
            let t = GrokBotMotion.previewTime(move)
            XCTAssertGreaterThan(t, 0, "previewTime should be positive for \(move)")

            let full = try XCTUnwrap(
                GrokBotMotion.frame(move: move, t: t, rest: rest, faceEyes: face, color: "blue", tile: false),
                "frame returned nil for \(move)"
            )
            XCTAssertEqual(full.body.count, rest.count)
            XCTAssertTrue(full.body.allSatisfy { $0.isFinite }, "non-finite body coordinate in \(move)")

            let tiled = try XCTUnwrap(
                GrokBotMotion.frame(move: move, t: t, rest: rest, faceEyes: face, color: "blue", tile: true)
            )
            XCTAssertTrue(tiled.backStrokes.isEmpty, "tile mode must suppress back strokes for \(move)")
            XCTAssertTrue(tiled.frontStrokes.isEmpty, "tile mode must suppress front strokes for \(move)")
        }

        XCTAssertNil(GrokBotMotion.frame(move: "nonexistent", t: 0.5, rest: rest, faceEyes: face, color: "blue"))
    }

    func testHideEyesMovesSuppressEyesWhenTiled() throws {
        let rest = try XCTUnwrap(GrokBotGeometry.shapeCoords["squircle"])
        let face = makeFaceEyes("happy")

        for move in ["exclamation", "sleep", "burst", "comet"] {
            let t = GrokBotMotion.previewTime(move)
            let tiled = try XCTUnwrap(
                GrokBotMotion.frame(move: move, t: t, rest: rest, faceEyes: face, color: "violet", tile: true)
            )
            XCTAssertEqual(tiled.eyeOpacity, 0, accuracy: 0.001, "expected 0 eye opacity in tile preview for \(move)")
        }
    }
}

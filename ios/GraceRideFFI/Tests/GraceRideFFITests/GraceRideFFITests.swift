import Foundation
import XCTest
@testable import GraceRideFFI

final class GraceRideFFITests: XCTestCase {
    func testQrEncodeModulesAndRgbaDecodeRoundTrip() throws {
        let payload = "graceride://checkin/evt-42/ride-7"
        let qr = try GraceRideCoreBridge.encodeQrModules(payload: payload)
        XCTAssertGreaterThan(qr.size, 20)
        XCTAssertEqual(qr.modules.count, Int(qr.size * qr.size))

        let svg = try GraceRideCoreBridge.encodeQrSvg(payload: payload, margin: 2)
        XCTAssertTrue(svg.contains("<svg"))
        XCTAssertTrue(svg.contains("<path"))

        // Render QR module grid into an RGBA bitmap with a 4-module white quiet zone and decode it back.
        let quiet = 4
        let scale = 4
        let side = (Int(qr.size) + quiet * 2) * scale
        var rgba = Data(repeating: 255, count: side * side * 4)
        for row in 0..<Int(qr.size) {
            for col in 0..<Int(qr.size) {
                let dark = qr.modules[row * Int(qr.size) + col] != 0
                if !dark { continue }
                for dy in 0..<scale {
                    for dx in 0..<scale {
                        let px = (col + quiet) * scale + dx
                        let py = (row + quiet) * scale + dy
                        let idx = (py * side + px) * 4
                        rgba[idx] = 0
                        rgba[idx + 1] = 0
                        rgba[idx + 2] = 0
                        rgba[idx + 3] = 255
                    }
                }
            }
        }

        let decoded = GraceRideCoreBridge.decodeQrRgba(
            rgba: rgba,
            width: UInt32(side),
            height: UInt32(side)
        )
        XCTAssertEqual(decoded, payload)
    }

    func testGrokbotSvgGeneration() throws {
        let svg = try GraceRideCoreBridge.buildGrokbotSvg(
            shape: "hexagon",
            face: "happy",
            color: "blue",
            size: 256
        )
        XCTAssertTrue(svg.contains("<svg"))
        XCTAssertTrue(svg.contains("width=\"256\""))
        XCTAssertTrue(svg.contains("<path"))
    }

    func testPasswordPolicyAndUnicodeNormalization() {
        let shortVerdict = GraceRideCoreBridge.validatePassword(password: "short")
        XCTAssertFalse(shortVerdict.ok)
        XCTAssertEqual(shortVerdict.code, "too_short")

        // Decomposed Unicode (NFD: e + U+0301) should normalize cleanly to NFC and pass length check.
        let nfdPassphrase = "Cafe\u{0301} Lantern Harbour Morning Walk"
        let validVerdict = GraceRideCoreBridge.validatePassword(
            password: nfdPassphrase,
            email: "member@example.org",
            name: "Grace Member",
            phone: "0123456789"
        )
        XCTAssertTrue(validVerdict.ok)

        let piiVerdict = GraceRideCoreBridge.validatePassword(
            password: "GraceMemberSecret2026Long",
            email: "member@example.org",
            name: "Grace Member",
            phone: "0123456789"
        )
        XCTAssertFalse(piiVerdict.ok)
        XCTAssertEqual(piiVerdict.code, "compromised")
        XCTAssertEqual(piiVerdict.reason, "user_info")
    }

    func testStripJpegExifMetadata() throws {
        // Minimal JPEG: SOI + APP1(EXIF "Exif\0\0..") + EOI
        let jpegWithExif = Data([
            0xFF, 0xD8,
            0xFF, 0xE1, 0x00, 0x0A, 0x45, 0x78, 0x69, 0x66, 0x00, 0x00, 0x00, 0x00,
            0xFF, 0xD9,
        ])
        let stripped = try GraceRideCoreBridge.stripImageMetadata(bytes: jpegWithExif)
        XCTAssertTrue(stripped.modified)
        XCTAssertEqual(stripped.mime, "image/jpeg")
        XCTAssertEqual(stripped.bytes, Data([0xFF, 0xD8, 0xFF, 0xD9]))
    }

    func testExtractReceiptReference() {
        let receiptBytes = Data("Grab Receipt\nBooking ID: GR-9948271\nTotal: RM 18.50".utf8)
        let extracted = GraceRideCoreBridge.extractReceiptRef(
            bytes: receiptBytes,
            originalName: "receipt.txt",
            extraText: nil
        )
        XCTAssertEqual(extracted.reference, "GR-9948271")
        XCTAssertTrue(extracted.candidates.contains("GR-9948271"))
    }

    func testParseFareCsvAndOptimizeStops() throws {
        let csv = Data("Area,Standard,Late night\nSS2,12.00,15.50\n".utf8)
        let areasJson = #"[{"id":1,"name":"SS2"}]"#
        let parsedJson = try GraceRideCoreBridge.parseFareFileJson(
            bytes: csv,
            fileName: "fares.csv",
            areasJson: areasJson
        )
        XCTAssertTrue(parsedJson.contains("1200"))

        let stopInput = #"{"points":[{"lat":3.12,"lng":101.62},{"lat":3.14,"lng":101.64},{"lat":3.10,"lng":101.60}],"stops":[0,1,2]}"#
        let stopOut = try GraceRideCoreBridge.optimizeStopOrderJson(stopInput)
        XCTAssertTrue(stopOut.contains("\"order\""))
    }
}

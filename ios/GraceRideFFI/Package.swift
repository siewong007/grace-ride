// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "GraceRideFFI",
    platforms: [
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        .library(
            name: "GraceRideFFI",
            targets: ["GraceRideFFI"]
        ),
    ],
    targets: [
        .binaryTarget(
            name: "GraceRideFFIBinary",
            path: "Frameworks/GraceRideFFI.xcframework"
        ),
        .target(
            name: "GraceRideFFI",
            dependencies: ["GraceRideFFIBinary"],
            path: "Sources/GraceRideFFI"
        ),
        .testTarget(
            name: "GraceRideFFITests",
            dependencies: ["GraceRideFFI"],
            path: "Tests/GraceRideFFITests"
        ),
    ]
)

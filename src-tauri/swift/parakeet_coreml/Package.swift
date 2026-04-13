// swift-tools-version: 6.0

import PackageDescription

let package = Package(
    name: "HandyParakeetCoreMLBridge",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .library(
            name: "HandyParakeetCoreMLBridge",
            type: .static,
            targets: ["HandyParakeetCoreMLBridge"]
        ),
    ],
    dependencies: [
        .package(
            url: "https://github.com/FluidInference/FluidAudio.git",
            from: "0.13.6"
        ),
    ],
    targets: [
        .target(
            name: "HandyParakeetCoreMLBridge",
            dependencies: [
                .product(name: "FluidAudio", package: "FluidAudio"),
            ],
            path: "Sources/HandyParakeetCoreMLBridge"
        ),
    ]
)

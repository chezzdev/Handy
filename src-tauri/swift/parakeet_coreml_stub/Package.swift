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
    targets: [
        .target(
            name: "HandyParakeetCoreMLBridge",
            path: "Sources/HandyParakeetCoreMLBridge"
        ),
    ]
)

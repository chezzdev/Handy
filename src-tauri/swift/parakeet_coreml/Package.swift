// swift-tools-version: 6.0

import Foundation
import PackageDescription

let fluidAudioDependency: Package.Dependency
if let localFluidAudioPath = ProcessInfo.processInfo.environment["HANDY_FLUIDAUDIO_PATH"],
   !localFluidAudioPath.isEmpty
{
    fluidAudioDependency = .package(path: localFluidAudioPath)
} else {
    fluidAudioDependency = .package(
        url: "https://github.com/FluidInference/FluidAudio.git",
        from: "0.13.6"
    )
}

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
        fluidAudioDependency,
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

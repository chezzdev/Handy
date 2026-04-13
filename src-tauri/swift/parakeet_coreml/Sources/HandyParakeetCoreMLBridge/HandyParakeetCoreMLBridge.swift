import Dispatch
import Darwin
import Foundation
import FluidAudio

private func duplicateCString(_ text: String) -> UnsafeMutablePointer<CChar>? {
    text.withCString { strdup($0) }
}

private enum BridgeError: Error {
    case notInitialized
    case noResult
}

private func parakeetCacheDirectory() -> URL {
    AsrModels.defaultCacheDirectory(for: .v3)
}

private final class HandyParakeetCoreMLBridge {
    private var asrModels: AsrModels?
    private var asrManager: AsrManager?

    func initialize() throws {
        if asrManager != nil {
            return
        }

        final class InitBox: @unchecked Sendable {
            var models: AsrModels?
            var manager: AsrManager?
            var error: Error?
        }

        let box = InitBox()
        let semaphore = DispatchSemaphore(value: 0)

        Task.detached(priority: .userInitiated) {
            defer { semaphore.signal() }

            do {
                let models = try await AsrModels.downloadAndLoad(version: .v3)
                let manager = AsrManager(config: .default)
                try await manager.loadModels(models)
                box.models = models
                box.manager = manager
            } catch {
                box.error = error
            }
        }

        semaphore.wait()

        if let error = box.error {
            throw error
        }

        self.asrModels = box.models
        self.asrManager = box.manager
    }

    func transcribe(samples: [Float]) throws -> String {
        guard let asrManager else {
            throw BridgeError.notInitialized
        }

        final class ManagerBox: @unchecked Sendable {
            let manager: AsrManager

            init(_ manager: AsrManager) {
                self.manager = manager
            }
        }

        final class TranscribeBox: @unchecked Sendable {
            var text: String?
            var error: Error?
        }

        let managerBox = ManagerBox(asrManager)
        let box = TranscribeBox()
        let semaphore = DispatchSemaphore(value: 0)

        Task.detached(priority: .userInitiated) {
            defer { semaphore.signal() }

            do {
                let result = try await managerBox.manager.transcribe(samples)
                box.text = result.text
            } catch {
                box.error = error
            }
        }

        semaphore.wait()

        if let error = box.error {
            throw error
        }

        guard let text = box.text else {
            throw BridgeError.noResult
        }

        return text
    }
}

@_cdecl("handy_parakeet_coreml_bridge_create")
public func handyParakeetCoreMLBridgeCreate() -> UnsafeMutableRawPointer? {
    let bridge = HandyParakeetCoreMLBridge()
    return Unmanaged.passRetained(bridge).toOpaque()
}

@_cdecl("handy_parakeet_coreml_bridge_destroy")
public func handyParakeetCoreMLBridgeDestroy(_ bridge: UnsafeMutableRawPointer?) {
    guard let bridge else {
        return
    }

    Unmanaged<HandyParakeetCoreMLBridge>.fromOpaque(bridge).release()
}

@_cdecl("handy_parakeet_coreml_bridge_init")
public func handyParakeetCoreMLBridgeInit(_ bridge: UnsafeMutableRawPointer?) -> Int32 {
    guard let bridge else {
        return 0
    }

    do {
        let instance = Unmanaged<HandyParakeetCoreMLBridge>.fromOpaque(bridge).takeUnretainedValue()
        try instance.initialize()
        return 1
    } catch {
        return 0
    }
}

@_cdecl("handy_parakeet_coreml_bridge_transcribe_samples")
public func handyParakeetCoreMLBridgeTranscribeSamples(
    _ bridge: UnsafeMutableRawPointer?,
    _ samples: UnsafePointer<Float>?,
    _ sampleCount: Int
) -> UnsafeMutablePointer<CChar>? {
    guard let bridge, let samples, sampleCount > 0 else {
        return nil
    }

    do {
        let instance = Unmanaged<HandyParakeetCoreMLBridge>.fromOpaque(bridge).takeUnretainedValue()
        let buffer = UnsafeBufferPointer(start: samples, count: sampleCount)
        let text = try instance.transcribe(samples: Array(buffer))
        return duplicateCString(text)
    } catch {
        return nil
    }
}

@_cdecl("handy_parakeet_coreml_bridge_is_supported")
public func handyParakeetCoreMLBridgeIsSupported() -> Int32 {
    if #available(macOS 14.0, *) {
        return 1
    }

    return 0
}

@_cdecl("handy_parakeet_coreml_bridge_model_cache_dir")
public func handyParakeetCoreMLBridgeModelCacheDir() -> UnsafeMutablePointer<CChar>? {
    duplicateCString(parakeetCacheDirectory().path)
}

@_cdecl("handy_parakeet_coreml_bridge_models_exist")
public func handyParakeetCoreMLBridgeModelsExist() -> Int32 {
    AsrModels.modelsExist(at: parakeetCacheDirectory(), version: .v3) ? 1 : 0
}

@_cdecl("handy_parakeet_coreml_bridge_free_string")
public func handyParakeetCoreMLBridgeFreeString(_ string: UnsafeMutablePointer<CChar>?) {
    guard let string else {
        return
    }

    free(string)
}

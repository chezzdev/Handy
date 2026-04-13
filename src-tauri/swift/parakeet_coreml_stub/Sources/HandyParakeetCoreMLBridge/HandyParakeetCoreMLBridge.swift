import Darwin

private final class HandyParakeetCoreMLBridge {}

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
    guard bridge != nil else {
        return 0
    }

    return 0
}

@_cdecl("handy_parakeet_coreml_bridge_transcribe_samples")
public func handyParakeetCoreMLBridgeTranscribeSamples(
    _ bridge: UnsafeMutableRawPointer?,
    _ samples: UnsafePointer<Float>?,
    _ sampleCount: Int
) -> UnsafeMutablePointer<CChar>? {
    _ = bridge
    _ = samples
    _ = sampleCount
    return nil
}

@_cdecl("handy_parakeet_coreml_bridge_is_supported")
public func handyParakeetCoreMLBridgeIsSupported() -> Int32 {
    0
}

@_cdecl("handy_parakeet_coreml_bridge_model_cache_dir")
public func handyParakeetCoreMLBridgeModelCacheDir() -> UnsafeMutablePointer<CChar>? {
    nil
}

@_cdecl("handy_parakeet_coreml_bridge_models_exist")
public func handyParakeetCoreMLBridgeModelsExist() -> Int32 {
    0
}

@_cdecl("handy_parakeet_coreml_bridge_free_string")
public func handyParakeetCoreMLBridgeFreeString(_ string: UnsafeMutablePointer<CChar>?) {
    guard let string else {
        return
    }

    free(string)
}

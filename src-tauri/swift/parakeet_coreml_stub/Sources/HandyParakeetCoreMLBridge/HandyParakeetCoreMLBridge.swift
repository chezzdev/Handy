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

@_cdecl("handy_parakeet_coreml_bridge_free_string")
public func handyParakeetCoreMLBridgeFreeString(_ string: UnsafeMutablePointer<CChar>?) {
    guard let string else {
        return
    }

    free(string)
}

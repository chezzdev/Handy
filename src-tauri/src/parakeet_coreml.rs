use anyhow::{anyhow, Result};
use std::fs;
use std::path::Path;
use std::path::PathBuf;

fn coreml_model_dir() -> Result<PathBuf> {
    imp::model_cache_dir()
}

pub fn model_cache_dir() -> Result<PathBuf> {
    coreml_model_dir()
}

pub fn is_supported() -> bool {
    imp::is_supported()
}

pub fn is_model_available() -> bool {
    imp::is_model_available()
}

pub fn delete_model_files() -> Result<()> {
    let model_dir = coreml_model_dir()?;
    if !model_dir.exists() {
        return Err(anyhow!("Parakeet Core ML model files not found"));
    }

    fs::remove_dir_all(model_dir)?;
    Ok(())
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod imp {
    use super::*;
    use std::ffi::{c_void, CStr};
    use std::os::raw::c_char;
    use tauri::AppHandle;

    #[link(name = "HandyParakeetCoreMLBridge")]
    extern "C" {
        fn handy_parakeet_coreml_bridge_create() -> *mut c_void;
        fn handy_parakeet_coreml_bridge_destroy(bridge: *mut c_void);
        fn handy_parakeet_coreml_bridge_init(bridge: *mut c_void) -> i32;
        fn handy_parakeet_coreml_bridge_transcribe_samples(
            bridge: *mut c_void,
            samples: *const f32,
            sample_count: i32,
        ) -> *mut c_char;
        fn handy_parakeet_coreml_bridge_is_supported() -> i32;
        fn handy_parakeet_coreml_bridge_model_cache_dir() -> *mut c_char;
        fn handy_parakeet_coreml_bridge_models_exist() -> i32;
        fn handy_parakeet_coreml_bridge_free_string(string: *mut c_char);
    }

    fn string_from_bridge(ptr: *mut c_char) -> Result<String> {
        if ptr.is_null() {
            return Err(anyhow!("Parakeet Core ML bridge returned an empty string"));
        }

        let value = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        unsafe { handy_parakeet_coreml_bridge_free_string(ptr) };
        Ok(value)
    }

    struct ParakeetCoreMlBridge {
        ptr: *mut c_void,
    }

    unsafe impl Send for ParakeetCoreMlBridge {}
    unsafe impl Sync for ParakeetCoreMlBridge {}

    impl ParakeetCoreMlBridge {
        pub fn new() -> Result<Self> {
            let ptr = unsafe { handy_parakeet_coreml_bridge_create() };
            if ptr.is_null() {
                return Err(anyhow!("Failed to create Parakeet Core ML bridge"));
            }

            Ok(Self { ptr })
        }

        pub fn initialize(&self) -> Result<()> {
            let success = unsafe { handy_parakeet_coreml_bridge_init(self.ptr) };
            if success == 1 {
                Ok(())
            } else {
                Err(anyhow!(
                    "Parakeet Core ML initialization failed. Check your macOS Swift toolchain and network access for FluidAudio dependencies."
                ))
            }
        }

        pub fn transcribe_samples(
            &self,
            samples: &[f32],
        ) -> Result<transcribe_rs::TranscriptionResult> {
            if samples.is_empty() {
                return Ok(transcribe_rs::TranscriptionResult {
                    text: String::new(),
                    segments: None,
                });
            }

            let text_ptr = unsafe {
                handy_parakeet_coreml_bridge_transcribe_samples(
                    self.ptr,
                    samples.as_ptr(),
                    samples.len() as i32,
                )
            };

            if text_ptr.is_null() {
                return Err(anyhow!("Parakeet Core ML transcription failed"));
            }

            let text = unsafe { CStr::from_ptr(text_ptr) }
                .to_string_lossy()
                .into_owned();
            unsafe { handy_parakeet_coreml_bridge_free_string(text_ptr) };

            Ok(transcribe_rs::TranscriptionResult {
                text,
                segments: None,
            })
        }
    }

    impl Drop for ParakeetCoreMlBridge {
        fn drop(&mut self) {
            unsafe { handy_parakeet_coreml_bridge_destroy(self.ptr) };
        }
    }

    pub fn is_supported() -> bool {
        unsafe { handy_parakeet_coreml_bridge_is_supported() == 1 }
    }

    pub fn model_cache_dir() -> Result<PathBuf> {
        let path = string_from_bridge(unsafe { handy_parakeet_coreml_bridge_model_cache_dir() })?;
        Ok(PathBuf::from(path))
    }

    pub fn is_model_available() -> bool {
        if !is_supported() {
            return false;
        }

        unsafe { handy_parakeet_coreml_bridge_models_exist() == 1 }
    }

    pub fn prepare_model() -> Result<()> {
        let bridge = ParakeetCoreMlBridge::new()?;
        bridge.initialize()
    }

    pub struct ParakeetCoreMlEngine {
        bridge: ParakeetCoreMlBridge,
    }

    impl ParakeetCoreMlEngine {
        pub fn load_direct(_model_path: &Path) -> Result<Self> {
            let bridge = ParakeetCoreMlBridge::new()?;
            bridge.initialize()?;
            Ok(Self { bridge })
        }

        pub fn load(_app_handle: &AppHandle, _model_path: &Path) -> Result<Self> {
            Self::load_direct(_model_path)
        }

        pub fn transcribe(&self, audio: &[f32]) -> Result<transcribe_rs::TranscriptionResult> {
            self.bridge.transcribe_samples(audio)
        }
    }

    pub fn download_model(_app_handle: &AppHandle) -> Result<()> {
        prepare_model()
    }

    pub fn delete_model(_app_handle: &AppHandle) -> Result<()> {
        delete_model_files()
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
mod imp {
    use super::*;
    use tauri::AppHandle;

    fn unsupported_error() -> anyhow::Error {
        anyhow!("Parakeet Core ML requires macOS 14 or later on Apple Silicon")
    }

    pub fn is_supported() -> bool {
        false
    }

    pub fn model_cache_dir() -> Result<PathBuf> {
        Err(unsupported_error())
    }

    pub fn is_model_available() -> bool {
        false
    }

    pub fn prepare_model() -> Result<()> {
        Err(unsupported_error())
    }

    pub struct ParakeetCoreMlEngine;

    impl ParakeetCoreMlEngine {
        pub fn load_direct(_model_path: &Path) -> Result<Self> {
            Err(unsupported_error())
        }

        pub fn load(_app_handle: &AppHandle, _model_path: &Path) -> Result<Self> {
            Self::load_direct(_model_path)
        }

        pub fn transcribe(&self, _audio: &[f32]) -> Result<transcribe_rs::TranscriptionResult> {
            Err(unsupported_error())
        }
    }

    pub fn download_model(_app_handle: &AppHandle) -> Result<()> {
        Err(unsupported_error())
    }

    pub fn delete_model(_app_handle: &AppHandle) -> Result<()> {
        Err(unsupported_error())
    }
}

#[allow(unused_imports)]
pub use imp::{delete_model, download_model, ParakeetCoreMlEngine};

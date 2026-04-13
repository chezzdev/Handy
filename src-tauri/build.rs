fn main() {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    build_apple_intelligence_bridge();

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    build_parakeet_coreml_bridge();

    generate_tray_translations();

    tauri_build::build()
}

/// Generate tray menu translations from frontend locale files.
///
/// Source of truth: src/i18n/locales/*/translation.json
/// The English "tray" section defines the struct fields.
fn generate_tray_translations() {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    let out_dir = std::env::var("OUT_DIR").unwrap();
    let locales_dir = Path::new("../src/i18n/locales");

    println!("cargo:rerun-if-changed=../src/i18n/locales");

    // Collect all locale translations
    let mut translations: BTreeMap<String, serde_json::Value> = BTreeMap::new();

    for entry in fs::read_dir(locales_dir).unwrap().flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let lang = path.file_name().unwrap().to_str().unwrap().to_string();
        let json_path = path.join("translation.json");

        println!("cargo:rerun-if-changed={}", json_path.display());

        let content = fs::read_to_string(&json_path).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();

        if let Some(tray) = parsed.get("tray").cloned() {
            translations.insert(lang, tray);
        }
    }

    // English defines the schema
    let english = translations.get("en").unwrap().as_object().unwrap();
    let fields: Vec<_> = english
        .keys()
        .map(|k| (camel_to_snake(k), k.clone()))
        .collect();

    // Generate code
    let mut out = String::from(
        "// Auto-generated from src/i18n/locales/*/translation.json - do not edit\n\n",
    );

    // Struct
    out.push_str("#[derive(Debug, Clone)]\npub struct TrayStrings {\n");
    for (rust_field, _) in &fields {
        out.push_str(&format!("    pub {rust_field}: String,\n"));
    }
    out.push_str("}\n\n");

    // Static map
    out.push_str(
        "pub static TRANSLATIONS: Lazy<HashMap<&'static str, TrayStrings>> = Lazy::new(|| {\n",
    );
    out.push_str("    let mut m = HashMap::new();\n");

    for (lang, tray) in &translations {
        out.push_str(&format!("    m.insert(\"{lang}\", TrayStrings {{\n"));
        for (rust_field, json_key) in &fields {
            let val = tray.get(json_key).and_then(|v| v.as_str()).unwrap_or("");
            out.push_str(&format!(
                "        {rust_field}: \"{}\".to_string(),\n",
                escape_string(val)
            ));
        }
        out.push_str("    });\n");
    }

    out.push_str("    m\n});\n");

    fs::write(Path::new(&out_dir).join("tray_translations.rs"), out).unwrap();

    println!(
        "cargo:warning=Generated tray translations: {} languages, {} fields",
        translations.len(),
        fields.len()
    );
}

fn camel_to_snake(s: &str) -> String {
    s.chars()
        .enumerate()
        .fold(String::new(), |mut acc, (i, c)| {
            if c.is_uppercase() && i > 0 {
                acc.push('_');
            }
            acc.push(c.to_lowercase().next().unwrap());
            acc
        })
}

fn escape_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn build_apple_intelligence_bridge() {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const REAL_SWIFT_FILE: &str = "swift/apple_intelligence.swift";
    const STUB_SWIFT_FILE: &str = "swift/apple_intelligence_stub.swift";
    const BRIDGE_HEADER: &str = "swift/apple_intelligence_bridge.h";

    println!("cargo:rerun-if-changed={REAL_SWIFT_FILE}");
    println!("cargo:rerun-if-changed={STUB_SWIFT_FILE}");
    println!("cargo:rerun-if-changed={BRIDGE_HEADER}");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let object_path = out_dir.join("apple_intelligence.o");
    let static_lib_path = out_dir.join("libapple_intelligence.a");
    let module_cache_path = out_dir.join("apple_intelligence-module-cache");

    fs::create_dir_all(&module_cache_path)
        .expect("Failed to create module cache directory for Apple Intelligence bridge");

    let sdk_path = String::from_utf8(
        Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
            .expect("Failed to locate macOS SDK")
            .stdout,
    )
    .expect("SDK path is not valid UTF-8")
    .trim()
    .to_string();

    // Check if the SDK supports FoundationModels (required for Apple Intelligence)
    let framework_path =
        Path::new(&sdk_path).join("System/Library/Frameworks/FoundationModels.framework");
    let has_foundation_models = framework_path.exists();

    // Some Command Line Tools SDKs expose FoundationModels.framework but do not
    // provide the FoundationModelsMacros plugin required by @Generable.
    // Probe the compiler directly so we can fall back to stubs instead of
    // failing the entire Rust build.
    let probe_path = out_dir.join("foundation_models_probe.swift");
    fs::write(
        &probe_path,
        r#"import FoundationModels
@available(macOS 26.0, *)
@Generable
private struct ProbeModel: Sendable {
    let text: String
}
"#,
    )
    .expect("Failed to write FoundationModels probe file");

    let has_foundation_models_macros = if has_foundation_models {
        Command::new("xcrun")
            .args([
                "swiftc",
                "-target",
                "arm64-apple-macosx11.0",
                "-sdk",
                &sdk_path,
                "-typecheck",
                probe_path
                    .to_str()
                    .expect("Failed to convert probe path to string"),
            ])
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    } else {
        false
    };

    let source_file = if has_foundation_models && has_foundation_models_macros {
        println!("cargo:warning=Building with Apple Intelligence support.");
        REAL_SWIFT_FILE
    } else {
        println!(
            "cargo:warning=Apple Intelligence macros are unavailable in this SDK/toolchain. Building with stubs."
        );
        STUB_SWIFT_FILE
    };

    if !Path::new(source_file).exists() {
        panic!("Source file {} is missing!", source_file);
    }

    let swiftc_path = String::from_utf8(
        Command::new("xcrun")
            .args(["--find", "swiftc"])
            .output()
            .expect("Failed to locate swiftc")
            .stdout,
    )
    .expect("swiftc path is not valid UTF-8")
    .trim()
    .to_string();

    let toolchain_swift_lib = Path::new(&swiftc_path)
        .parent()
        .and_then(|p| p.parent())
        .map(|root| root.join("lib/swift/macosx"))
        .expect("Unable to determine Swift toolchain lib directory");
    let sdk_swift_lib = Path::new(&sdk_path).join("usr/lib/swift");

    // Use macOS 11.0 as deployment target for compatibility
    // The @available(macOS 26.0, *) checks in Swift handle runtime availability
    // Weak linking for FoundationModels is handled via cargo:rustc-link-arg below
    let status = Command::new("xcrun")
        .args([
            "swiftc",
            "-target",
            "arm64-apple-macosx11.0",
            "-sdk",
            &sdk_path,
            "-module-cache-path",
            module_cache_path
                .to_str()
                .expect("Failed to convert module cache path to string"),
            "-sdk-module-cache-path",
            module_cache_path
                .to_str()
                .expect("Failed to convert module cache path to string"),
            "-clang-scanner-module-cache-path",
            module_cache_path
                .to_str()
                .expect("Failed to convert module cache path to string"),
            "-O",
            "-import-objc-header",
            BRIDGE_HEADER,
            "-c",
            source_file,
            "-o",
            object_path
                .to_str()
                .expect("Failed to convert object path to string"),
        ])
        .status()
        .expect("Failed to invoke swiftc for Apple Intelligence bridge");

    if !status.success() {
        panic!("swiftc failed to compile {source_file}");
    }

    let status = Command::new("libtool")
        .args([
            "-static",
            "-o",
            static_lib_path
                .to_str()
                .expect("Failed to convert static lib path to string"),
            object_path
                .to_str()
                .expect("Failed to convert object path to string"),
        ])
        .status()
        .expect("Failed to create static library for Apple Intelligence bridge");

    if !status.success() {
        panic!("libtool failed for Apple Intelligence bridge");
    }

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=apple_intelligence");
    println!(
        "cargo:rustc-link-search=native={}",
        toolchain_swift_lib.display()
    );
    println!("cargo:rustc-link-search=native={}", sdk_swift_lib.display());
    println!("cargo:rustc-link-lib=framework=Foundation");

    if has_foundation_models && has_foundation_models_macros {
        // Use weak linking so the app can launch on systems without FoundationModels
        println!("cargo:rustc-link-arg=-weak_framework");
        println!("cargo:rustc-link-arg=FoundationModels");
    }

    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn build_parakeet_coreml_bridge() {
    use std::env;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const REAL_PACKAGE_DIR: &str = "swift/parakeet_coreml";
    const STUB_PACKAGE_DIR: &str = "swift/parakeet_coreml_stub";
    const PRODUCT_NAME: &str = "HandyParakeetCoreMLBridge";

    println!("cargo:rerun-if-changed={REAL_PACKAGE_DIR}/Package.swift");
    println!(
        "cargo:rerun-if-changed={REAL_PACKAGE_DIR}/Sources/HandyParakeetCoreMLBridge/HandyParakeetCoreMLBridge.swift"
    );
    println!("cargo:rerun-if-changed={STUB_PACKAGE_DIR}/Package.swift");
    println!(
        "cargo:rerun-if-changed={STUB_PACKAGE_DIR}/Sources/HandyParakeetCoreMLBridge/HandyParakeetCoreMLBridge.swift"
    );

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let build_root = out_dir.join("parakeet_coreml_bridge");
    let real_build_root = build_root.join("real");
    let stub_build_root = build_root.join("stub");
    let swiftc_path = String::from_utf8(
        Command::new("xcrun")
            .args(["--find", "swiftc"])
            .output()
            .expect("Failed to locate swiftc")
            .stdout,
    )
    .expect("swiftc path is not valid UTF-8")
    .trim()
    .to_string();
    let sdk_path = String::from_utf8(
        Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
            .expect("Failed to locate macOS SDK")
            .stdout,
    )
    .expect("SDK path is not valid UTF-8")
    .trim()
    .to_string();

    let toolchain_swift_lib = Path::new(&swiftc_path)
        .parent()
        .and_then(|p| p.parent())
        .map(|root| root.join("lib/swift/macosx"))
        .expect("Unable to determine Swift toolchain lib directory");
    let sdk_swift_lib = Path::new(&sdk_path).join("usr/lib/swift");

    let static_lib_path = if host_supports_parakeet_coreml() {
        build_swiftpm_static_library(Path::new(REAL_PACKAGE_DIR), &real_build_root, PRODUCT_NAME)
            .unwrap_or_else(|real_error| {
                println!(
                    "cargo:warning=SwiftPM build for {PRODUCT_NAME} failed, falling back to stub: {real_error}"
                );
                build_swiftpm_static_library(
                    Path::new(STUB_PACKAGE_DIR),
                    &stub_build_root,
                    PRODUCT_NAME,
                )
                .unwrap_or_else(|stub_error| {
                    panic!(
                        "Failed to build {PRODUCT_NAME} stub after real SwiftPM build failed: {stub_error}"
                    )
                })
            })
    } else {
        println!(
            "cargo:warning=Parakeet Core ML bridge requires macOS 14 or later on the build host. Building stub."
        );
        build_swiftpm_static_library(Path::new(STUB_PACKAGE_DIR), &stub_build_root, PRODUCT_NAME)
            .unwrap_or_else(|stub_error| {
                panic!("Failed to build {PRODUCT_NAME} stub: {stub_error}")
            })
    };

    println!(
        "cargo:rustc-link-search=native={}",
        static_lib_path.display()
    );
    println!("cargo:rustc-link-lib=static={PRODUCT_NAME}");
    println!(
        "cargo:rustc-link-search=native={}",
        toolchain_swift_lib.display()
    );
    println!("cargo:rustc-link-search=native={}", sdk_swift_lib.display());
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=AVFoundation");
    println!("cargo:rustc-link-lib=framework=CoreML");
    println!("cargo:rustc-link-lib=framework=Accelerate");
    println!("cargo:rustc-link-lib=framework=Metal");
    println!("cargo:rustc-link-lib=framework=MetalPerformanceShaders");
    println!("cargo:rustc-link-lib=dylib=swiftCore");
    println!("cargo:rustc-link-lib=c++");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn host_supports_parakeet_coreml() -> bool {
    use std::process::Command;

    let output = match Command::new("sw_vers").arg("-productVersion").output() {
        Ok(output) if output.status.success() => output,
        _ => return false,
    };

    let version = String::from_utf8_lossy(&output.stdout);
    let Some(major) = version.trim().split('.').next() else {
        return false;
    };

    major
        .parse::<u32>()
        .map(|major| major >= 14)
        .unwrap_or(false)
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn build_swiftpm_static_library(
    package_path: &std::path::Path,
    build_root: &std::path::Path,
    product_name: &str,
) -> Result<std::path::PathBuf, String> {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    fs::create_dir_all(build_root).map_err(|err| {
        format!(
            "failed to create SwiftPM build root {}: {err}",
            build_root.display()
        )
    })?;

    let scratch_path = build_root.join("scratch");
    let cache_path = build_root.join("cache");
    let config_path = build_root.join("config");
    let security_path = build_root.join("security");
    let module_cache_path = build_root.join("module-cache");

    for dir in [
        &scratch_path,
        &cache_path,
        &config_path,
        &security_path,
        &module_cache_path,
    ] {
        fs::create_dir_all(dir)
            .map_err(|err| format!("failed to create {}: {err}", dir.display()))?;
    }

    let package_path_str = package_path
        .to_str()
        .ok_or_else(|| {
            format!(
                "package path is not valid UTF-8: {}",
                package_path.display()
            )
        })?
        .to_string();
    let scratch_path_str = scratch_path
        .to_str()
        .ok_or_else(|| {
            format!(
                "scratch path is not valid UTF-8: {}",
                scratch_path.display()
            )
        })?
        .to_string();
    let cache_path_str = cache_path
        .to_str()
        .ok_or_else(|| format!("cache path is not valid UTF-8: {}", cache_path.display()))?
        .to_string();
    let config_path_str = config_path
        .to_str()
        .ok_or_else(|| format!("config path is not valid UTF-8: {}", config_path.display()))?
        .to_string();
    let security_path_str = security_path
        .to_str()
        .ok_or_else(|| {
            format!(
                "security path is not valid UTF-8: {}",
                security_path.display()
            )
        })?
        .to_string();
    let module_cache_path_str = module_cache_path
        .to_str()
        .ok_or_else(|| {
            format!(
                "module cache path is not valid UTF-8: {}",
                module_cache_path.display()
            )
        })?
        .to_string();

    let args = vec![
        "swift".to_string(),
        "build".to_string(),
        "--package-path".to_string(),
        package_path_str,
        "-c".to_string(),
        "release".to_string(),
        "--product".to_string(),
        product_name.to_string(),
        "--disable-sandbox".to_string(),
        "--scratch-path".to_string(),
        scratch_path_str,
        "--cache-path".to_string(),
        cache_path_str,
        "--config-path".to_string(),
        config_path_str,
        "--security-path".to_string(),
        security_path_str,
        "-Xswiftc".to_string(),
        "-module-cache-path".to_string(),
        "-Xswiftc".to_string(),
        module_cache_path_str.clone(),
        "-Xswiftc".to_string(),
        "-sdk-module-cache-path".to_string(),
        "-Xswiftc".to_string(),
        module_cache_path_str.clone(),
        "-Xcc".to_string(),
        format!("-fmodules-cache-path={module_cache_path_str}"),
    ];

    let output = Command::new("xcrun")
        .env("CLANG_MODULE_CACHE_PATH", &module_cache_path_str)
        .env("MODULE_CACHE_PATH", &module_cache_path_str)
        .args(&args)
        .output()
        .map_err(|err| {
            format!(
                "failed to invoke SwiftPM for {}: {err}",
                package_path.display()
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "swift build failed for {} (status {:?}): {}",
            package_path.display(),
            output.status.code(),
            stderr.trim()
        ));
    }

    let lib_name = format!("lib{product_name}.a");
    if let Some(lib_path) = find_file_named(build_root, &lib_name) {
        return Ok(lib_path.parent().map(Path::to_path_buf).unwrap_or_else(|| {
            panic!("static library path has no parent: {}", lib_path.display())
        }));
    }

    Err(format!(
        "swift build succeeded for {} but {} was not found under {}",
        package_path.display(),
        lib_name,
        build_root.display()
    ))
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn find_file_named(root: &std::path::Path, file_name: &str) -> Option<std::path::PathBuf> {
    use std::fs;

    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name() == Some(std::ffi::OsStr::new(file_name)) {
                return Some(path);
            }
        }
    }

    None
}

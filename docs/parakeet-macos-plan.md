# Parakeet macOS Backend Plan

## Goal

Add a fast `Parakeet` backend for `macOS` on `Apple Silicon` in a Handy-native way.

Current target shape:

- Keep the existing `transcribe-rs` ONNX path as the default fallback.
- Keep the existing Whisper path as-is. Handy already reaches `whisper.cpp` through `transcribe-rs`.
- Add a separate `Parakeet` backend for `macOS + aarch64` with a direct `Core ML` path.
- Keep the model switch and download flow aligned with Handy's existing architecture.

## Current State

These repo changes are already present in the working tree:

- `src-tauri/Cargo.toml`
  - macOS `transcribe-rs` moved to `0.3.8`
  - enabled `ort-coreml`
- `src-tauri/src/settings.rs`
  - added `OrtAcceleratorSetting::CoreMl`
- `src-tauri/src/managers/transcription.rs`
  - mapped `coreml` to `accel::OrtAccelerator::CoreMl`
  - kept `Auto` on Apple Silicon pinned to `CpuOnly`
- `src/components/settings/AccelerationSelector.tsx`
  - exposed `Core ML` in the UI
- `src/bindings.ts`
  - updated generated TS union for `OrtAcceleratorSetting`
- `src/i18n/locales/en/translation.json`
- `src/i18n/locales/ru/translation.json`
  - documented the new explicit `Core ML` option
- `README.md`
  - clarified Whisper and Parakeet runtime wording
- `src-tauri/build.rs`
  - added a compiler probe for `FoundationModelsMacros`
  - falls back to the Apple Intelligence stubs when the SDK is incomplete

## Current Implementation Status

The repo now contains a first native `Parakeet` Core ML path for `macOS + aarch64`:

- a new model id: `parakeet-tdt-0.6b-v3-coreml`
- a new engine type: `ParakeetCoreMl`
- a Rust wrapper in `src-tauri/src/parakeet_coreml.rs`
- a SwiftPM bridge package in `src-tauri/swift/parakeet_coreml`
- a matching stub bridge package in `src-tauri/swift/parakeet_coreml_stub`

Current runtime behavior:

- `build.rs` builds the real SwiftPM bridge on `macOS 14+` build hosts
- if SwiftPM cannot fetch or compile `FluidAudio`, Handy links the stub bridge and still builds
- if the build host is below `macOS 14`, Handy links the stub bridge directly
- the real bridge path now validates on a machine that can fetch `FluidAudio`
- `HANDY_FLUIDAUDIO_PATH` can point SwiftPM at a local `FluidAudio` checkout for faster local iteration

Current UX shape:

- the native backend is exposed as a separate model entry so ONNX and Core ML can be compared side by side
- the Core ML model download is backed by the `FluidAudio` cache
- the Core ML model is only exposed on supported `macOS 14+ Apple Silicon` runtimes
- cancel stays hidden in the current UI because the underlying `FluidAudio` initialization is still blocking
- backend-side cancellation now suppresses late `complete` events and removes a late-finished cache if the user already cancelled

Current integration details:

- Handy now asks the Swift bridge for the canonical `FluidAudio` cache directory
- Handy now asks the Swift bridge whether the `Parakeet` cache is complete instead of hardcoding the expected file list
- the bridge exports runtime support checks, cache path resolution, cache existence checks, model initialization, and transcription
- the fallback ONNX `Parakeet` path remains unchanged

## Benchmark Result: ORT Core ML

Initial benchmark on this machine showed that the direct ONNX Runtime `Core ML` execution path is slower than the existing CPU path for the current Handy `Parakeet V3 int8` model.

Sample:

- audio: `product_names.wav`
- duration: `56.104s`
- model: `parakeet-tdt-0.6b-v3-int8`

Results:

- `CPU`
  - load: `2104ms`
  - transcribe: `7139ms`
  - realtime factor: `7.859x`
- `Core ML`
  - load: `11887ms`
  - transcribe: `29958ms`
  - realtime factor: `1.873x`
- `Core ML` warm retry
  - load: `9489ms`
  - transcribe: `26834ms`
  - realtime factor: `2.091x`

Decision:

- keep `Core ML` exposed as an explicit advanced option
- keep `Auto` on Apple Silicon on the historical CPU path
- pursue a direct `FluidAudio`-style backend for the fast path

## Benchmark Result: Native FluidAudio Core ML

Release benchmark data on the same machine now shows a strong speedup for the direct `FluidAudio` backend once the model is loaded.

Current fallback backend:

- harness: upstream `transcribe-rs` release benchmark example
- audio: `product_names.wav`
- duration: `56.104s`
- model: `parakeet-tdt-0.6b-v3-int8`
- result:
  - load: `795ms`
  - transcribe: `4060ms`
  - realtime factor: `13.817x`

Native Core ML backend:

- harness: `src-tauri/examples/parakeet_benchmark.rs` in Handy, `release`, `coreml` mode
- audio: `product_names.wav`
- duration: `56.104s`
- model: `parakeet-tdt-0.6b-v3-coreml`
- result:
  - load: `18864ms`
  - first transcribe: `624ms`
  - repeat transcribe: `541ms`
  - realtime factor: `89.910x`
  - repeat realtime factor: `103.704x`

Interpretation:

- the ONNX and native numbers come from separate release harnesses, so treat the comparison as directional rather than lab-grade
- the native `FluidAudio` path is much faster for the actual transcription step
- the native path has a much heavier cold start because the bridge loads and prepares the Core ML stack
- this backend fits Handy best when the selected model stays resident between voice notes
- this backend should stay explicit for now while the cold-start UX is still rough

## Architecture Notes

Relevant Handy files:

- `src-tauri/src/managers/model.rs`
  - hardcoded model catalog
  - download, verification, extraction, and model path resolution
- `src-tauri/src/managers/transcription.rs`
  - runtime loading, backend dispatch, inference, unload behavior
- `src-tauri/src/settings.rs`
  - persisted settings
- `src/components/settings/AccelerationSelector.tsx`
  - current advanced acceleration UI
- `src/components/settings/models/ModelsSettings.tsx`
  - model management UI

Important observations:

- Handy has one selected model id in settings: `selected_model`
- model metadata is keyed by a single `ModelInfo`
- directory-based models already exist and fit the Parakeet layout well
- the current `Parakeet` load path is `ParakeetModel::load(&model_path, &Quantization::Int8)`
- there is no backend-specific model artifact abstraction yet
- the frontend treats each `model.id` as a distinct card and dropdown entry

## Runtime Findings From FluidAudio Research

Local reference points:

- `/tmp/fluidaudio-rs`
- `/tmp/parakeet-cli`

Observed API shape:

- `fluidaudio-rs` standard ASR initializes through `AsrModels.downloadAndLoad()`
- `parakeet-cli` uses `AsrModels.downloadAndLoad(version: .v3)` and `AsrManager.loadModels(models)`
- the Rust wrapper exposes `transcribe_samples(&[f32])`, which is a good fit for Handy's audio path
- a caller-specified model directory is visible for `Qwen3`, but not for the standard `Parakeet` ASR path in the wrapper code we inspected
- current local FluidAudio caches Parakeet models under `~/Library/Application Support/FluidAudio/Models/parakeet-tdt-0.6b-v3`
- there is API drift between wrappers:
  - `fluidaudio-rs` on older `FluidAudio` uses `initialize(models: ...)`
  - `parakeet-cli` on `FluidAudio 0.13.6` uses `loadModels(models)`

Practical consequence:

- a direct dependency on `fluidaudio-rs` would currently inherit its own model download behavior
- the first fast prototype is likely cleaner as an in-tree Swift bridge inside Handy
- that bridge can start with `FluidAudio`'s native download flow, then evolve toward Handy-managed artifacts if the underlying API allows it
- pinning a SwiftPM dependency directly in Handy will be more predictable than depending on wrapper behavior that is already drifting

## Recommended Next Step

Build a dedicated `Parakeet` backend for `macOS + aarch64` that loads a `Core ML` model through a direct Swift bridge around `FluidAudio`, then routes transcription through that backend from `TranscriptionManager`.

Likely shape:

1. Add a new loaded-engine variant for the native path.
2. Load the native backend only for supported `Parakeet` models.
3. Keep the current ONNX path as fallback when:
   - the platform is unsupported
   - native assets are unavailable
   - the native bridge fails to initialize
4. Keep model selection stable from the user's point of view.

## Open Implementation Question

The main design choice is how backend choice is represented in Handy and where the native `Core ML` model assets live.

Backend representation options:

### Option 1: Separate macOS-native model entry

Pros:

- smallest code change in the current architecture
- easiest way to compare ONNX and native paths side by side
- no new persisted backend selector required

Costs:

- duplicates the same logical Parakeet family in the UI
- requires clear naming to avoid confusion

### Option 2: One logical model with backend-aware artifacts

Pros:

- cleaner long-term UX
- preserves a single Parakeet identity in settings and history

Costs:

- larger refactor in `ModelInfo`, bindings, download state, and selection logic
- broader frontend and backend diff surface

Two realistic options:

### Option A: Handy-managed model assets

Pros:

- keeps download progress, verification, extraction, and deletion inside Handy
- fits the current UX

Costs:

- requires adding separate metadata for the macOS native artifact
- likely requires a backend-aware `ModelInfo` extension

### Option B: Native bridge manages its own assets

Pros:

- can move faster for the first prototype
- matches some existing `FluidAudio`-style tooling

Costs:

- duplicates model lifecycle logic
- weaker fit with Handy's current architecture

Current preference:

- first implementation can use a separate macOS-native model entry if it speeds up validation
- the long-term shape should converge on Handy-managed artifacts behind one logical Parakeet family

## Task Breakdown

### Track 1: Native Runtime

- add an in-tree Swift package or bridge target that depends on `FluidAudio`
- define a narrow Rust-facing interface:
  - `load(model_dir)`
  - `transcribe_f32(samples, sample_rate)`
  - `unload()`
- first implementation can let `model_dir` be optional and use library-managed downloads
- second implementation pass can wire explicit Handy-managed model paths if the underlying API supports it

### Track 2: Handy Integration

- add a `LoadedEngine` variant for the native `Parakeet` backend
- gate it behind `macOS + aarch64`
- add backend selection logic around the existing `EngineType::Parakeet` branch
- preserve the current ONNX fallback path

### Track 3: Model Lifecycle

- define how native `Parakeet` assets are declared in `ModelManager`
- decide whether one `ModelInfo` can expose multiple artifacts or whether native assets need a sibling entry
- keep delete, verify, and download progress behavior coherent

### Track 4: UX

- show the current backend clearly when a `Parakeet` model is selected
- keep the first version explicit and advanced
- avoid automatic migration until benchmark data is strong

### Track 5: Validation

- local build on `macOS Apple Silicon`
- model download flow
- transcription success
- CPU vs native backend benchmark
- failure path back to current ONNX runtime

## Guardrails

- Do not add a second Whisper backend. Handy already reaches `whisper.cpp`.
- Keep `Windows` and `Linux` behavior unchanged.
- Keep current `Parakeet` ONNX transcription working throughout the migration.
- Favor small, reviewable commits.

#[allow(dead_code)]
#[path = "../src/parakeet_coreml.rs"]
mod parakeet_coreml;

use anyhow::{anyhow, Context, Result};
use hound::WavReader;
use std::path::PathBuf;
use std::time::Instant;
use transcribe_rs::onnx::{
    parakeet::{ParakeetModel, ParakeetParams, TimestampGranularity},
    Quantization,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum BenchmarkMode {
    Both,
    Onnx,
    CoreMl,
}

fn read_wav_samples(path: &PathBuf) -> Result<Vec<f32>> {
    let mut reader =
        WavReader::open(path).with_context(|| format!("failed to open wav {}", path.display()))?;
    let spec = reader.spec();

    if spec.channels != 1 {
        return Err(anyhow!("expected mono wav, got {} channels", spec.channels));
    }

    if spec.sample_rate != 16_000 {
        return Err(anyhow!("expected 16kHz wav, got {} Hz", spec.sample_rate));
    }

    match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|sample| sample.map_err(anyhow::Error::from))
            .collect(),
        hound::SampleFormat::Int => {
            let scale = (1_i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|sample| {
                    sample
                        .map(|value| value as f32 / scale)
                        .map_err(anyhow::Error::from)
                })
                .collect()
        }
    }
}

fn preview_text(text: &str) -> String {
    const LIMIT: usize = 120;
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let preview = compact.chars().take(LIMIT).collect::<String>();
    if compact.chars().count() <= LIMIT {
        compact
    } else {
        format!("{preview}...")
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let mode = match args.first().map(String::as_str) {
        Some("both") => {
            args.remove(0);
            BenchmarkMode::Both
        }
        Some("onnx") => {
            args.remove(0);
            BenchmarkMode::Onnx
        }
        Some("coreml") => {
            args.remove(0);
            BenchmarkMode::CoreMl
        }
        _ => BenchmarkMode::Both,
    };

    let audio_path = PathBuf::from(
        args.first()
            .cloned()
            .unwrap_or_else(|| "/tmp/transcribe-rs/samples/product_names.wav".to_string()),
    );
    let onnx_model_path = PathBuf::from(
        args.get(1)
            .cloned()
            .unwrap_or_else(|| "/tmp/transcribe-rs/models/parakeet-tdt-0.6b-v3-int8".to_string()),
    );
    let coreml_model_path = match args.get(2) {
        Some(path) => PathBuf::from(path),
        None => parakeet_coreml::model_cache_dir()
            .context("failed to resolve Core ML model cache dir")?,
    };

    let audio = read_wav_samples(&audio_path)?;
    let audio_seconds = audio.len() as f64 / 16_000.0;

    println!("audio={}", audio_path.display());
    println!("seconds={audio_seconds:.3}");
    println!("onnx_model={}", onnx_model_path.display());
    println!("coreml_model={}", coreml_model_path.display());

    if matches!(mode, BenchmarkMode::Both | BenchmarkMode::Onnx) {
        let onnx_params = ParakeetParams {
            timestamp_granularity: Some(TimestampGranularity::Segment),
            ..Default::default()
        };

        let load_start = Instant::now();
        let mut onnx_engine = ParakeetModel::load(&onnx_model_path, &Quantization::Int8)
            .context("failed to load ONNX Parakeet model")?;
        let onnx_load_ms = load_start.elapsed().as_millis();

        let run_start = Instant::now();
        let onnx_result = onnx_engine
            .transcribe_with(&audio, &onnx_params)
            .context("failed to transcribe with ONNX Parakeet")?;
        let onnx_transcribe_ms = run_start.elapsed().as_millis();

        let warm_start = Instant::now();
        let _ = onnx_engine
            .transcribe_with(&audio, &onnx_params)
            .context("failed to repeat ONNX Parakeet transcription")?;
        let onnx_repeat_ms = warm_start.elapsed().as_millis();

        println!(
            "onnx load_ms={} transcribe_ms={} repeat_ms={} rtfx={:.3} repeat_rtfx={:.3} text=\"{}\"",
            onnx_load_ms,
            onnx_transcribe_ms,
            onnx_repeat_ms,
            audio_seconds / (onnx_transcribe_ms as f64 / 1000.0),
            audio_seconds / (onnx_repeat_ms as f64 / 1000.0),
            preview_text(&onnx_result.text)
        );
    }

    if matches!(mode, BenchmarkMode::Both | BenchmarkMode::CoreMl) {
        let load_start = Instant::now();
        let coreml_engine = parakeet_coreml::ParakeetCoreMlEngine::load_direct(&coreml_model_path)
            .context("failed to load Core ML Parakeet engine")?;
        let coreml_load_ms = load_start.elapsed().as_millis();

        let run_start = Instant::now();
        let coreml_result = coreml_engine
            .transcribe(&audio)
            .context("failed to transcribe with Core ML Parakeet")?;
        let coreml_transcribe_ms = run_start.elapsed().as_millis();

        let warm_start = Instant::now();
        let _ = coreml_engine
            .transcribe(&audio)
            .context("failed to repeat Core ML Parakeet transcription")?;
        let coreml_repeat_ms = warm_start.elapsed().as_millis();

        println!(
            "coreml load_ms={} transcribe_ms={} repeat_ms={} rtfx={:.3} repeat_rtfx={:.3} text=\"{}\"",
            coreml_load_ms,
            coreml_transcribe_ms,
            coreml_repeat_ms,
            audio_seconds / (coreml_transcribe_ms as f64 / 1000.0),
            audio_seconds / (coreml_repeat_ms as f64 / 1000.0),
            preview_text(&coreml_result.text)
        );
    }

    Ok(())
}

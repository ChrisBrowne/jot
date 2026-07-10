// Standalone file transcriber: reads a 16kHz mono WAV and prints the transcript.
// Reuses jot's whisper-rs (whisper.cpp) dependency. Unlike src/transcribe.rs this
// does NOT use single_segment, so it transcribes an arbitrarily long recording.
//
// Usage:
//   JOT_WHISPER_MODEL=ggml-large-v3-turbo-q5_0.bin \
//     cargo run --release --example transcribe_file -- input.wav [output.txt]

use anyhow::{anyhow, Result};
use std::io::Write;
use std::path::PathBuf;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let wav_path = args.next().ok_or_else(|| anyhow!("usage: transcribe_file <input.wav> [output.txt]"))?;
    let out_path = args.next();

    // Read WAV (expected: 16kHz mono, 16-bit PCM) into f32 samples.
    let mut reader = hound::WavReader::open(&wav_path)?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != 16000 {
        eprintln!(
            "warning: expected 16kHz mono, got {}ch @ {}Hz",
            spec.channels, spec.sample_rate
        );
    }
    let audio: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => reader
            .samples::<i16>()
            .map(|s| s.map(|v| v as f32 / 32768.0))
            .collect::<Result<_, _>>()?,
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
    };
    eprintln!("loaded {:.1}s of audio", audio.len() as f32 / 16000.0);

    let model_path = get_model_path()?;
    eprintln!("loading model: {}", model_path.display());
    let ctx = WhisperContext::new_with_params(
        &model_path.to_string_lossy(),
        WhisperContextParameters::default(),
    )
    .map_err(|e| anyhow!("failed to load model: {}", e))?;
    let mut state = ctx.create_state().map_err(|e| anyhow!("state: {}", e))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_print_progress(true);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    if let Ok(n) = std::thread::available_parallelism() {
        params.set_n_threads(n.get() as i32);
    }

    eprintln!("transcribing...");
    state.full(params, &audio).map_err(|e| anyhow!("transcription failed: {}", e))?;

    let n = state.full_n_segments();
    let mut text = String::new();
    for i in 0..n {
        if let Some(seg) = state.get_segment(i) {
            if let Ok(s) = seg.to_str_lossy() {
                // whisper timestamps are in centiseconds (10ms units).
                let start = seg.start_timestamp() as f64 / 100.0;
                text.push_str(&format!("[{}] {}\n", fmt_ts(start), s.trim()));
            }
        }
    }

    match out_path {
        Some(p) => {
            let mut f = std::fs::File::create(&p)?;
            f.write_all(text.as_bytes())?;
            eprintln!("wrote {} segments to {}", n, p);
        }
        None => print!("{}", text),
    }
    Ok(())
}

fn fmt_ts(secs: f64) -> String {
    let total = secs as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", m, s)
    }
}

fn get_model_path() -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| anyhow!("HOME not set"))?;
    let model_name =
        std::env::var("JOT_WHISPER_MODEL").unwrap_or_else(|_| "ggml-base.en.bin".to_string());
    let path = PathBuf::from(home)
        .join(".local/share/jot/models")
        .join(&model_name);
    if !path.exists() {
        return Err(anyhow!("model not found at {:?}", path));
    }
    Ok(path)
}

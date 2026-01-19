use anyhow::{anyhow, Result};
use std::path::PathBuf;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub struct Transcriber {
    ctx: WhisperContext,
}

impl Transcriber {
    pub fn new() -> Result<Self> {
        let model_path = get_model_path()?;
        let params = WhisperContextParameters::default();
        let ctx = WhisperContext::new_with_params(&model_path.to_string_lossy(), params)
            .map_err(|e| anyhow!("Failed to load Whisper model: {}", e))?;
        Ok(Self { ctx })
    }

    pub fn transcribe(&self, audio: &[f32]) -> Result<String> {
        let mut state = self
            .ctx
            .create_state()
            .map_err(|e| anyhow!("Failed to create state: {}", e))?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("en"));
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_single_segment(true);

        state
            .full(params, audio)
            .map_err(|e| anyhow!("Transcription failed: {}", e))?;

        let num_segments = state.full_n_segments();

        let mut text = String::new();
        for i in 0..num_segments {
            if let Some(segment) = state.get_segment(i) {
                if let Ok(segment_text) = segment.to_str_lossy() {
                    text.push_str(&segment_text);
                }
            }
        }
        println!("MOOOOO: this is the text from the transscriber {}", text);

        Ok(text.trim().to_string())
    }
}

fn get_model_path() -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| anyhow!("HOME not set"))?;
    let model_name = std::env::var("JOT_WHISPER_MODEL")
        .unwrap_or_else(|_| "ggml-base.en.bin".to_string());
    let path = PathBuf::from(home).join(".local/share/jot/models").join(&model_name);

    if !path.exists() {
        return Err(anyhow!(
            "Whisper model not found at {:?}\n\
            Download a model with:\n\
            mkdir -p ~/.local/share/jot/models\n\
            wget -O ~/.local/share/jot/models/{} \\\n  \
            https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
            path, model_name, model_name
        ));
    }

    Ok(path)
}

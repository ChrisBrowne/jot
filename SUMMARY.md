# Jot - Voice-to-Text Dictation App

## Files created in `/home/topher/dev/speech/jot/`
- `Cargo.toml` - dependencies
- `src/main.rs` - GTK4 app and UI
- `src/audio.rs` - audio recording with cpal
- `src/transcribe.rs` - Whisper integration
- `src/output.rs` - ydotool text injection

## Whisper model downloaded to
- `~/.local/share/jot/models/ggml-base.en.bin`

## What's left to do

1. Test the app from your terminal:
   ```bash
   cd /home/topher/dev/speech/jot
   ./target/debug/jot
   ```

2. If it works, set up the global shortcut in GNOME Settings:
   - Settings → Keyboard → Custom Shortcuts
   - Command: `/home/topher/dev/speech/jot/target/debug/jot`
   - Shortcut: Super+Shift+D

3. Optionally build a release version for faster startup:
   ```bash
   cargo build --release
   ```

## How it works
1. Press Super+Shift+D (after setting up the shortcut)
2. A "Recording..." window appears and starts capturing audio
3. Speak into your microphone
4. Press Ctrl+Y or click "Stop Recording"
5. Whisper transcribes your speech
6. The text is typed into whatever window was previously active (via ydotool)

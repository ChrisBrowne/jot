# Jot

A voice-to-text dictation app for Linux. Speak into your microphone and have the transcribed text typed into any application.

## How it works

1. Launch Jot (or trigger via keyboard shortcut)
2. A "Recording..." window appears and captures audio
3. Speak into your microphone
4. Press Ctrl+Y or click "Stop Recording" (or Escape to cancel)
5. Whisper transcribes your speech locally
6. The text is typed into the previously focused window

### Keyboard shortcuts

- **Ctrl+Y** - Stop recording and transcribe
- **Escape** - Cancel without transcribing

## Requirements

- Linux with PipeWire or ALSA
- GTK4 and libadwaita
- ydotool (for typing text) or wl-clipboard (fallback)
- Whisper model file

## Installation

### 1. Install dependencies (Fedora)

```bash
sudo dnf install gtk4-devel libadwaita-devel ydotool
```

### 2. Download Whisper model

```bash
mkdir -p ~/.local/share/jot/models
wget -O ~/.local/share/jot/models/ggml-base.en.bin \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin
```

### 3. Build

```bash
cargo build --release
```

### 4. Set up ydotool

Ensure ydotoold is running:

```bash
systemctl --user enable --now ydotool
```

## Usage

Run directly:

```bash
./target/release/jot
```

### Using a different Whisper model

By default, Jot uses `ggml-base.en.bin`. To use a different model, set the `JOT_WHISPER_MODEL` environment variable:

```bash
JOT_WHISPER_MODEL=ggml-large.bin jot
```

Available models can be found at [whisper.cpp on Hugging Face](https://huggingface.co/ggerganov/whisper.cpp). Download your chosen model to `~/.local/share/jot/models/`.

### Global keyboard shortcut (GNOME)

1. Settings → Keyboard → Custom Shortcuts
2. Add new shortcut:
   - Name: Jot
   - Command: `/path/to/jot/target/release/jot`
   - Shortcut: Super+Shift+D (or your preference)

## License

MIT

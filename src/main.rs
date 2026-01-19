mod audio;
mod output;
mod transcribe;

use audio::AudioRecorder;
use gtk4::prelude::*;
use gtk4::{glib, Application, ApplicationWindow, Box, Button, Label, Orientation};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use transcribe::Transcriber;

const APP_ID: &str = "io.github.jot";

fn main() -> glib::ExitCode {
    adw::init().expect("Failed to initialize libadwaita");

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &Application) {
    let recorder = Rc::new(RefCell::new(
        AudioRecorder::new().expect("Failed to create audio recorder"),
    ));

    // Load the transcriber in background so window appears immediately
    let (transcriber_tx, transcriber_rx) = mpsc::channel::<Result<Transcriber, String>>();
    thread::spawn(move || {
        let result = Transcriber::new().map_err(|e| e.to_string());
        let _ = transcriber_tx.send(result);
    });
    let transcriber_rx = Rc::new(RefCell::new(Some(transcriber_rx)));

    // Read model name from environment variable
    let model_name = std::env::var("JOT_WHISPER_MODEL")
        .unwrap_or_else(|_| "ggml-base.en.bin".to_string());
    let window_title = format!("Jot - Recording ({})", model_name);

    let window = ApplicationWindow::builder()
        .application(app)
        .title(&window_title)
        .default_width(450)
        .default_height(150)
        .resizable(false)
        .build();

    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        r#"
        .recording-label {
            font-size: 24px;
            font-weight: bold;
            color: #e01b24;
        }
        .status-label {
            font-size: 14px;
            color: #888;
        }
        .stop-button {
            padding: 12px 24px;
        }
    "#,
    );
    gtk4::style_context_add_provider_for_display(
        &gtk4::gdk::Display::default().expect("Could not get default display"),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let content = Box::new(Orientation::Vertical, 12);
    content.set_margin_top(20);
    content.set_margin_bottom(20);
    content.set_margin_start(20);
    content.set_margin_end(20);

    let recording_label = Label::new(Some("Recording..."));
    recording_label.add_css_class("recording-label");

    let status_label = Label::new(Some("Ctrl+Y to finish, Escape to cancel"));
    status_label.add_css_class("status-label");

    let stop_button = Button::with_label("Stop Recording");
    stop_button.add_css_class("destructive-action");
    stop_button.add_css_class("stop-button");

    content.append(&recording_label);
    content.append(&status_label);
    content.append(&stop_button);

    window.set_child(Some(&content));

    // Start recording immediately
    recorder
        .borrow_mut()
        .start()
        .expect("Failed to start recording");

    let recorder_for_button = Rc::clone(&recorder);
    let transcriber_rx_for_button = Rc::clone(&transcriber_rx);
    let recording_label_clone = recording_label.clone();
    let status_label_clone = status_label.clone();
    let stop_button_clone = stop_button.clone();
    let window_clone = window.clone();

    let stop_recording = Rc::new(RefCell::new(false));
    let stop_recording_for_button = Rc::clone(&stop_recording);

    stop_button.connect_clicked(move |_| {
        if *stop_recording_for_button.borrow() {
            return;
        }
        *stop_recording_for_button.borrow_mut() = true;

        recording_label_clone.set_text("Transcribing...");
        status_label_clone.set_text("Please wait...");
        stop_button_clone.set_sensitive(false);

        let samples = recorder_for_button.borrow_mut().stop();

        // Take the receiver - can only be used once
        let transcriber_rx = transcriber_rx_for_button.borrow_mut().take();

        // Create channel for receiving result from thread
        let (tx, rx) = mpsc::channel::<Result<String, String>>();

        thread::spawn(move || {
            let result = (|| {
                // Wait for transcriber to finish loading (blocks if not ready)
                let transcriber_rx = transcriber_rx.ok_or("Transcriber receiver already used")?;
                let transcriber = transcriber_rx.recv().map_err(|e| e.to_string())??;
                transcriber.transcribe(&samples).map_err(|e| e.to_string())
            })();
            let _ = tx.send(result);
        });

        // Poll for result on main thread
        let window_for_poll = window_clone.clone();
        let rx = Rc::new(RefCell::new(Some(rx)));

        glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            let rx_opt = rx.borrow_mut().take();
            if let Some(receiver) = rx_opt {
                match receiver.try_recv() {
                    Ok(result) => {
                        match result {
                            Ok(text) => {
                                if !text.is_empty() {
                                    // Hide window first so focus returns to previous app
                                    window_for_poll.set_visible(false);
                                    // Brief delay for focus to switch
                                    glib::timeout_add_local_once(
                                        std::time::Duration::from_millis(150),
                                        move || {
                                            if let Err(e) = output::type_text(&text) {
                                                eprintln!("Failed to type text: {}", e);
                                            }
                                            std::process::exit(0);
                                        },
                                    );
                                } else {
                                    eprintln!("No speech detected");
                                    window_for_poll.close();
                                }
                            }
                            Err(e) => {
                                eprintln!("Transcription error: {}", e);
                                window_for_poll.close();
                            }
                        }
                        return glib::ControlFlow::Break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        *rx.borrow_mut() = Some(receiver);
                        return glib::ControlFlow::Continue;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        eprintln!("Transcription thread crashed");
                        window_for_poll.close();
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Break
        });
    });

    let controller = gtk4::EventControllerKey::new();
    let stop_button_for_key = stop_button.clone();
    let window_for_key = window.clone();
    controller.connect_key_pressed(move |_, key, _, modifier| {
        if key == gtk4::gdk::Key::y && modifier.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
            stop_button_for_key.emit_clicked();
            glib::Propagation::Stop
        } else if key == gtk4::gdk::Key::Escape {
            // Cancel without transcribing
            window_for_key.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(controller);

    window.present();
}

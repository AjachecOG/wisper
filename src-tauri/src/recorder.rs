use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

use crate::audio::AudioRecorder;
use crate::cleanup::cleanup_text;
use crate::history::{add_history_entry, load_history};
use crate::paste::output_text;
use crate::settings::Settings;
use crate::transcribe_groq;
use crate::transcribe_local;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum RecordingState {
    Ready,
    Recording,
    Transcribing,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct TranscriptionResult {
    pub text: String,
    #[serde(rename = "engineUsed")]
    pub engine_used: String,
    #[serde(rename = "languageMode")]
    pub language_mode: String,
}

fn update_overlay(app: &AppHandle, state: &RecordingState) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let class = match state {
            RecordingState::Ready => "mic",
            RecordingState::Recording => "mic recording",
            RecordingState::Transcribing => "mic transcribing",
        };
        let js = format!("document.getElementById('mic').className = '{}';", class);
        let _ = overlay.eval(&js);
    }
}

pub struct Recorder {
    state: Arc<Mutex<RecordingState>>,
    audio_recorder: Arc<Mutex<AudioRecorder>>,
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(RecordingState::Ready)),
            audio_recorder: Arc::new(Mutex::new(AudioRecorder::new())),
        }
    }

    pub fn get_state(&self) -> RecordingState {
        self.state.lock().unwrap().clone()
    }

    pub fn start_recording(&self, app: &AppHandle, mic_name: &str) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        if *state != RecordingState::Ready {
            return Err("Already recording or transcribing".to_string());
        }

        let mut recorder = self.audio_recorder.lock().unwrap();
        recorder.start(mic_name)?;

        *state = RecordingState::Recording;
        let _ = app.emit("recording-state", RecordingState::Recording);
        update_overlay(app, &RecordingState::Recording);
        Ok(())
    }

    pub async fn stop_and_transcribe(
        &self,
        app: &AppHandle,
        settings: &Settings,
        app_dir: &PathBuf,
    ) -> Result<TranscriptionResult, String> {
        {
            let mut state = self.state.lock().unwrap();
            if *state != RecordingState::Recording {
                return Err("Not currently recording".to_string());
            }
            *state = RecordingState::Transcribing;
            let _ = app.emit("recording-state", RecordingState::Transcribing);
            update_overlay(app, &RecordingState::Transcribing);
        }

        let temp_path = app_dir.join("temp_recording.wav");
        let result = async {
            {
                let mut recorder = self.audio_recorder.lock().unwrap();
                recorder.stop_and_save(&temp_path)?;
            }

            let (engine_used, raw_text) = transcribe_audio(app, settings, app_dir, &temp_path).await?;
            let cleaned = cleanup_text(&raw_text);

            if !cleaned.is_empty() {
                output_text(&cleaned, &settings.output_mode)?;

                if settings.history_enabled {
                    add_history_entry(app_dir, &cleaned, &engine_used, &settings.language_mode)?;
                    let _ = app.emit("history-updated", load_history(app_dir));
                }
            }

            Ok(TranscriptionResult {
                text: cleaned,
                engine_used,
                language_mode: settings.language_mode.clone(),
            })
        }
        .await;

        let _ = std::fs::remove_file(&temp_path);

        {
            let mut state = self.state.lock().unwrap();
            *state = RecordingState::Ready;
            let _ = app.emit("recording-state", RecordingState::Ready);
            update_overlay(app, &RecordingState::Ready);
        }

        result
    }
}

async fn transcribe_audio(
    app: &AppHandle,
    settings: &Settings,
    app_dir: &PathBuf,
    temp_path: &PathBuf,
) -> Result<(String, String), String> {
    match settings.engine.as_str() {
        "local" => {
            let model_path = app_dir.join(transcribe_local::model_filename(&settings.whisper_model));
            match transcribe_local::transcribe_local(
                app,
                &model_path,
                temp_path,
                &settings.language_mode,
            )
            .await
            {
                Ok(text) => Ok(("local".to_string(), text)),
                Err(local_error)
                    if settings.cloud_fallback_enabled && !settings.groq_api_key.trim().is_empty() =>
                {
                    match transcribe_groq::transcribe_groq(
                        &settings.groq_api_key,
                        temp_path,
                        &settings.language_mode,
                    )
                    .await
                    {
                        Ok(text) => Ok(("cloud-fallback".to_string(), text)),
                        Err(cloud_error) => Err(format!(
                            "Local transcription failed: {local_error}. Cloud fallback failed: {cloud_error}"
                        )),
                    }
                }
                Err(local_error) => Err(local_error),
            }
        }
        "cloud" => Ok((
            "cloud".to_string(),
            transcribe_groq::transcribe_groq(
                &settings.groq_api_key,
                temp_path,
                &settings.language_mode,
            )
            .await?,
        )),
        _ => Err(format!("Unknown engine: {}", settings.engine)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_is_ready() {
        let recorder = Recorder::new();
        assert_eq!(recorder.get_state(), RecordingState::Ready);
    }
}

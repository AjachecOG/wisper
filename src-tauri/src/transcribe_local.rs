use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

pub async fn transcribe_local(
    app: &AppHandle,
    model_path: &PathBuf,
    audio_path: &PathBuf,
    language_mode: &str,
) -> Result<String, String> {
    if !model_path.exists() {
        return Err("Whisper model not found. Please download a model first.".to_string());
    }

    println!("[Wispr] Running whisper.cpp sidecar with model {:?}", model_path);

    let output = app
        .shell()
        .sidecar("whisper-cpp")
        .map_err(|e| format!("Failed to create sidecar command: {}", e))?
        .args(whisper_args(model_path, audio_path, language_mode))
        .output()
        .await
        .map_err(|e| format!("Failed to run whisper.cpp: {}", e))?;

    if output.status.code() != Some(0) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("whisper.cpp failed: {}", stderr));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    println!("[Wispr] Whisper output: {}", text);
    Ok(text)
}

pub fn whisper_language(language_mode: &str) -> &'static str {
    match language_mode {
        "pl" => "pl",
        "en" => "en",
        _ => "auto",
    }
}

pub fn whisper_args(
    model_path: &PathBuf,
    audio_path: &PathBuf,
    language_mode: &str,
) -> Vec<String> {
    vec![
        "-m".to_string(),
        model_path.to_string_lossy().into_owned(),
        "-f".to_string(),
        audio_path.to_string_lossy().into_owned(),
        "--no-timestamps".to_string(),
        "-l".to_string(),
        whisper_language(language_mode).to_string(),
    ]
}

pub fn model_filename(model_size: &str) -> String {
    format!("ggml-{}.bin", model_size)
}

pub fn model_download_url(model_size: &str) -> String {
    format!(
        "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{}.bin",
        model_size
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_filename() {
        assert_eq!(model_filename("small"), "ggml-small.bin");
        assert_eq!(model_filename("medium"), "ggml-medium.bin");
    }

    #[test]
    fn test_model_download_url() {
        assert_eq!(
            model_download_url("small"),
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin"
        );
    }

    #[test]
    fn test_whisper_language_routing() {
        assert_eq!(whisper_language("pl"), "pl");
        assert_eq!(whisper_language("en"), "en");
        assert_eq!(whisper_language("auto"), "auto");
        assert_eq!(whisper_language("unknown"), "auto");
    }
}

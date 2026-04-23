use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub microphone: String,
    pub engine: String,
    #[serde(rename = "whisperModel")]
    pub whisper_model: String,
    #[serde(rename = "groqApiKey")]
    pub groq_api_key: String,
    #[serde(rename = "recordingMode")]
    pub recording_mode: String,
    #[serde(rename = "languageMode")]
    pub language_mode: String,
    #[serde(rename = "outputMode")]
    pub output_mode: String,
    #[serde(rename = "historyEnabled")]
    pub history_enabled: bool,
    #[serde(rename = "cloudFallbackEnabled")]
    pub cloud_fallback_enabled: bool,
    #[serde(rename = "onboardingCompleted")]
    pub onboarding_completed: bool,
    pub hotkey: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            microphone: "default".to_string(),
            engine: "local".to_string(),
            whisper_model: "small".to_string(),
            groq_api_key: String::new(),
            recording_mode: "toggle".to_string(),
            language_mode: "auto".to_string(),
            output_mode: "paste".to_string(),
            history_enabled: true,
            cloud_fallback_enabled: false,
            onboarding_completed: false,
            hotkey: "CmdOrCtrl+Shift+Space".to_string(),
        }
    }
}

impl Settings {
    pub fn config_path(app_dir: &PathBuf) -> PathBuf {
        app_dir.join("config.json")
    }

    pub fn load(app_dir: &PathBuf) -> Self {
        let path = Self::config_path(app_dir);
        match fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, app_dir: &PathBuf) -> Result<(), String> {
        let path = Self::config_path(app_dir);
        fs::create_dir_all(app_dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env::temp_dir;

    #[test]
    fn test_default_settings() {
        let settings = Settings::default();
        assert_eq!(settings.microphone, "default");
        assert_eq!(settings.engine, "local");
        assert_eq!(settings.whisper_model, "small");
        assert_eq!(settings.groq_api_key, "");
        assert_eq!(settings.recording_mode, "toggle");
        assert_eq!(settings.language_mode, "auto");
        assert_eq!(settings.output_mode, "paste");
        assert!(settings.history_enabled);
        assert!(!settings.cloud_fallback_enabled);
        assert!(!settings.onboarding_completed);
        assert_eq!(settings.hotkey, "CmdOrCtrl+Shift+Space");
    }

    #[test]
    fn test_save_and_load() {
        let dir = temp_dir().join("typr_test_settings");
        let _ = fs::remove_dir_all(&dir);

        let mut settings = Settings::default();
        settings.engine = "cloud".to_string();
        settings.groq_api_key = "test-key-123".to_string();
        settings.language_mode = "pl".to_string();
        settings.onboarding_completed = true;

        settings.save(&dir).unwrap();
        let loaded = Settings::load(&dir);

        assert_eq!(loaded.engine, "cloud");
        assert_eq!(loaded.groq_api_key, "test-key-123");
        assert_eq!(loaded.language_mode, "pl");
        assert!(loaded.onboarding_completed);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_missing_file_returns_default() {
        let dir = temp_dir().join("typr_test_missing");
        let _ = fs::remove_dir_all(&dir);
        let settings = Settings::load(&dir);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn test_load_corrupt_json_returns_default() {
        let dir = temp_dir().join("typr_test_corrupt");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), "not json").unwrap();

        let settings = Settings::load(&dir);
        assert_eq!(settings, Settings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_old_schema_migrates_new_fields() {
        let dir = temp_dir().join("typr_test_migration");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("config.json"),
            r#"{
                "microphone": "default",
                "engine": "local",
                "whisperModel": "small",
                "groqApiKey": "",
                "recordingMode": "toggle",
                "hotkey": "Ctrl+Shift+Space"
            }"#,
        )
        .unwrap();

        let settings = Settings::load(&dir);

        assert_eq!(settings.language_mode, "auto");
        assert_eq!(settings.output_mode, "paste");
        assert!(settings.history_enabled);
        assert!(!settings.cloud_fallback_enabled);
        assert!(!settings.onboarding_completed);

        let _ = fs::remove_dir_all(&dir);
    }
}

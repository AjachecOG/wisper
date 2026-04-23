use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HistoryEntry {
    pub id: String,
    pub text: String,
    pub engine: String,
    #[serde(rename = "languageMode")]
    pub language_mode: String,
    #[serde(rename = "createdAt")]
    pub created_at: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct HistoryFile {
    entries: Vec<HistoryEntry>,
}

impl HistoryFile {
    fn load(path: &PathBuf) -> Self {
        match fs::read_to_string(path) {
            Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    fn save(&self, path: &PathBuf) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }
}

pub fn history_path(app_dir: &PathBuf) -> PathBuf {
    app_dir.join("history.json")
}

pub fn load_history(app_dir: &PathBuf) -> Vec<HistoryEntry> {
    HistoryFile::load(&history_path(app_dir)).entries
}

pub fn add_history_entry(
    app_dir: &PathBuf,
    text: &str,
    engine: &str,
    language_mode: &str,
) -> Result<HistoryEntry, String> {
    let mut history = HistoryFile::load(&history_path(app_dir));
    let created_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis() as u64;

    let entry = HistoryEntry {
        id: format!("entry-{created_at}"),
        text: text.to_string(),
        engine: engine.to_string(),
        language_mode: language_mode.to_string(),
        created_at,
    };

    history.entries.insert(0, entry.clone());
    history.save(&history_path(app_dir))?;
    Ok(entry)
}

pub fn clear_history(app_dir: &PathBuf) -> Result<(), String> {
    HistoryFile::default().save(&history_path(app_dir))
}

pub fn find_history_entry(app_dir: &PathBuf, entry_id: &str) -> Result<HistoryEntry, String> {
    load_history(app_dir)
        .into_iter()
        .find(|entry| entry.id == entry_id)
        .ok_or_else(|| format!("History entry '{entry_id}' not found"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env::temp_dir;

    #[test]
    fn test_add_and_load_history() {
        let dir = temp_dir().join("wispr_test_history");
        let _ = fs::remove_dir_all(&dir);

        let entry = add_history_entry(&dir, "hello world", "local", "en").unwrap();
        let entries = load_history(&dir);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0], entry);
        assert_eq!(entries[0].text, "hello world");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_clear_history() {
        let dir = temp_dir().join("wispr_test_history_clear");
        let _ = fs::remove_dir_all(&dir);

        add_history_entry(&dir, "one", "local", "en").unwrap();
        clear_history(&dir).unwrap();

        assert!(load_history(&dir).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_find_history_entry() {
        let dir = temp_dir().join("wispr_test_history_find");
        let _ = fs::remove_dir_all(&dir);

        let entry = add_history_entry(&dir, "one", "local", "pl").unwrap();
        let found = find_history_entry(&dir, &entry.id).unwrap();

        assert_eq!(found, entry);

        let _ = fs::remove_dir_all(&dir);
    }
}

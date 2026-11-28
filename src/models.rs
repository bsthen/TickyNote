//! Data model and on-disk persistence for the sticky to-do app.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

const APP_DIR: &str = "TickyNote";
const FILE_NAME: &str = "tasks.json";

/// A single to-do item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub text: String,
    pub done: bool,
    pub created_at: DateTime<Local>,
    #[serde(default)]
    pub completed_at: Option<DateTime<Local>>,
}

/// Everything that is persisted to `tasks.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default = "default_true")]
    pub dark_mode: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default = "default_next_id")]
    pub next_id: u64,
}

fn default_true() -> bool {
    true
}

fn default_next_id() -> u64 {
    1
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            dark_mode: true,
            pinned: false,
            next_id: 1,
        }
    }
}

/// Removes characters that render as empty boxes in egui (variation selectors)
/// and trims surrounding whitespace.
pub fn sanitize_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| *c != '\u{FE0F}' && *c != '\u{FE0E}' && *c != '\u{200D}' && !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

impl AppState {
    /// Location of the JSON file inside the OS standard config directory.
    pub fn data_path() -> PathBuf {
        let base = dirs::config_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        base.join(APP_DIR).join(FILE_NAME)
    }

    /// Loads the state from disk. A missing file yields defaults; a corrupt file
    /// is moved aside to `tasks.json.bak` so no data is silently destroyed.
    pub fn load() -> Self {
        Self::load_from(&Self::data_path())
    }

    pub fn load_from(path: &PathBuf) -> Self {
        let Ok(bytes) = fs::read(path) else {
            return Self::default();
        };
        match serde_json::from_slice::<AppState>(&bytes) {
            Ok(mut state) => {
                let max_id = state.tasks.iter().map(|t| t.id).max().unwrap_or(0);
                if state.next_id <= max_id {
                    state.next_id = max_id + 1;
                }
                state
            }
            Err(err) => {
                eprintln!("tickynote: could not parse {}: {err}", path.display());
                let _ = fs::rename(path, path.with_extension("json.bak"));
                Self::default()
            }
        }
    }

    /// Saves the state atomically (write to a temp file, then rename).
    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::data_path())
    }

    pub fn save_to(&self, path: &PathBuf) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)
    }

    /// Adds a task. Returns `false` if the text is empty after sanitising.
    pub fn add_task(&mut self, text: &str) -> bool {
        let text = sanitize_text(text);
        if text.is_empty() {
            return false;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.tasks.push(Task {
            id,
            text,
            done: false,
            created_at: Local::now(),
            completed_at: None,
        });
        true
    }

    pub fn toggle(&mut self, id: u64) {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
            task.done = !task.done;
            task.completed_at = task.done.then(Local::now);
        }
    }

    pub fn delete(&mut self, id: u64) {
        self.tasks.retain(|t| t.id != id);
    }

    /// Replaces a task's text. Returns `false` if the new text is empty.
    pub fn edit(&mut self, id: u64, text: &str) -> bool {
        let text = sanitize_text(text);
        if text.is_empty() {
            return false;
        }
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
            task.text = text;
        }
        true
    }

    pub fn clear_completed(&mut self) {
        self.tasks.retain(|t| !t.done);
    }

    pub fn done_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.done).count()
    }

    pub fn active_count(&self) -> usize {
        self.tasks.len() - self.done_count()
    }

    pub fn added_today(&self) -> usize {
        let today = Local::now().date_naive();
        self.tasks
            .iter()
            .filter(|t| t.created_at.date_naive() == today)
            .count()
    }

    pub fn completed_today(&self) -> usize {
        let today = Local::now().date_naive();
        self.tasks
            .iter()
            .filter(|t| t.completed_at.is_some_and(|c| c.date_naive() == today))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_toggle_edit_delete() {
        let mut s = AppState::default();
        assert!(!s.add_task("   "));
        assert!(s.add_task("📌 write tests\u{FE0F}"));
        assert_eq!(s.tasks[0].text, "📌 write tests");
        let id = s.tasks[0].id;
        s.toggle(id);
        assert!(s.tasks[0].done && s.tasks[0].completed_at.is_some());
        assert_eq!(s.done_count(), 1);
        assert!(s.edit(id, "🚀 ship it"));
        assert!(!s.edit(id, " "));
        assert_eq!(s.tasks[0].text, "🚀 ship it");
        s.clear_completed();
        assert!(s.tasks.is_empty());
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("tickynote-test-{}", std::process::id()));
        let path = dir.join("tasks.json");
        let mut s = AppState::default();
        s.dark_mode = false;
        s.pinned = true;
        s.add_task("one");
        s.add_task("two");
        s.save_to(&path).unwrap();
        let loaded = AppState::load_from(&path);
        assert_eq!(loaded.tasks, s.tasks);
        assert!(!loaded.dark_mode && loaded.pinned);
        assert_eq!(loaded.next_id, 3);
        let _ = fs::remove_dir_all(dir);
    }
}

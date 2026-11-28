//! Data model and on-disk persistence for the sticky to-do app.

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

const APP_DIR: &str = "TickyNote";
const FILE_NAME: &str = "tasks.json";

/// Version shown in the UI (taken from `Cargo.toml`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Current on-disk schema. Files with a lower value are migrated on load.
const SCHEMA: u32 = 2;

/// Emoji offered by the picker. Every entry is a single code point (no ZWJ / variation
/// selector) so it renders with egui's bundled monochrome emoji font and system fallbacks.
pub const EMOJIS: [&str; 48] = [
    "📌", "🔥", "✅", "⚡", "💻", "🚀", "📅", "⚠", "🎯", "💡", "🛠", "📝", //
    "⭐", "❤", "🎉", "📞", "📧", "🛒", "🏠", "💰", "📚", "🎨", "🎵", "☕", //
    "🏃", "💪", "🧹", "🔧", "📦", "✈", "🔔", "🔒", "📊", "🌟", "🧠", "🎁", //
    "🐛", "📷", "🚗", "💊", "🍔", "🎮", "🌙", "☀", "🌧", "✂", "🔍", "⏰",
];

/// Workflow / priority status of a task. Each one has its own highlight colour in the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    #[default]
    Normal,
    Low,
    InProgress,
    Medium,
    High,
    Urgent,
    OnHold,
}

impl Status {
    pub const ALL: [Status; 7] = [
        Status::Normal,
        Status::Low,
        Status::InProgress,
        Status::Medium,
        Status::High,
        Status::Urgent,
        Status::OnHold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Status::Normal => "Normal",
            Status::Low => "Low",
            Status::InProgress => "In progress",
            Status::Medium => "Medium",
            Status::High => "High",
            Status::Urgent => "Urgent",
            Status::OnHold => "On hold",
        }
    }
}

/// A single to-do item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub text: String,
    pub done: bool,
    pub created_at: DateTime<Local>,
    #[serde(default)]
    pub completed_at: Option<DateTime<Local>>,
    /// Optional emoji tag shown before the text (empty = none).
    #[serde(default)]
    pub emoji: String,
    /// Priority / workflow status.
    #[serde(default)]
    pub status: Status,
    /// The day this task is planned for / due (`None` = no date).
    #[serde(default)]
    pub date: Option<NaiveDate>,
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
    /// On-disk schema version (0 for files written before v0.1.2).
    #[serde(default)]
    pub schema: u32,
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
            schema: SCHEMA,
        }
    }
}

/// True for characters in the common emoji / pictograph blocks.
fn is_emoji_char(c: char) -> bool {
    matches!(c as u32,
        0x2300..=0x23FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F300..=0x1FAFF)
}

/// Splits a leading emoji off `text` (`"📌 buy milk"` -> `("📌", "buy milk")`).
pub fn split_leading_emoji(text: &str) -> Option<(String, String)> {
    let first = text.chars().next().filter(|c| is_emoji_char(*c))?;
    let rest = text[first.len_utf8()..].trim_start().to_string();
    Some((first.to_string(), rest))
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

    /// Upgrades data written by older versions (v0.1.0 / v0.1.1):
    /// the emoji typed at the start of the text becomes the `emoji` field and every
    /// task gets the day it was created as its date.
    fn migrate(&mut self) {
        if self.schema >= SCHEMA {
            return;
        }
        for t in &mut self.tasks {
            if t.emoji.is_empty() {
                if let Some((emoji, rest)) = split_leading_emoji(&t.text) {
                    if !rest.is_empty() {
                        t.emoji = emoji;
                        t.text = rest;
                    }
                }
            }
            if t.date.is_none() {
                t.date = Some(t.created_at.date_naive());
            }
        }
        self.schema = SCHEMA;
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
                state.migrate();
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
    pub fn add_task(
        &mut self,
        text: &str,
        emoji: &str,
        status: Status,
        date: Option<NaiveDate>,
    ) -> bool {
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
            emoji: sanitize_text(emoji),
            status,
            date,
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

    /// Replaces a task's emoji, text, status and date in one go.
    /// Returns `false` (and changes nothing) if the new text is empty.
    pub fn update(
        &mut self,
        id: u64,
        emoji: &str,
        text: &str,
        status: Status,
        date: Option<NaiveDate>,
    ) -> bool {
        let text = sanitize_text(text);
        if text.is_empty() {
            return false;
        }
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
            task.emoji = sanitize_text(emoji);
            task.text = text;
            task.status = status;
            task.date = date;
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
    fn add_toggle_update_delete() {
        let mut s = AppState::default();
        let today = Local::now().date_naive();
        assert!(!s.add_task("   ", "", Status::Normal, None));
        assert!(s.add_task("write tests\u{FE0F}", "📌\u{FE0F}", Status::High, Some(today)));
        assert_eq!(s.tasks[0].text, "write tests");
        assert_eq!(s.tasks[0].emoji, "📌");
        assert_eq!(s.tasks[0].status, Status::High);
        assert_eq!(s.tasks[0].date, Some(today));
        let id = s.tasks[0].id;
        s.toggle(id);
        assert!(s.tasks[0].done && s.tasks[0].completed_at.is_some());
        assert_eq!(s.done_count(), 1);

        let tomorrow = today.succ_opt();
        assert!(s.update(id, "🚀", "ship it", Status::Urgent, tomorrow));
        assert!(!s.update(id, "🚀", " ", Status::Low, None));
        let t = &s.tasks[0];
        assert_eq!((t.emoji.as_str(), t.text.as_str()), ("🚀", "ship it"));
        assert_eq!((t.status, t.date), (Status::Urgent, tomorrow));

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
        s.add_task("one", "🔥", Status::Low, None);
        s.add_task("two", "", Status::OnHold, Some(Local::now().date_naive()));
        s.save_to(&path).unwrap();
        let loaded = AppState::load_from(&path);
        assert_eq!(loaded.tasks, s.tasks);
        assert!(!loaded.dark_mode && loaded.pinned);
        assert_eq!(loaded.next_id, 3);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn migrates_v0_1_0_file() {
        // Exactly what v0.1.0 / v0.1.1 wrote: no emoji / status / date / schema fields.
        let old = r#"{
            "tasks": [
              {"id": 1, "text": "📌 write docs", "done": false,
               "created_at": "2026-11-20T09:30:00+07:00", "completed_at": null},
              {"id": 2, "text": "plain task", "done": true,
               "created_at": "2026-11-21T10:00:00+07:00"}
            ],
            "dark_mode": false, "pinned": true, "next_id": 3
        }"#;
        let dir = std::env::temp_dir().join(format!("tickynote-mig-{}", std::process::id()));
        let path = dir.join("tasks.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, old).unwrap();

        let s = AppState::load_from(&path);
        assert_eq!(s.schema, SCHEMA);
        assert_eq!((s.tasks[0].emoji.as_str(), s.tasks[0].text.as_str()), ("📌", "write docs"));
        assert_eq!(s.tasks[1].emoji, "");
        assert_eq!(s.tasks[1].status, Status::Normal);
        assert_eq!(s.tasks[0].date, Some(s.tasks[0].created_at.date_naive()));
        assert!(s.tasks[1].done && s.pinned && !s.dark_mode);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn splits_leading_emoji() {
        assert_eq!(
            split_leading_emoji("🔥 hot"),
            Some(("🔥".to_string(), "hot".to_string()))
        );
        assert_eq!(split_leading_emoji("hello"), None);
        assert!(EMOJIS.iter().all(|e| e.chars().count() == 1));
    }
}

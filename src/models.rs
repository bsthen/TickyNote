//! Data model and on-disk persistence for the sticky to-do app.

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const APP_DIR: &str = "TickyNote";
const FILE_NAME: &str = "tasks.json";

/// Maximum allowed size when importing a `tasks.json` file (10 MB).
const MAX_IMPORT_BYTES: u64 = 10 * 1024 * 1024;

/// Version shown in the UI (taken from `Cargo.toml`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Current on-disk schema. Files with a lower value are migrated on load.
const SCHEMA: u32 = 3;

static UID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Generates a globally unique task identifier (24-char hex) without external crates.
pub fn generate_uid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = UID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id() as u64;

    let mut x = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ pid.rotate_left(16);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;

    format!("{:016x}{:08x}", x, seq as u32)
}

/// Deterministic fallback UID for legacy tasks created before v0.1.5 so re-importing
/// older exports still deduplicates accurately.
fn legacy_uid(created_at: DateTime<Local>, text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let ts = created_at.to_rfc3339();
    for b in ts.as_bytes().iter().chain(b":").chain(text.as_bytes()) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("legacy-{:016x}", h)
}

fn default_epoch() -> DateTime<Local> {
    DateTime::<Local>::from(UNIX_EPOCH)
}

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
    /// Globally unique task identifier preserved across JSON exports and imports.
    #[serde(default)]
    pub uid: String,
    pub text: String,
    pub done: bool,
    pub created_at: DateTime<Local>,
    /// Timestamp of the last modification (text, status, date, or completion state).
    #[serde(default = "default_epoch")]
    pub updated_at: DateTime<Local>,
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

impl Task {
    /// True when the task is scheduled for a future day (`date > today`).
    /// Tasks with `No date`, `Today`, `Yesterday`, or overdue dates return `false`.
    pub fn is_future(&self, today: NaiveDate) -> bool {
        self.date.is_some_and(|d| d > today)
    }

    /// Date bucket used for grouping into date tabs (due `date`, or `created_at` date when unset).
    pub fn effective_date(&self) -> NaiveDate {
        self.date.unwrap_or_else(|| self.created_at.date_naive())
    }
}

/// Summary returned after smart-merging imported tasks into existing tasks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

/// Strict schema used when validating an external `tasks.json` during import.
#[derive(Deserialize)]
struct ImportedFile {
    tasks: Vec<ImportedTask>,
    #[serde(default)]
    schema: u32,
}

#[derive(Deserialize)]
struct ImportedTask {
    #[serde(default)]
    uid: String,
    text: String,
    done: bool,
    created_at: DateTime<Local>,
    #[serde(default)]
    updated_at: Option<DateTime<Local>>,
    #[serde(default)]
    completed_at: Option<DateTime<Local>>,
    #[serde(default)]
    emoji: String,
    #[serde(default)]
    status: Status,
    #[serde(default)]
    date: Option<NaiveDate>,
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
    /// Saved reporter name printed on exported KPI PDF reports.
    #[serde(default)]
    pub report_name: String,
    /// Saved reporter role / position printed on exported KPI PDF reports.
    #[serde(default)]
    pub report_role: String,
    /// Saved reporter department / team printed on exported KPI PDF reports.
    #[serde(default)]
    pub report_team: String,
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
            report_name: String::new(),
            report_role: String::new(),
            report_team: String::new(),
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

    /// Upgrades data written by older versions:
    /// - v0.1.0 / v0.1.1: extracts leading emoji into `emoji` and backfills `date`.
    /// - < v0.1.5: assigns deterministic `uid` and backfills `updated_at`.
    fn migrate(&mut self) {
        if self.schema >= SCHEMA {
            for t in &mut self.tasks {
                if t.uid.trim().is_empty() {
                    t.uid = legacy_uid(t.created_at, &t.text);
                }
            }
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
            if t.uid.trim().is_empty() {
                t.uid = legacy_uid(t.created_at, &t.text);
            }
            if t.updated_at.timestamp() == 0 {
                t.updated_at = t.completed_at.unwrap_or(t.created_at);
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

    /// Exports the current state to a user-selected `tasks.json` destination.
    pub fn export_to(&self, path: &std::path::Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize tasks: {e}"))?;
        fs::write(path, json).map_err(|e| format!("Failed to write file: {e}"))
    }

    /// Reads and strictly validates an external `tasks.json` file before importing.
    /// Prevents crashes or data corruption from malformed or unrelated JSON files.
    pub fn load_import_file(path: &std::path::Path) -> Result<Vec<Task>, String> {
        let meta = fs::metadata(path).map_err(|e| format!("Cannot read file: {e}"))?;
        if !meta.is_file() {
            return Err("Selected path is not a regular file.".to_string());
        }
        if meta.len() > MAX_IMPORT_BYTES {
            return Err("File is too large (maximum 10 MB).".to_string());
        }
        let bytes = fs::read(path).map_err(|e| format!("Cannot read file: {e}"))?;
        Self::parse_import_bytes(&bytes)
    }

    /// Validates raw JSON bytes against the TickyNote `tasks.json` schema.
    pub fn parse_import_bytes(bytes: &[u8]) -> Result<Vec<Task>, String> {
        if bytes.len() as u64 > MAX_IMPORT_BYTES {
            return Err("File is too large (maximum 10 MB).".to_string());
        }
        let parsed: ImportedFile = serde_json::from_slice(bytes)
            .map_err(|_| "Invalid tasks.json format or structure.".to_string())?;

        if parsed.tasks.is_empty() {
            return Err("The selected tasks.json file contains no tasks.".to_string());
        }

        let mut tasks = Vec::with_capacity(parsed.tasks.len());
        for (idx, item) in parsed.tasks.into_iter().enumerate() {
            let mut text = sanitize_text(&item.text);
            if text.is_empty() {
                return Err(format!("Task #{} has empty text.", idx + 1));
            }
            let mut emoji = sanitize_text(&item.emoji);
            let mut date = item.date;

            if parsed.schema < 2 {
                if emoji.is_empty() {
                    if let Some((lead, rest)) = split_leading_emoji(&text) {
                        if !rest.is_empty() {
                            emoji = lead;
                            text = rest;
                        }
                    }
                }
                if date.is_none() {
                    date = Some(item.created_at.date_naive());
                }
            }

            let uid = {
                let trimmed = item.uid.trim();
                if trimmed.is_empty() {
                    legacy_uid(item.created_at, &text)
                } else {
                    trimmed.to_string()
                }
            };

            let completed_at = if item.done {
                item.completed_at.or(Some(item.created_at))
            } else {
                None
            };

            let updated_at = item
                .updated_at
                .filter(|dt| dt.timestamp() != 0)
                .unwrap_or_else(|| completed_at.unwrap_or(item.created_at));

            tasks.push(Task {
                id: (idx as u64) + 1,
                uid,
                text,
                done: item.done,
                created_at: item.created_at,
                updated_at,
                completed_at,
                emoji,
                status: item.status,
                date,
            });
        }

        Ok(tasks)
    }

    /// Smart-merges imported tasks with existing tasks using each task's unique `uid`:
    /// - New `uid`: appended with a fresh local `id`.
    /// - Existing `uid` (no duplicate created):
    ///   - If local is not done and imported is done -> marks local done ("Done Wins").
    ///   - If imported `updated_at` is newer -> syncs updated text, emoji, status, and date.
    ///   - Otherwise -> skipped unchanged.
    pub fn merge_tasks(&mut self, imported: Vec<Task>) -> MergeReport {
        let mut report = MergeReport::default();

        for mut inc in imported {
            if let Some(existing) = self.tasks.iter_mut().find(|t| t.uid == inc.uid) {
                let mut changed = false;

                if !existing.done && inc.done {
                    existing.done = true;
                    existing.completed_at = inc.completed_at.or(Some(inc.updated_at));
                    if inc.updated_at > existing.updated_at {
                        existing.updated_at = inc.updated_at;
                    }
                    changed = true;
                }

                if inc.updated_at > existing.updated_at {
                    if existing.text != inc.text
                        || existing.emoji != inc.emoji
                        || existing.status != inc.status
                        || existing.date != inc.date
                    {
                        existing.text = inc.text;
                        existing.emoji = inc.emoji;
                        existing.status = inc.status;
                        existing.date = inc.date;
                        changed = true;
                    }
                    existing.updated_at = inc.updated_at;
                }

                if changed {
                    report.updated += 1;
                } else {
                    report.skipped += 1;
                }
            } else {
                inc.id = self.next_id;
                self.next_id += 1;
                self.tasks.push(inc);
                report.added += 1;
            }
        }

        self.schema = SCHEMA;
        report
    }

    /// Deletes all existing tasks and replaces them with the imported tasks.
    pub fn replace_tasks(&mut self, imported: Vec<Task>) -> usize {
        let count = imported.len();
        self.tasks.clear();
        self.next_id = 1;
        for mut task in imported {
            task.id = self.next_id;
            self.next_id += 1;
            self.tasks.push(task);
        }
        self.schema = SCHEMA;
        count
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
        let now = Local::now();
        self.tasks.push(Task {
            id,
            uid: generate_uid(),
            text,
            done: false,
            created_at: now,
            updated_at: now,
            completed_at: None,
            emoji: sanitize_text(emoji),
            status,
            date,
        });
        true
    }

    /// Toggles a task's completion status. Future-dated tasks (`date > today`) cannot
    /// be marked done until their date is updated to Today or earlier.
    pub fn toggle(&mut self, id: u64) -> bool {
        let today = Local::now().date_naive();
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
            if !task.done && task.is_future(today) {
                return false;
            }
            let now = Local::now();
            task.done = !task.done;
            task.completed_at = task.done.then_some(now);
            task.updated_at = now;
            return true;
        }
        false
    }

    pub fn delete(&mut self, id: u64) {
        self.tasks.retain(|t| t.id != id);
    }

    /// Moves the task at `from_idx` into insertion slot `to_slot` (`0..=tasks.len()`).
    /// Returns `true` when the order actually changed.
    pub fn move_task(&mut self, from_idx: usize, to_slot: usize) -> bool {
        let len = self.tasks.len();
        if from_idx >= len || to_slot > len {
            return false;
        }
        let insert_idx = if to_slot > from_idx { to_slot - 1 } else { to_slot };
        if insert_idx == from_idx {
            return false;
        }
        let item = self.tasks.remove(from_idx);
        let insert_idx = insert_idx.min(self.tasks.len());
        self.tasks.insert(insert_idx, item);
        true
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
            task.updated_at = Local::now();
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
        assert!(!s.tasks[0].uid.is_empty());
        let id = s.tasks[0].id;
        assert!(s.toggle(id));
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
    fn blocks_marking_future_task_done_until_date_updated() {
        let mut s = AppState::default();
        let today = Local::now().date_naive();
        let tomorrow = today.succ_opt().unwrap();
        let yesterday = today.pred_opt().unwrap();

        s.add_task("Future plan", "📅", Status::Normal, Some(tomorrow));
        s.add_task("Today work", "🔥", Status::High, Some(today));
        s.add_task("Overdue work", "⚠", Status::Urgent, Some(yesterday));
        s.add_task("Anytime note", "📝", Status::Normal, None);

        let future_id = s.tasks[0].id;
        let today_id = s.tasks[1].id;
        let overdue_id = s.tasks[2].id;
        let nodate_id = s.tasks[3].id;

        assert!(s.tasks[0].is_future(today));
        assert!(!s.toggle(future_id));
        assert!(!s.tasks[0].done);

        assert!(s.toggle(today_id));
        assert!(s.toggle(overdue_id));
        assert!(s.toggle(nodate_id));
        assert_eq!(s.done_count(), 3);

        assert!(s.update(future_id, "📅", "Future plan", Status::Normal, Some(today)));
        assert!(!s.tasks[0].is_future(today));
        assert!(s.toggle(future_id));
        assert!(s.tasks[0].done);
    }

    #[test]
    fn reorders_tasks() {
        let mut s = AppState::default();
        s.add_task("A", "", Status::Normal, None);
        s.add_task("B", "", Status::Normal, None);
        s.add_task("C", "", Status::Normal, None);

        assert!(!s.move_task(0, 0));
        assert!(!s.move_task(0, 1));
        assert!(!s.move_task(2, 2));
        assert!(!s.move_task(2, 3));

        assert!(s.move_task(0, 3));
        let order: Vec<&str> = s.tasks.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(order, vec!["B", "C", "A"]);

        assert!(s.move_task(2, 0));
        let order: Vec<&str> = s.tasks.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(order, vec!["A", "B", "C"]);

        assert!(s.move_task(2, 1));
        let order: Vec<&str> = s.tasks.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(order, vec!["A", "C", "B"]);
    }

    #[test]
    fn smart_merge_deduplicates_and_syncs_done_state() {
        assert!(AppState::parse_import_bytes(b"not json").is_err());
        assert!(AppState::parse_import_bytes(br#"{"hello": "world"}"#).is_err());
        assert!(AppState::parse_import_bytes(br#"{"tasks": []}"#).is_err());

        let mut pc_a = AppState::default();
        pc_a.add_task("Task 1 - unchanged", "📌", Status::Normal, None);
        pc_a.add_task("Task 2 - completed on B", "💻", Status::High, None);
        pc_a.add_task("Task 3 - already done on A", "✅", Status::Low, None);
        let id3 = pc_a.tasks[2].id;
        pc_a.toggle(id3);

        let export_a = serde_json::to_vec(&pc_a).unwrap();
        let mut pc_b = AppState::default();
        pc_b.replace_tasks(AppState::parse_import_bytes(&export_a).unwrap());

        let id2_b = pc_b.tasks[1].id;
        pc_b.toggle(id2_b);
        pc_b.tasks[2].done = false;
        pc_b.tasks[2].completed_at = None;
        pc_b.add_task("Task 4 - new from B", "🚀", Status::Urgent, None);

        let export_b = serde_json::to_vec(&pc_b).unwrap();
        let incoming = AppState::parse_import_bytes(&export_b).unwrap();
        let report = pc_a.merge_tasks(incoming);

        assert_eq!(
            report,
            MergeReport {
                added: 1,
                updated: 1,
                skipped: 2,
            }
        );
        assert_eq!(pc_a.tasks.len(), 4);
        assert!(!pc_a.tasks[0].done);
        assert!(pc_a.tasks[1].done);
        assert!(pc_a.tasks[2].done);
        assert_eq!(pc_a.tasks[3].text, "Task 4 - new from B");
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("tickynote-test-{}", std::process::id()));
        let path = dir.join("tasks.json");
        let mut s = AppState::default();
        s.dark_mode = false;
        s.pinned = true;
        s.report_name = "BAN Sothen".to_string();
        s.report_role = "DevOps Engineer".to_string();
        s.report_team = "Platform".to_string();
        s.add_task("one", "🔥", Status::Low, None);
        s.add_task("two", "", Status::OnHold, Some(Local::now().date_naive()));
        s.save_to(&path).unwrap();
        let loaded = AppState::load_from(&path);
        assert_eq!(loaded.tasks, s.tasks);
        assert_eq!(loaded.report_name, "BAN Sothen");
        assert_eq!(loaded.report_role, "DevOps Engineer");
        assert_eq!(loaded.report_team, "Platform");
        assert!(!loaded.dark_mode && loaded.pinned);
        assert_eq!(loaded.next_id, 3);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn migrates_v0_1_0_file() {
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
        assert!(!s.tasks[0].uid.is_empty());
        assert!(!s.tasks[1].uid.is_empty());
        assert_ne!(s.tasks[0].uid, s.tasks[1].uid);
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
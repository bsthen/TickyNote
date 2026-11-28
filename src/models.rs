//! Data model, on-disk persistence, smart JSON merge, and shared logo decoding.

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const APP_DIR: &str = "TickyNote";
const FILE_NAME: &str = "tasks.json";
const MAX_IMPORT_BYTES: u64 = 10 * 1024 * 1024;
const SCHEMA: u32 = 3;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const EMOJIS: [&str; 48] = [
    "📌", "🔥", "✅", "⚡", "💻", "🚀", "📅", "⚠", "🎯", "💡", "🛠", "📝", //
    "⭐", "❤", "🎉", "📞", "📧", "🛒", "🏠", "💰", "📚", "🎨", "🎵", "☕", //
    "🏃", "💪", "🧹", "🔧", "📦", "✈", "🔔", "🔒", "📊", "🌟", "🧠", "🎁", //
    "🐛", "📷", "🚗", "💊", "🍔", "🎮", "🌙", "☀", "🌧", "✂", "🔍", "⏰",
];

/// Decodes `assets/logo.png` and resizes it to `size`×`size` RGBA.
pub fn logo_rgba(size: u32) -> Option<Vec<u8>> {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/logo.png"),
        image::ImageFormat::Png,
    )
    .ok()?;
    let img = image::imageops::resize(
        &img.to_rgba8(),
        size,
        size,
        image::imageops::FilterType::Lanczos3,
    );
    Some(img.into_raw())
}

static UID_COUNTER: AtomicU64 = AtomicU64::new(1);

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    #[serde(default)]
    pub uid: String,
    pub text: String,
    pub done: bool,
    pub created_at: DateTime<Local>,
    #[serde(default = "default_epoch")]
    pub updated_at: DateTime<Local>,
    #[serde(default)]
    pub completed_at: Option<DateTime<Local>>,
    #[serde(default)]
    pub emoji: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default)]
    pub date: Option<NaiveDate>,
}

impl Task {
    pub fn is_future(&self, today: NaiveDate) -> bool {
        self.date.is_some_and(|d| d > today)
    }

    pub fn effective_date(&self) -> NaiveDate {
        self.date.unwrap_or_else(|| self.created_at.date_naive())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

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
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub reporter_name: String,
    #[serde(default)]
    pub reporter_role: String,
    #[serde(default)]
    pub reporter_dept: String,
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
            reporter_name: String::new(),
            reporter_role: String::new(),
            reporter_dept: String::new(),
        }
    }
}

fn is_emoji_char(c: char) -> bool {
    matches!(c as u32,
        0x2300..=0x23FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F300..=0x1FAFF)
}

pub fn split_leading_emoji(text: &str) -> Option<(String, String)> {
    let first = text.chars().next().filter(|c| is_emoji_char(*c))?;
    let rest = text[first.len_utf8()..].trim_start().to_string();
    Some((first.to_string(), rest))
}

pub fn sanitize_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| *c != '\u{FE0F}' && *c != '\u{FE0E}' && *c != '\u{200D}' && !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

impl AppState {
    pub fn data_path() -> PathBuf {
        let base = dirs::config_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        base.join(APP_DIR).join(FILE_NAME)
    }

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

    pub fn export_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize tasks: {e}"))?;
        fs::write(path, json).map_err(|e| format!("Failed to write file: {e}"))
    }

    pub fn load_import_file(path: &Path) -> Result<Vec<Task>, String> {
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
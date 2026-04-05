use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Serialize, Deserialize, Clone)]
pub struct Record {
    pub timestamp: String,
    pub mode: String,
    pub wpm: f64,
    pub accuracy: f64,
    pub elapsed_secs: f64,
    pub correct: usize,
    pub total: usize,
}

pub struct History {
    pub records: Vec<Record>,
    path: PathBuf,
}

impl History {
    pub fn load() -> Self {
        let path = data_path();
        let records = if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        Self { records, path }
    }

    pub fn push(&mut self, record: Record) {
        self.records.push(record);
        self.save();
    }

    fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.records) {
            let _ = fs::write(&self.path, json);
        }
    }


}

impl Record {
    pub fn new(
        mode: &str,
        wpm: f64,
        accuracy: f64,
        elapsed_secs: f64,
        correct: usize,
        total: usize,
    ) -> Self {
        let timestamp = humantime(SystemTime::now());
        Self {
            timestamp,
            mode: mode.to_string(),
            wpm,
            accuracy,
            elapsed_secs,
            correct,
            total,
        }
    }
}

fn data_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_DATA_HOME") {
        PathBuf::from(dir).join("typical").join("history.json")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
            .join(".local/share/typical/history.json")
    } else {
        PathBuf::from("history.json")
    }
}

fn humantime(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    // Simple UTC timestamp: YYYY-MM-DD HH:MM
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;

    // Days since epoch to Y/M/D (civil calendar)
    let (y, m, d) = days_to_date(days as i64);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, hours, minutes)
}

fn days_to_date(days: i64) -> (i64, u32, u32) {
    // Algorithm from Howard Hinnant
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

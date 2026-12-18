//! Rolling local calendar days. Never store addresses or individual connections.
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use jiff::civil::Date;

type Counts = HashMap<String, (u64, u64)>;

pub(crate) struct Usage {
    file: PathBuf,
    days: BTreeMap<String, Counts>,
    previous: Counts,
    dirty: bool,
}

fn since(today: Date, days: u8) -> String {
    today
        .checked_sub(jiff::Span::new().days(i32::from(days) - 1))
        .unwrap_or(Date::MIN)
        .to_string()
}

impl Usage {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("usage.json");
        let days = std::fs::read(&file)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        Self {
            file,
            days,
            previous: Counts::new(),
            dirty: false,
        }
    }

    pub fn sample(&mut self, today: Date, totals: Counts) {
        let first = since(today, 30);
        let date = today.to_string();
        let len = self.days.len();
        self.days.retain(|day, _| day >= &first && day <= &date);
        self.dirty |= len != self.days.len();
        for (pkg, &(up, down)) in &totals {
            let old = self.previous.get(pkg).copied().unwrap_or_default();
            let delta = (up.saturating_sub(old.0), down.saturating_sub(old.1));
            if delta != (0, 0) {
                let cell = self
                    .days
                    .entry(date.clone())
                    .or_default()
                    .entry(pkg.clone())
                    .or_default();
                cell.0 = cell.0.saturating_add(delta.0);
                cell.1 = cell.1.saturating_add(delta.1);
                self.dirty = true;
            }
        }
        self.previous = totals;
    }

    pub fn view(&self, today: Date, days: u8) -> BTreeMap<String, (u64, u64)> {
        let mut result = BTreeMap::<String, (u64, u64)>::new();
        for (_, rows) in self.days.range(since(today, days)..=today.to_string()) {
            for (pkg, &(up, down)) in rows {
                let sum = result.entry(pkg.clone()).or_default();
                sum.0 = sum.0.saturating_add(up);
                sum.1 = sum.1.saturating_add(down);
            }
        }
        result
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let tmp = self.file.with_extension("tmp");
        let result = std::fs::write(&tmp, serde_json::to_vec(&self.days).expect("usage JSON"))
            .and_then(|()| std::fs::rename(tmp, &self.file));
        if result.is_ok() {
            self.dirty = false;
        } else {
            tracing::warn!("cannot save traffic history");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_deltas_survive_restarts_and_roll_off() {
        let dir = std::env::temp_dir().join(format!("bliss-usage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut usage = Usage::load(&dir);
        let day = |n| Date::new(2026, 1, n).unwrap();
        let totals = |n| HashMap::from([("app.example".to_owned(), (n, n * 2))]);
        usage.sample(day(1), totals(10));
        usage.sample(day(1), totals(10));
        usage.sample(day(2), totals(15));
        usage.sample(day(8), totals(16));
        assert_eq!(usage.view(day(8), 1)["app.example"], (1, 2));
        assert_eq!(usage.view(day(8), 7)["app.example"], (6, 12));
        assert_eq!(usage.view(day(8), 30)["app.example"], (16, 32));
        usage.save();
        let mut loaded = Usage::load(&dir);
        loaded.sample(day(8), totals(1));
        assert_eq!(loaded.view(day(8), 1)["app.example"], (2, 4));
        loaded.sample(day(31), totals(1));
        assert_eq!(loaded.view(day(31), 30)["app.example"], (7, 14));
        std::fs::remove_file(loaded.file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}

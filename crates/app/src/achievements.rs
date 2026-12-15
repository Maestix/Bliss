//! Achievements: a few counters kept on this machine, and the list of what
//! they open. Shared with the phone by `#[path]`; each engine tells it what
//! happened and shows what it says back.
//!
//! Only numbers are kept — bytes, seconds, how many of a thing — never a
//! server, a site or an address, and nothing leaves the device: the user
//! asked for each device to count its own and for bliss not to go online
//! for it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// The file the counters live in, in the work dir (the phone's files dir).
pub const FILE: &str = "achievements.json";

/// The file is read up to this and no further: a counter file is a few
/// hundred bytes, and anything past this is not one.
const MAX_FILE: u64 = 64 * 1024;

/// Unlocked achievements remembered, at most: the list is fixed, so this only
/// bounds what a doctored file can make bliss keep.
const MAX_GOT: usize = 64;

/// How often the counters are written while they only grow; an unlock is
/// written at once, and so is everything as bliss leaves (`flush`). While
/// the tunnel is up the seconds grow on every tick, so this is how often the
/// disk is touched for as long as it runs; a crash loses this much at most.
const SAVE_EVERY: Duration = Duration::from_secs(5 * 60);

/// Count only time within this connection. Keep the fraction of a second
/// for the next tick, even when the engine loop was delayed.
pub fn elapsed_seconds(at: &mut Instant, run: Option<Duration>) -> u64 {
    let now = Instant::now();
    let elapsed = now.duration_since(*at).min(run.unwrap_or_default());
    let whole = elapsed.as_secs();
    *at = now - (elapsed - Duration::from_secs(whole));
    whole
}

/// What happened, as an engine reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A server came into the profile, however it came.
    ServerAdded,
    /// …written by hand, field by field.
    ServerByHand,
    /// …read off a QR code.
    ServerByQr,
    Subscription,
    /// A rule was made (not edited).
    Rule,
    /// A preset was saved under a new name.
    Preset,
    /// Connections a rule turned away.
    Blocked(u64),
    /// Every server's reach checked at once.
    CheckedAll,
    /// «Автовыбор» left a server that stopped answering. The phone's alone.
    #[allow(dead_code, reason = "the desktop has no «Автовыбор»")]
    AutoSaved,
    /// The tunnel did not come up.
    Failed,
    /// The tunnel came up.
    Connected,
    /// The cat (the bunny, on the phone) was clicked.
    Pet,
}

/// Which program is asking: a few achievements belong to one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Desktop,
    Android,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Counts {
    bytes: u64,
    /// Seconds with the tunnel up, all runs together.
    seconds: u64,
    /// The longest single run, in seconds.
    best_run: u64,
    /// Different days the tunnel came up on, and the last of them (days
    /// since 1970, local time).
    days: u64,
    last_day: i64,
    servers: u64,
    by_hand: u64,
    qr: u64,
    subscriptions: u64,
    rules: u64,
    presets: u64,
    blocked: u64,
    checked: u64,
    saved: u64,
    failed: u64,
    night: u64,
    pets: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    counts: Counts,
    /// Achievement id → when it opened, in seconds since 1970.
    got: BTreeMap<String, i64>,
}

#[derive(Clone, Copy)]
enum Measure {
    Count,
    Bytes,
    Hours,
    Days,
}

struct Def {
    id: &'static str,
    picture: &'static str,
    title: &'static str,
    text: &'static str,
    need: u64,
    measure: Measure,
    only: Option<Platform>,
    have: fn(&Counts) -> u64,
}

const GB: u64 = 1 << 30;
const HOUR: u64 = 3600;

const LIST: &[Def] = &[
    Def {
        id: "server",
        picture: "heart",
        title: "Первый сервер",
        text: "Добавить сервер. С него всё и начинается.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.servers,
    },
    Def {
        id: "by_hand",
        picture: "paw",
        title: "Своими руками",
        text: "Набрать сервер вручную, поле за полем.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.by_hand,
    },
    Def {
        id: "qr",
        picture: "heart_plaid",
        title: "Пиксели",
        text: "Добавить сервер из QR-кода.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.qr,
    },
    Def {
        id: "subscription",
        picture: "bell",
        title: "Подписка",
        text: "Подписаться на список: серверы будут приходить сами.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.subscriptions,
    },
    Def {
        id: "rule",
        picture: "bow",
        title: "Свои порядки",
        text: "Написать своё правило.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.rules,
    },
    Def {
        id: "preset",
        picture: "cat_head",
        title: "На все случаи",
        text: "Сохранить пресет правил.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.presets,
    },
    Def {
        id: "gb1",
        picture: "peek",
        title: "Первый гигабайт",
        text: "Гигабайт через Bliss.",
        need: GB,
        measure: Measure::Bytes,
        only: None,
        have: |c| c.bytes,
    },
    Def {
        id: "gb10",
        picture: "headphones",
        title: "Десятка",
        text: "10 ГБ. Видео, музыка, обновления.",
        need: 10 * GB,
        measure: Measure::Bytes,
        only: None,
        have: |c| c.bytes,
    },
    Def {
        id: "gb100",
        picture: "planet",
        title: "Сотня",
        text: "100 ГБ через Bliss.",
        need: 100 * GB,
        measure: Measure::Bytes,
        only: None,
        have: |c| c.bytes,
    },
    Def {
        id: "tb1",
        picture: "heart_planet",
        title: "Терабайт",
        text: "Тысяча гигабайт. Серьёзно.",
        need: 1024 * GB,
        measure: Measure::Bytes,
        only: None,
        have: |c| c.bytes,
    },
    Def {
        id: "day",
        picture: "sleep",
        title: "Сутки",
        text: "24 часа подряд, ни разу не отключаясь.",
        need: 24 * HOUR,
        measure: Measure::Hours,
        only: None,
        have: |c| c.best_run,
    },
    Def {
        id: "week",
        picture: "scarf",
        title: "Неделя",
        text: "Семь дней без единого разрыва.",
        need: 7 * 24 * HOUR,
        measure: Measure::Hours,
        only: None,
        have: |c| c.best_run,
    },
    Def {
        id: "hours100",
        picture: "cup",
        title: "Сто часов",
        text: "100 часов с включённым Bliss, все вместе.",
        need: 100 * HOUR,
        measure: Measure::Hours,
        only: None,
        have: |c| c.seconds,
    },
    Def {
        id: "days30",
        picture: "lying",
        title: "Свои люди",
        text: "Включать Bliss в 30 разных дней.",
        need: 30,
        measure: Measure::Days,
        only: None,
        have: |c| c.days,
    },
    Def {
        id: "blocked",
        picture: "no",
        title: "Нет, спасибо",
        text: "Правила отказали тысяче соединений.",
        need: 1000,
        measure: Measure::Count,
        only: None,
        have: |c| c.blocked,
    },
    Def {
        id: "checked",
        picture: "question",
        title: "Кто живой?",
        text: "Проверить доступ ко всем серверам разом.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.checked,
    },
    Def {
        id: "saved",
        picture: "cloud_heart",
        title: "Подстраховал",
        text: "Автовыбор сам ушёл с сервера, который перестал отвечать.",
        need: 1,
        measure: Measure::Count,
        only: Some(Platform::Android),
        have: |c| c.saved,
    },
    Def {
        id: "failed",
        picture: "crying",
        title: "Ну бывает",
        text: "Туннель не поднялся. Со всеми случается.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.failed,
    },
    Def {
        id: "night",
        picture: "moon_star",
        title: "Сова",
        text: "Подключиться между двумя и пятью ночи.",
        need: 1,
        measure: Measure::Count,
        only: None,
        have: |c| c.night,
    },
    Def {
        id: "cat",
        picture: "cat_moon",
        title: "Кис-кис",
        text: "Погладить кота в углу. Раз десять.",
        need: 10,
        measure: Measure::Count,
        only: Some(Platform::Desktop),
        have: |c| c.pets,
    },
    Def {
        id: "bunny",
        picture: "teacup",
        title: "Тише, спит",
        text: "Десять раз тронуть зайца в чашке.",
        need: 10,
        measure: Measure::Count,
        only: Some(Platform::Android),
        have: |c| c.pets,
    },
];

/// One achievement as a screen shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    /// The picture's name, without extension: `assets/achievements/<name>.webp`
    /// on the desktop, `R.drawable.ach_<name>` on the phone.
    pub picture: String,
    pub title: String,
    pub text: String,
    /// When it opened, in seconds since 1970; None while it is closed.
    pub got: Option<i64>,
    /// How far along, in thousandths, for a bar; moves in whole percents.
    pub permille: u32,
    /// "4,2 из 10 ГБ"; empty for a thing done once.
    pub progress: String,
}

pub struct Achievements {
    path: PathBuf,
    saved: Saved,
    platform: Platform,
    dirty: bool,
    written: Option<Instant>,
}

impl Achievements {
    /// The counters in `dir`, or none yet. A file that cannot be read is
    /// left where it is and counting starts over beside it, written under the
    /// same name only once something has been counted.
    pub fn load(dir: &Path, platform: Platform) -> Self {
        let path = dir.join(FILE);
        let saved = read(&path).unwrap_or_default();
        Self {
            path,
            saved,
            platform,
            dirty: false,
            written: None,
        }
    }

    /// Count what happened; the titles of what it opened.
    pub fn note(&mut self, event: Event) -> Vec<&'static str> {
        let c = &mut self.saved.counts;
        match event {
            Event::ServerAdded => c.servers += 1,
            Event::ServerByHand => c.by_hand += 1,
            Event::ServerByQr => c.qr += 1,
            Event::Subscription => c.subscriptions += 1,
            Event::Rule => c.rules += 1,
            Event::Preset => c.presets += 1,
            Event::Blocked(n) => c.blocked = c.blocked.saturating_add(n),
            Event::CheckedAll => c.checked += 1,
            Event::AutoSaved => c.saved += 1,
            Event::Failed => c.failed += 1,
            Event::Pet => c.pets += 1,
            Event::Connected => {
                let now = jiff::Zoned::now();
                let day = i64::from(
                    now.date()
                        .since(jiff::civil::date(1970, 1, 1))
                        .map(|s| s.get_days())
                        .unwrap_or(0),
                );
                if day != c.last_day {
                    c.last_day = day;
                    c.days += 1;
                }
                if (2..5).contains(&now.hour()) {
                    c.night += 1;
                }
            }
        }
        self.dirty = true;
        self.settle()
    }

    /// The profile holds servers, however they came: a subscription's list
    /// brings them without anyone adding one, and a profile from before the
    /// achievements had them already. «Первый сервер» opens then, once.
    pub fn has_servers(&mut self) -> Vec<&'static str> {
        if self.saved.counts.servers > 0 {
            return Vec::new();
        }
        self.note(Event::ServerAdded)
    }

    /// What the profile already holds as the engine starts: servers and
    /// subscriptions added before the achievements existed count, or
    /// «Подписка» stayed shut for a person with three of them — the user
    /// found it so on the first day of 0.5.23.
    pub fn already(&mut self, servers: bool, subscriptions: bool) -> Vec<&'static str> {
        let mut opened = Vec::new();
        if servers {
            opened.extend(self.has_servers());
        }
        if subscriptions && self.saved.counts.subscriptions == 0 {
            opened.extend(self.note(Event::Subscription));
        }
        opened
    }

    /// Traffic and time since the last tick: `bytes` that went through the
    /// tunnel, `seconds` that passed with it up, and how long the current
    /// run has lasted (None while it is down).
    pub fn tick(&mut self, bytes: u64, seconds: u64, run: Option<u64>) -> Vec<&'static str> {
        let c = &mut self.saved.counts;
        if bytes == 0 && seconds == 0 && run.is_none_or(|r| r <= c.best_run) {
            return Vec::new();
        }
        c.bytes = c.bytes.saturating_add(bytes);
        c.seconds = c.seconds.saturating_add(seconds);
        if let Some(run) = run {
            c.best_run = c.best_run.max(run);
        }
        self.dirty = true;
        self.settle()
    }

    /// Opens what the counts have reached; writes the file at once when
    /// anything opened, and otherwise once a minute at most.
    fn settle(&mut self) -> Vec<&'static str> {
        let now = jiff::Timestamp::now().as_second();
        let mut opened = Vec::new();
        let platform = self.platform;
        for def in LIST.iter().filter(|d| d.only.is_none_or(|p| p == platform)) {
            if self.saved.got.len() >= MAX_GOT {
                break;
            }
            if !self.saved.got.contains_key(def.id) && (def.have)(&self.saved.counts) >= def.need {
                self.saved.got.insert(def.id.to_owned(), now);
                opened.push(def.title);
            }
        }
        let due = self.written.is_none_or(|at| at.elapsed() >= SAVE_EVERY);
        if !opened.is_empty() || due {
            self.flush();
        }
        opened
    }

    /// Write the counters if anything changed since they were last written.
    pub fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        self.written = Some(Instant::now());
        let Ok(text) = serde_json::to_vec(&self.saved) else {
            return;
        };
        let beside = self.path.with_extension("json.new");
        let result =
            std::fs::write(&beside, text).and_then(|()| std::fs::rename(&beside, &self.path));
        match result {
            Ok(()) => self.dirty = false,
            Err(e) => tracing::warn!("achievements: could not write {}: {e}", self.path.display()),
        }
    }

    fn defs(&self) -> impl Iterator<Item = &'static Def> + '_ {
        LIST.iter()
            .filter(|d| d.only.is_none_or(|p| p == self.platform))
    }

    /// Every achievement of this platform: the opened first, newest first,
    /// then the rest nearest to opening first.
    pub fn view(&self) -> Vec<Item> {
        let mut items: Vec<Item> = self
            .defs()
            .map(|def| {
                let have = (def.have)(&self.saved.counts).min(def.need);
                Item {
                    id: def.id.to_owned(),
                    picture: def.picture.to_owned(),
                    title: def.title.to_owned(),
                    text: def.text.to_owned(),
                    got: self.saved.got.get(def.id).copied(),
                    // In whole percents: the phone is sent the list again
                    // whenever it changes, and a bar moving every megabyte
                    // would have it sent every second through a download.
                    permille: (have.saturating_mul(100) / def.need.max(1) * 10) as u32,
                    progress: progress(def, have),
                }
            })
            .collect();
        items.sort_by(|a, b| match (a.got, b.got) {
            (Some(x), Some(y)) => y.cmp(&x),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.permille.cmp(&a.permille),
        });
        items
    }
}

fn read(path: &Path) -> Option<Saved> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut text = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut text).ok()?;
    match serde_json::from_slice::<Saved>(&text) {
        Ok(mut saved) => {
            while saved.got.len() > MAX_GOT {
                saved.got.pop_last();
            }
            Some(saved)
        }
        Err(e) => {
            tracing::warn!(
                "achievements: {} is not readable ({e}); counting starts over",
                path.display()
            );
            None
        }
    }
}

/// "4,2 из 10 ГБ", "13 из 24 ч", "7 из 30 дней"; empty for a thing done once.
fn progress(def: &Def, have: u64) -> String {
    if def.need <= 1 {
        return String::new();
    }
    let comma = |x: f64| format!("{x:.1}").replace('.', ",").replace(",0", "");
    match def.measure {
        Measure::Count => format!("{have} из {}", def.need),
        Measure::Days => format!("{have} из {}", def.need),
        Measure::Hours => format!("{} из {} ч", have / HOUR, def.need / HOUR),
        Measure::Bytes if def.need >= 1024 * GB => {
            format!(
                "{} из {} ТБ",
                comma(have as f64 / (1024 * GB) as f64),
                def.need / (1024 * GB)
            )
        }
        Measure::Bytes => format!("{} из {} ГБ", comma(have as f64 / GB as f64), def.need / GB),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bliss-ach-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn counts_open_achievements_and_survive_a_restart() {
        let dir = scratch("restart");
        let mut a = Achievements::load(&dir, Platform::Desktop);
        assert_eq!(a.note(Event::ServerAdded), ["Первый сервер"]);
        assert!(a.note(Event::ServerAdded).is_empty(), "opens once");
        assert!(a.tick(GB / 2, 10, Some(10)).is_empty());
        assert_eq!(a.tick(GB / 2, 10, Some(20)), ["Первый гигабайт"]);
        a.flush();

        let b = Achievements::load(&dir, Platform::Desktop);
        let view = b.view();
        let got: Vec<_> = view
            .iter()
            .filter(|i| i.got.is_some())
            .map(|i| i.id.as_str())
            .collect();
        assert_eq!(got.len(), 2);
        assert!(got.contains(&"server") && got.contains(&"gb1"));
        let ten = view.iter().find(|i| i.id == "gb10").unwrap();
        assert_eq!(ten.progress, "1 из 10 ГБ");
        assert_eq!(ten.permille, 100);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A subscription's servers, or ones the profile had before, open
    /// «Первый сервер» once, and only once.
    #[test]
    fn servers_from_anywhere_open_the_first_server() {
        let dir = scratch("has");
        let mut a = Achievements::load(&dir, Platform::Android);
        assert_eq!(a.has_servers(), ["Первый сервер"]);
        assert!(a.has_servers().is_empty());
        assert!(a.note(Event::ServerAdded).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Subscriptions a profile had before the achievements open «Подписка»
    /// as the engine starts, once.
    #[test]
    fn what_the_profile_already_holds_counts() {
        let dir = scratch("already");
        let mut a = Achievements::load(&dir, Platform::Desktop);
        assert_eq!(a.already(true, true), ["Первый сервер", "Подписка"]);
        assert!(a.already(true, true).is_empty());
        assert!(a.note(Event::Subscription).is_empty());
        let mut b = Achievements::load(&scratch("already-none"), Platform::Desktop);
        assert!(b.already(false, false).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_platform_sees_its_own() {
        let dir = scratch("platform");
        let desk: Vec<_> = Achievements::load(&dir, Platform::Desktop)
            .view()
            .into_iter()
            .map(|i| i.id)
            .collect();
        let phone: Vec<_> = Achievements::load(&dir, Platform::Android)
            .view()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert!(desk.contains(&"cat".to_owned()) && !desk.contains(&"bunny".to_owned()));
        assert!(phone.contains(&"bunny".to_owned()) && phone.contains(&"saved".to_owned()));
        assert!(!desk.contains(&"saved".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The pictures named in the list are the ones shipped.
    #[test]
    fn every_picture_is_there() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/assets/achievements");
        for def in LIST {
            assert!(
                dir.join(format!("{}.webp", def.picture)).is_file(),
                "{}",
                def.picture
            );
        }
        let mut ids: Vec<_> = LIST.iter().map(|d| d.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), LIST.len(), "ids are unique");
    }

    /// A doctored file cannot make bliss keep more than the cap, and an
    /// oversized one is not read at all.
    #[test]
    fn the_file_is_capped() {
        let dir = scratch("cap");
        let mut saved = Saved::default();
        for i in 0..1000 {
            saved.got.insert(format!("x{i:04}"), 1);
        }
        std::fs::write(dir.join(FILE), serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(read(&dir.join(FILE)).unwrap().got.len(), MAX_GOT);
        let big = format!(
            "{{\"counts\":{{}},\"pad\":\"{}\"}}",
            "x".repeat(MAX_FILE as usize)
        );
        std::fs::write(dir.join(FILE), big).unwrap();
        assert!(
            read(&dir.join(FILE)).is_none(),
            "cut at the cap, so it no longer parses"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progress_reads_like_a_person_wrote_it() {
        let gb10 = LIST.iter().find(|d| d.id == "gb10").unwrap();
        assert_eq!(progress(gb10, GB * 42 / 10), "4,2 из 10 ГБ");
        let day = LIST.iter().find(|d| d.id == "day").unwrap();
        assert_eq!(progress(day, 13 * HOUR + 59), "13 из 24 ч");
        let server = LIST.iter().find(|d| d.id == "server").unwrap();
        assert_eq!(progress(server, 0), "");
    }
}

#[cfg(test)]
mod cost {
    use super::*;

    /// What a tick costs: the desktop does this twice a second, the phone
    /// once a second while a screen is open. Ignored: a measurement.
    #[test]
    #[ignore]
    fn what_a_tick_costs() {
        let dir = std::env::temp_dir().join(format!("bliss-ach-cost-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut book = Achievements::load(&dir, Platform::Desktop);
        let n = 100_000u64;
        let start = Instant::now();
        for i in 0..n {
            let before = book.view();
            book.tick(1_000_000, i % 2, Some(i / 2));
            let after = book.view();
            std::hint::black_box(before == after);
        }
        let desk = start.elapsed() / n as u32;
        let start = Instant::now();
        for _ in 0..n {
            std::hint::black_box(serde_json::to_value(book.view()).unwrap());
        }
        let phone = start.elapsed() / n as u32;
        let bytes = serde_json::to_vec(&book.view()).unwrap().len();
        let file = std::fs::metadata(dir.join(FILE))
            .map(|m| m.len())
            .unwrap_or(0);
        println!(
            "desktop tick: {desk:?}; phone view as JSON: {phone:?}, {bytes} bytes; file {file} bytes"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

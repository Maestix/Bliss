//! The live connection table.
//!
//! This is one of the two places a client of this kind leaks memory — the other
//! is the log. The client that prompted this project reached 7.8 GB, and a
//! connection list that only ever grows is how. So the table has a hard cap in
//! entries, not in bytes, and closed connections fall off the end.
//!
//! It is also the screen xray-core cannot provide: its API exposes counters per
//! user, never a list of who is talking to what. Because every byte passes
//! through our relay, we know the host, the route, the rule that chose it and
//! the traffic in both directions.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use crate::target::Target;

pub type ConnectionId = u64;

/// How many closed connections to keep for the history pane.
///
/// Deliberately modest: the pane shows the recent past, not an archive, and an
/// unbounded "recent" list is the bug this module exists to avoid.
const RECENT_CAP: usize = 512;

/// What was decided for a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Proxy,
    Direct,
    Blocked,
    /// Through the VPN beside the tunnel; see `Serving::set_vpn`.
    Vpn,
}

impl std::fmt::Display for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Proxy => "proxy",
            Self::Direct => "direct",
            Self::Blocked => "blocked",
            Self::Vpn => "vpn",
        })
    }
}

/// A connection while it is open.
///
/// Counters are atomics so the relay can bump them from its own task without
/// taking the table's lock on every chunk.
#[derive(Debug)]
pub struct Connection {
    pub id: ConnectionId,
    pub target: Target,
    pub route: Route,
    /// Which rule chose the route. The point of the whole routing screen is that
    /// this question always has an answer.
    pub rule: String,
    pub process: Option<String>,
    pub opened_at: jiff::Timestamp,
    up: AtomicU64,
    down: AtomicU64,
}

impl Connection {
    pub fn add_up(&self, n: u64) {
        self.up.fetch_add(n, Ordering::Relaxed);
    }
    pub fn add_down(&self, n: u64) {
        self.down.fetch_add(n, Ordering::Relaxed);
    }
    pub fn up(&self) -> u64 {
        self.up.load(Ordering::Relaxed)
    }
    pub fn down(&self) -> u64 {
        self.down.load(Ordering::Relaxed)
    }
}

/// A flat copy of one row, for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub id: ConnectionId,
    pub target: String,
    pub route: Route,
    pub rule: String,
    pub process: Option<String>,
    pub opened_at: jiff::Timestamp,
    pub closed_at: Option<jiff::Timestamp>,
    pub up: u64,
    pub down: u64,
}

#[derive(Debug, Default)]
pub struct Tracker {
    next_id: AtomicU64,
    active: RwLock<BTreeMap<ConnectionId, Arc<Connection>>>,
    recent: RwLock<VecDeque<Snapshot>>,
    totals: Totals,
    // Only the phone opts into retaining package totals after history eviction.
    closed_by_app: Option<RwLock<HashMap<String, (u64, u64)>>>,
}

#[derive(Debug, Default)]
struct Totals {
    up: AtomicU64,
    down: AtomicU64,
    opened: AtomicU64,
    blocked: AtomicU64,
}

fn add_app(totals: &mut HashMap<String, (u64, u64)>, conn: &Connection) {
    let sum = totals
        .entry(conn.process.clone().unwrap_or_default())
        .or_default();
    sum.0 += conn.up();
    sum.1 += conn.down();
}

impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_app_totals() -> Self {
        Self {
            closed_by_app: Some(RwLock::default()),
            ..Self::new()
        }
    }

    /// Read the active rows and the closed totals under the same lock as close.
    pub fn app_totals(&self) -> HashMap<String, (u64, u64)> {
        let active = self.active.read().expect("tracker lock");
        let mut totals = self
            .closed_by_app
            .as_ref()
            .expect("app totals enabled")
            .read()
            .expect("app lock")
            .clone();
        for conn in active.values() {
            add_app(&mut totals, conn);
        }
        totals
    }

    pub fn open(
        &self,
        target: Target,
        route: Route,
        rule: impl Into<String>,
        process: Option<String>,
    ) -> Arc<Connection> {
        let conn = Arc::new(Connection {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            target,
            route,
            rule: rule.into(),
            process,
            opened_at: jiff::Timestamp::now(),
            up: AtomicU64::new(0),
            down: AtomicU64::new(0),
        });
        self.totals.opened.fetch_add(1, Ordering::Relaxed);
        if route == Route::Blocked {
            self.totals.blocked.fetch_add(1, Ordering::Relaxed);
        }
        self.active
            .write()
            .expect("tracker lock")
            .insert(conn.id, Arc::clone(&conn));
        conn
    }

    /// Keep this guard in the relay task so cancellation and early I/O errors
    /// both retire the row before the task releases its tracker.
    #[must_use]
    pub fn close_on_drop(&self, id: ConnectionId) -> impl Drop + '_ {
        struct Guard<'a>(&'a Tracker, ConnectionId);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.close(self.1);
            }
        }
        Guard(self, id)
    }

    /// Move a connection into the recent list, evicting the oldest if full.
    pub fn close(&self, id: ConnectionId) {
        let mut active = self.active.write().expect("tracker lock");
        let Some(conn) = active.remove(&id) else {
            return;
        };
        if let Some(apps) = &self.closed_by_app {
            add_app(&mut apps.write().expect("app lock"), &conn);
        }
        // Keep the active lock across the handoff to both totals and history.
        self.totals.up.fetch_add(conn.up(), Ordering::Relaxed);
        self.totals.down.fetch_add(conn.down(), Ordering::Relaxed);

        let mut recent = self.recent.write().expect("tracker lock");
        if recent.len() == RECENT_CAP {
            recent.pop_front();
        }
        recent.push_back(snapshot(&conn, Some(jiff::Timestamp::now())));
        drop(active);
    }

    // `active()` and `recent()` used to be separate readers, and every caller
    // wanted both. Composing them was the bug: two locks taken one after the
    // other are two moments, and a connection can close in between. `table()`
    // is the only way to read the rows now, so it cannot be reassembled wrongly.

    /// The whole table as the connections screen shows it: live first, newest
    /// of each group first, then the recently closed.
    ///
    /// Taken under both locks at once, and that is the point. Reading `active`
    /// and then `recent` as two calls left a gap: a connection that closed
    /// between them appeared in both lists, so the same `id` arrived twice —
    /// and the table keys its rows by `id`.
    ///
    /// Lock order is active then recent, the same order `close` acquires them
    /// in, so the two can never wedge against each other.
    pub fn table(&self) -> Vec<Snapshot> {
        self.table_limit(usize::MAX)
    }

    /// Limit before formatting targets and cloning strings for small screens.
    pub fn table_limit(&self, limit: usize) -> Vec<Snapshot> {
        let active = self.active.read().expect("tracker lock");
        let recent = self.recent.read().expect("tracker lock");
        let mut rows = Vec::with_capacity(limit.min(active.len() + recent.len()));
        rows.extend(active.values().rev().take(limit).map(|c| snapshot(c, None)));
        rows.extend(recent.iter().rev().take(limit - rows.len()).cloned());
        rows
    }

    /// Connections a rule turned away, over the whole session.
    pub fn blocked(&self) -> u64 {
        self.totals.blocked.load(Ordering::Relaxed)
    }

    pub fn active_count(&self) -> usize {
        self.active.read().expect("tracker lock").len()
    }

    /// Bytes over the whole session, closed connections included.
    pub fn totals(&self) -> (u64, u64, u64) {
        let active = self.active.read().expect("tracker lock");
        let live: (u64, u64) = active
            .values()
            .fold((0, 0), |(u, d), c| (u + c.up(), d + c.down()));
        (
            self.totals.up.load(Ordering::Relaxed) + live.0,
            self.totals.down.load(Ordering::Relaxed) + live.1,
            self.totals.opened.load(Ordering::Relaxed),
        )
    }
}

fn snapshot(c: &Connection, closed_at: Option<jiff::Timestamp>) -> Snapshot {
    Snapshot {
        id: c.id,
        target: c.target.to_string(),
        route: c.route,
        rule: c.rule.clone(),
        process: c.process.clone(),
        opened_at: c.opened_at,
        closed_at,
        up: c.up(),
        down: c.down(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelled_relay_retires_its_row_and_bytes() {
        let tracker = Arc::new(Tracker::new());
        let owner = tracker.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let c = owner.open(Target::domain("a.example", 443), Route::Proxy, "r", None);
            let _guard = owner.close_on_drop(c.id);
            c.add_down(123);
            tx.send(()).unwrap();
            std::future::pending::<()>().await;
        });
        rx.await.unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert_eq!(tracker.active_count(), 0);
        assert_eq!(tracker.totals(), (0, 123, 1));
        assert!(tracker.table()[0].closed_at.is_some());
    }

    #[test]
    fn limited_table_matches_the_live_first_prefix() {
        let tracker = tracker_with(300);
        for _ in 0..210 {
            tracker.open(Target::domain("a.example", 443), Route::Direct, "r", None);
        }
        let all = tracker.table();
        for limit in [0, 1, 200, 210, 211, 600] {
            assert_eq!(tracker.table_limit(limit), all[..limit.min(all.len())]);
        }
    }

    #[test]
    fn app_totals_follow_live_rows_and_survive_eviction() {
        let t = Tracker::with_app_totals();
        for i in 1..=RECENT_CAP + 2 {
            let c = t.open(
                Target::domain("a.example", 443),
                Route::Proxy,
                "default",
                Some("example.app".into()),
            );
            c.add_up(1);
            c.add_down(2);
            let expected = (i as u64, 2 * i as u64);
            assert_eq!(t.app_totals()["example.app"], expected);
            t.close(c.id);
            assert_eq!(t.app_totals()["example.app"], expected);
        }
    }

    fn tracker_with(n: usize) -> Tracker {
        let t = Tracker::new();
        for i in 0..n {
            let c = t.open(
                Target::domain(format!("host{i}.example"), 443),
                Route::Proxy,
                "default",
                None,
            );
            c.add_up(10);
            c.add_down(100);
            t.close(c.id);
        }
        t
    }

    /// The whole reason this module has a cap.
    #[test]
    fn recent_connections_cannot_grow_without_bound() {
        let t = tracker_with(RECENT_CAP * 3);
        assert_eq!(t.table().len(), RECENT_CAP);
        assert_eq!(t.active_count(), 0);
        // Newest first, and the oldest are gone rather than merely hidden.
        assert_eq!(
            t.table()[0].target,
            format!("host{}.example:443", RECENT_CAP * 3 - 1)
        );
    }

    #[test]
    fn totals_survive_eviction() {
        let t = tracker_with(10);
        let (up, down, opened) = t.totals();
        assert_eq!((up, down, opened), (100, 1000, 10));
    }

    #[test]
    fn live_bytes_count_before_close() {
        let t = Tracker::new();
        let c = t.open(Target::domain("a.example", 443), Route::Direct, "lan", None);
        c.add_down(4096);
        assert_eq!(t.active_count(), 1);
        assert_eq!(t.totals().1, 4096);
        t.close(c.id);
        assert_eq!(t.totals().1, 4096);
    }

    /// The table has to be one consistent view. Taken as two reads, a
    /// connection closing in between landed in the live list and in the recent
    /// list, and the screen keys its rows by id.
    #[test]
    fn the_table_never_shows_one_connection_twice() {
        let t = Tracker::new();
        let a = t.open(Target::domain("a.example", 443), Route::Proxy, "r", None);
        let b = t.open(Target::domain("b.example", 443), Route::Proxy, "r", None);
        t.close(a.id);

        let rows = t.table();
        let mut ids: Vec<_> = rows.iter().map(|r| r.id).collect();
        let before = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), before, "every row is a different connection");

        // And it is still the whole picture: one live, one closed.
        assert_eq!(rows.len(), 2);
        assert_eq!(rows.iter().filter(|r| r.closed_at.is_none()).count(), 1);
        assert_eq!(rows[0].id, b.id, "live first, newest first");
    }
}

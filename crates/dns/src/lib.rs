//! DNS policy for one active tunnel. No system DNS fallback.
mod https;
#[cfg(test)]
mod tests;
mod wire;
use bliss_proto::Doh;
use https::Server;
pub use https::{Connection, Stream};
use std::{
    collections::{HashMap, VecDeque},
    io,
    net::{Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::Semaphore, time::timeout};
pub use wire::Question;

/// Open a stream to the bootstrap address. True selects the current proxy.
pub type Dial = dyn Fn(SocketAddr, bool) -> Pin<Box<dyn Future<Output = io::Result<Connection>> + Send>>
    + Send
    + Sync;
/// A transport error safe to display even for account-specific URLs.
fn failed() -> io::Error {
    io::Error::other("DoH lookup failed")
}
/// Decrease TTLs in a copy of the exact packet that supplied the offsets.
fn age(packet: &mut [u8], offsets: &[(usize, u32)], seconds: u32) {
    for &(pos, ttl) in offsets {
        packet[pos..pos + 4].copy_from_slice(&ttl.saturating_sub(seconds).to_be_bytes());
    }
}

/// Stable configuration key, display name, HTTPS URL and bootstrap IPv4.
const PRESETS: [(&str, &str, &str, &str); 4] = [
    (
        "cloudflare",
        "Cloudflare",
        "https://cloudflare-dns.com/dns-query",
        "1.1.1.1",
    ),
    (
        "quad9",
        "Quad9",
        "https://dns.quad9.net/dns-query",
        "9.9.9.9",
    ),
    (
        "google",
        "Google",
        "https://dns.google/dns-query",
        "8.8.8.8",
    ),
    (
        "adguard",
        "AdGuard",
        "https://dns.adguard-dns.com/dns-query",
        "94.140.14.14",
    ),
];

/// One opt-in, memory-only journal row. Never include domains in diagnostics.
#[derive(Clone, PartialEq, Eq, serde::Serialize)]
pub struct Lookup {
    /// Wall clock time of this question, in Unix seconds.
    pub at: u64,
    /// Requested name, including any subdomains.
    pub domain: String,
    /// Standard record mnemonic or numeric type for uncommon records.
    pub kind: String,
}

impl Lookup {
    fn new(question: &Question) -> Self {
        let kind = match question.kind {
            1 => "A",
            2 => "NS",
            5 => "CNAME",
            6 => "SOA",
            12 => "PTR",
            15 => "MX",
            16 => "TXT",
            28 => "AAAA",
            33 => "SRV",
            64 => "SVCB",
            65 => "HTTPS",
            _ => "",
        };
        Self {
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            domain: question.name.clone(),
            kind: if kind.is_empty() {
                question.kind.to_string()
            } else {
                kind.to_owned()
            },
        }
    }
}

/// Snapshot for both clients. Debug output omits the query log.
#[derive(Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    /// Current provider or failure indication.
    pub line: String,
    /// None until a provider has been checked or used.
    pub available: Option<bool>,
    /// Most recent completed latency measurements.
    pub results: String,
    /// Number of unexpired answers.
    pub cached: usize,
    /// Newest first, only when logging was explicitly enabled.
    pub log: Vec<Lookup>,
    /// True while a probe owns the single measurement slot.
    pub testing: bool,
}
impl std::fmt::Debug for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Status")
            .field("line", &self.line)
            .field("cached", &self.cached)
            .finish_non_exhaustive()
    }
}

/// Response with a zero transaction ID and its monotonic insertion time.
struct Entry {
    /// Wire bytes after subtracting the HTTP Age header.
    packet: Vec<u8>,
    /// Validated offsets into the packet.
    parsed: wire::Parsed,
    /// Start of the remaining TTL.
    at: Instant,
}
/// Mutable data scoped to one transport and one DNS policy.
#[derive(Default)]
struct State {
    /// At most 512 small answers keyed by the question with its ID cleared.
    entries: HashMap<Vec<u8>, Entry>,
    /// Rolling history capped at twenty questions.
    log: VecDeque<Lookup>,
    /// Latest provider or error for the home screen.
    line: String,
    /// The last completed request or provider probe.
    available: Option<bool>,
    /// Last probe summary, retained across normal lookups.
    results: String,
    /// Indices into public servers, fastest first in automatic mode.
    order: Vec<usize>,
    /// Invalidates insertions from requests made before a manual clear.
    generation: u64,
}
/// One session. Recreate on server or policy change to isolate cached data.
pub struct Resolver {
    /// Immutable preferences shared by all requests in this session.
    config: Doh,
    /// Transport supplied by the current tunnel.
    dial: Arc<Dial>,
    /// Primary and optional encrypted alternatives.
    servers: Vec<Server>,
    /// Exclusive endpoint for explicitly configured local zones.
    local: Option<Server>,
    /// Short synchronous critical sections, never held while dialing.
    state: Mutex<State>,
    /// Maximum concurrent uncached requests.
    limit: Semaphore,
    /// One probe per session, released by cancellation too.
    probe_slot: Semaphore,
}
/// Match a complete name or suffix at a label boundary.
fn matches_domain(name: &str, list: &str) -> bool {
    list.split(|c: char| c == ',' || c.is_whitespace())
        .any(|item| {
            let suffix = item.trim_matches('.');
            !suffix.is_empty()
                && name
                    .get(name.len().saturating_sub(suffix.len())..)
                    .is_some_and(|s| s.eq_ignore_ascii_case(suffix))
                && (name.len() == suffix.len()
                    || name
                        .as_bytes()
                        .get(name.len().saturating_sub(suffix.len() + 1))
                        == Some(&b'.'))
        })
}
/// Local hostnames must not be forwarded to a public DoH service.
/// Keep this policy shared with the Android virtual DNS server.
pub fn is_local(name: &str) -> bool {
    let name = name.trim_end_matches('.');
    !name.contains('.')
        || matches_domain(
            name,
            "local lan home.arpa localdomain internal home localhost",
        )
}

/// Construct only endpoints whose addresses can be reached without DNS.
fn endpoints(c: &Doh) -> Result<(Vec<Server>, Option<Server>), &'static str> {
    let invalid = "Укажите HTTPS-адрес DoH и IPv4 сервера для подключения без системного DNS";
    let mut servers = Vec::new();
    for (key, label, url, ip) in PRESETS {
        if c.provider == key || (c.provider == "auto" && key != "adguard") {
            servers.push(Server::new(label, url, ip, c.proxy).ok_or(invalid)?);
        }
    }
    if c.provider == "custom" {
        servers.push(Server::new("Свой", &c.custom, &c.ip, c.proxy).ok_or(invalid)?);
    }
    if servers.is_empty() {
        return Err("Выберите провайдера DNS");
    }
    if c.fallback && c.provider != "auto" {
        let (.., label, url, ip) = PRESETS[if c.provider == "cloudflare" { 1 } else { 0 }];
        servers.push(Server::new(label, url, ip, c.proxy).ok_or(invalid)?);
    }
    let local = if !c.local_domains.trim().is_empty() {
        Some(Server::new("Локальный", &c.local_url, &c.local_ip, false).ok_or(invalid)?)
    } else {
        None
    };
    for list in [&c.blocked, &c.local_domains] {
        if list.len() > 4096
            || list
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|s| !s.is_empty())
                .any(|s| {
                    wire::query(s.trim_matches('.')).is_err()
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
                })
        {
            return Err("Введите домены через запятую, без https:// и путей");
        }
    }
    Ok((servers, local))
}
/// Validate an enabled policy without contacting the network.
/// # Errors
/// Returns a displayable reason if a server or domain list is invalid.
pub fn validate(c: &Doh) -> Result<(), &'static str> {
    if c.enabled {
        endpoints(c)?;
    }
    Ok(())
}
impl Resolver {
    /// Keep locking synchronous. A panic in a previous task invalidates
    /// cached answers and timings, never the configured privacy policy.
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| {
            let mut s = poisoned.into_inner();
            *s = State {
                order: (0..self.servers.len()).collect(),
                generation: s.generation.wrapping_add(1),
                ..Default::default()
            };
            self.state.clear_poison();
            s
        })
    }

    /// Create an empty session. Invalid settings leave no upstream available.
    pub fn new(config: Doh, dial: Arc<Dial>) -> Self {
        let (servers, local) = endpoints(&config).unwrap_or_default();
        let order = (0..servers.len()).collect();
        let servers_missing = servers.is_empty();
        let line = if servers_missing {
            "Ошибка настройки DoH".into()
        } else {
            format!("{} · ожидание", servers[0].label)
        };
        Self {
            servers,
            local,
            config,
            dial,
            state: Mutex::new(State {
                order,
                available: servers_missing.then_some(false),
                line,
                ..Default::default()
            }),
            limit: Semaphore::new(64),
            probe_slot: Semaphore::new(1),
        }
    }
    /// Preferences that were applied when the session was created.
    pub fn config(&self) -> &Doh {
        &self.config
    }
    /// Block rules take priority over every resolver, including work DNS.
    pub fn blocked(&self, name: &str) -> bool {
        matches_domain(name.trim_end_matches('.'), &self.config.blocked)
    }

    /// Explicit private zones use their own endpoint, never a fallback.
    pub fn local_zone(&self, name: &str) -> bool {
        matches_domain(name.trim_end_matches('.'), &self.config.local_domains)
    }

    /// Discard expired records and return the current UI snapshot.
    pub fn status(&self) -> Status {
        let mut s = self.state();
        let now = Instant::now();
        s.entries.retain(|_, entry| {
            now.duration_since(entry.at).as_secs() < u64::from(entry.parsed.life)
        });
        Status {
            line: s.line.clone(),
            available: s.available,
            results: s.results.clone(),
            cached: s.entries.len(),
            log: s.log.iter().cloned().collect(),
            testing: self.probe_slot.available_permits() == 0,
        }
    }
    /// Forget answers and history, including pending cache writes.
    pub fn clear(&self) {
        let mut s = self.state();
        s.entries.clear();
        s.log.clear();
        s.generation = s.generation.wrapping_add(1);
    }
    /// Time an A lookup at each endpoint concurrently. A second probe is ignored.
    pub async fn probe(&self) {
        // Dropping the future also releases the slot on cancellation.
        let Ok(_probe) = self.probe_slot.try_acquire() else {
            return;
        };
        let Ok(query) = wire::query("example.com") else {
            return;
        };
        let mut probes = Vec::new();
        for (i, server) in self.servers.iter().chain(&self.local).enumerate() {
            let q = &query;
            probes.push(async move {
                let start = Instant::now();
                let ok = self
                    .request(server, q)
                    .await
                    .is_ok_and(|r| r.parsed.address.is_some());
                (i, server.label, ok.then(|| start.elapsed().as_millis()))
            });
        }
        let measured = futures_util::future::join_all(probes).await;
        let mut s = self.state();
        s.results = measured
            .iter()
            .map(|(_, l, t)| match t {
                Some(ms) => format!("{l} {ms} мс"),
                None => format!("{l} — нет ответа"),
            })
            .collect::<Vec<_>>()
            .join(" · ");
        if self.config.provider == "auto" {
            s.order.sort_by_key(|i| measured[*i].2.unwrap_or(u128::MAX));
        }
        if let Some(&i) = s.order.first() {
            s.available = Some(measured[i].2.is_some());
            s.line = if measured[i].2.is_some() {
                format!("{} · доступен", measured[i].1)
            } else {
                "Нет ответа DoH".into()
            };
        }
    }
    /// Accept only successful answers and name errors from one timed HTTPS request.
    async fn request(&self, server: &Server, q: &[u8]) -> io::Result<Entry> {
        let packet = timeout(Duration::from_secs(5), server.post(q, &*self.dial))
            .await
            .map_err(|_| failed())??;
        let parsed = wire::parse(q, &packet).ok_or_else(failed)?;
        if !matches!(packet[3] & 15, 0 | 3) {
            return Err(failed());
        }
        Ok(Entry {
            packet,
            parsed,
            at: Instant::now(),
        })
    }
    /// Resolve a host for a connection after routing has selected DoH.
    /// # Errors
    /// Returns an error if no usable IPv4 address is available.
    pub async fn lookup(&self, name: &str) -> io::Result<Ipv4Addr> {
        let q = wire::query(name)?;
        let answer = self.exchange(&q).await?;
        wire::parse(&q, &answer)
            .and_then(|p| p.address)
            .filter(|ip| !ip.is_unspecified())
            .ok_or_else(failed)
    }
    /// Answer a single DNS message, restoring its original transaction ID.
    /// # Errors
    /// Malformed input, unavailable routes, overload or upstream failure return an error.
    pub async fn exchange(&self, query: &[u8]) -> io::Result<Vec<u8>> {
        let question = Question::parse(query).ok_or_else(failed)?;
        let mut key = query.to_vec();
        key[..2].fill(0);
        let (generation, order) = {
            let mut state = self.state();
            if self.config.log {
                state.log.truncate(19);
                state.log.push_front(Lookup::new(&question));
            }
            if self.blocked(&question.name) {
                return Ok(question.error(query, 3));
            }
            if let Some(e) = state.entries.get(&key)
                && let Ok(elapsed) = u32::try_from(e.at.elapsed().as_secs())
                && elapsed < e.parsed.life
            {
                let mut r = e.packet.clone();
                age(&mut r, &e.parsed.ttls, elapsed);
                r[..2].copy_from_slice(&query[..2]);
                return Ok(r);
            }
            state.entries.remove(&key);
            (state.generation, state.order.clone())
        };
        let _permit = self.limit.try_acquire().map_err(|_| failed())?;
        let choices: Vec<_> = if self.local_zone(&question.name) {
            self.local.iter().collect()
        } else if is_local(&question.name) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Local DNS not configured",
            ));
        } else {
            order
                .iter()
                .take(if self.config.fallback { 2 } else { 1 })
                .map(|i| &self.servers[*i])
                .collect()
        };
        for server in choices {
            if let Ok(entry) = self.request(server, &key).await {
                let mut packet = entry.packet.clone();
                packet[..2].copy_from_slice(&query[..2]);
                let mut s = self.state();
                s.available = Some(true);
                s.line = format!(
                    "{} · {}",
                    server.label,
                    if server.proxy {
                        "через прокси"
                    } else {
                        "напрямую"
                    }
                );
                if entry.parsed.life > 0
                    && entry.packet.len() <= 4096
                    && key.len() <= 1024
                    && generation == s.generation
                {
                    if s.entries.len() >= 512 {
                        s.entries
                            .retain(|_, e| e.at.elapsed().as_secs() < u64::from(e.parsed.life));
                        if s.entries.len() >= 512
                            && let Some(k) = s.entries.keys().next().cloned()
                        {
                            s.entries.remove(&k);
                        }
                    }
                    s.entries.insert(key, entry);
                }
                return Ok(packet);
            }
        }
        let mut state = self.state();
        state.available = Some(false);
        state.line = "Ошибка DoH · DNS заблокирован".into();
        Err(failed())
    }
}

/// Check that a full response matches the question and has bounded records.
pub fn valid_response(q: &[u8], r: &[u8]) -> bool {
    wire::parse(q, r).is_some()
}
/// Whether the phone may substitute a virtual address for a usable A record.
pub fn has_ipv4(q: &[u8], r: &[u8]) -> bool {
    wire::parse(q, r)
        .and_then(|p| p.address)
        .is_some_and(|ip| !ip.is_unspecified())
}

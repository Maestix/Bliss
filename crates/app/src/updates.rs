//! bliss updating itself: the newest release on GitHub, the file for this
//! platform, and its checksum from the release's `SHA256SUMS.txt`.
//!
//! Shared by both programs, as `rule_sets.rs` is (the phone's engine
//! includes this file by `#[path]`). What either does with the file is its
//! own: the desktop on Windows puts the new `bliss.exe` where the running
//! one is and starts it (`replace_running`), the phone hands the APK to
//! Android's installer, and Linux only says a version is out — a `.deb`
//! lives where a user cannot write, and a replaced binary loses the
//! capability TUN needs.
//!
//! Asked for by the user on 29 November, with the repository public, so
//! nothing here needs a login. Nothing is installed without a click.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// The project's releases, newest first.
const RELEASES: &str = "https://api.github.com/repos/Maestix/bliss/releases?per_page=10";
/// The release's checksums, one `sha256sum` line per file.
const SUMS: &str = "SHA256SUMS.txt";
/// The list of releases is a few dozen KB; past this it is not GitHub's.
const MAX_LIST: u64 = 2 * 1024 * 1024;
const MAX_SUMS: u64 = 64 * 1024;
/// A release's file: the Windows exe was 20 MB and the APK 60 MB on
/// 28 November 2026. Read up to this and no further.
pub const MAX_PACKAGE: u64 = 256 * 1024 * 1024;
/// How long the release's words may be on screen.
const MAX_NOTES: usize = 1_500;
/// How often to look, by the wall clock.
pub const CHECK_EVERY: i64 = 6 * 3600;

/// Which file of a release is this program's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
    /// The phone's; the desktop never builds it.
    #[allow(dead_code)]
    Android,
}

impl Platform {
    /// The file the release workflow names for this platform under a tag
    /// (`.github/workflows/release.yml`, `bliss-v0.5.20-…`: the tag, `v`
    /// and all). Linux is told of the `.tar.gz`, though nothing is
    /// installed there.
    pub fn asset(self, tag: &str) -> String {
        match self {
            Self::Windows => format!("bliss-{tag}-windows-x86_64.exe"),
            Self::Linux => format!("bliss-{tag}-linux-x86_64.tar.gz"),
            Self::Android => format!("bliss-{tag}-android-arm64.apk"),
        }
    }

    /// Whether bliss puts the new version in place itself here.
    pub fn installs(self) -> bool {
        !matches!(self, Self::Linux)
    }

    /// The desktop this was built for.
    #[allow(dead_code)]
    pub fn this_desktop() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// A newer release, with what it takes to fetch this platform's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Available {
    pub version: String,
    /// The release's page, for a person to read or download from.
    pub page: String,
    /// What the release says about itself, cut to `MAX_NOTES`.
    pub notes: String,
    pub asset: String,
    pub size: u64,
    url: String,
    sums: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    #[serde(default)]
    size: u64,
    browser_download_url: String,
}

/// A version's numbers: `0.5.20`, or `v0.5.20`. A prerelease (`0.6.0-rc1`)
/// or anything else is none, and is never offered.
pub fn numbers(version: &str) -> Option<Vec<u64>> {
    let version = version.trim().strip_prefix('v').unwrap_or(version.trim());
    let parts: Vec<u64> = version
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    (!parts.is_empty()).then_some(parts)
}

/// Whether `candidate` comes after `current`, number by number: 0.5.10 is
/// after 0.5.9.
pub fn newer(candidate: &str, current: &str) -> bool {
    match (numbers(candidate), numbers(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// The newest release in GitHub's list that is newer than `current`, is
/// neither a draft nor a prerelease, and carries both this platform's file
/// and the checksums. None when there is no such release.
pub fn pick(list: &str, platform: Platform, current: &str) -> Result<Option<Available>, String> {
    let releases: Vec<ApiRelease> =
        serde_json::from_str(list).map_err(|_| "GitHub ответил не списком релизов".to_owned())?;
    let mut best: Option<(Vec<u64>, Available)> = None;
    for release in releases {
        if release.draft || release.prerelease || !newer(&release.tag_name, current) {
            continue;
        }
        let Some(numbers) = numbers(&release.tag_name) else {
            continue;
        };
        let version = numbers
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(".");
        let wanted = platform.asset(&release.tag_name);
        let file = release.assets.iter().find(|a| a.name == wanted);
        let sums = release.assets.iter().find(|a| a.name == SUMS);
        let (Some(file), Some(sums)) = (file, sums) else {
            continue;
        };
        if best.as_ref().is_some_and(|(seen, _)| *seen >= numbers) {
            continue;
        }
        let mut notes = release.body.unwrap_or_default().trim().to_owned();
        if notes.chars().count() > MAX_NOTES {
            notes = notes.chars().take(MAX_NOTES).collect::<String>() + "…";
        }
        best = Some((
            numbers,
            Available {
                version,
                page: release.html_url,
                notes,
                asset: file.name.clone(),
                size: file.size,
                url: file.browser_download_url.clone(),
                sums: sums.browser_download_url.clone(),
            },
        ));
    }
    Ok(best.map(|(_, available)| available))
}

/// The checksum `sha256sum` wrote for `file`: `<hex>  <name>`, or
/// `<hex> *<name>` in binary mode.
pub fn sum_for(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hex, name) = line.trim().split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        (name == file && hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hex.to_ascii_lowercase())
    })
}

/// The client every request here goes through: through the tunnel's SOCKS
/// port when `via` names one (with its login, the phone's), timed by
/// silence, and named — GitHub's API refuses a request with no User-Agent.
pub fn client(
    via: Option<(SocketAddr, Option<bliss_core::Login>)>,
) -> Result<reqwest::Client, String> {
    let builder = reqwest::Client::builder()
        .user_agent(concat!("bliss/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60));
    let builder = match via {
        Some((addr, login)) => {
            let proxy = reqwest::Proxy::all(format!("socks5h://{addr}"))
                .map_err(|_| "не удалось направить проверку через туннель".to_owned())?;
            builder.proxy(match login {
                Some(login) => proxy.basic_auth(&login.user, &login.pass),
                None => proxy,
            })
        }
        None => builder,
    };
    builder
        .build()
        .map_err(|_| "не удалось подготовить загрузку".to_owned())
}

/// Ask GitHub whether there is a release newer than `current` for `platform`.
pub async fn check(
    client: &reqwest::Client,
    platform: Platform,
    current: &str,
) -> Result<Option<Available>, String> {
    // A probe points this at a list of its own, as BLISS_PROFILE does the profile.
    let url = std::env::var("BLISS_RELEASES").unwrap_or_else(|_| RELEASES.to_owned());
    let list = read_small(client, &url, MAX_LIST).await?;
    pick(&String::from_utf8_lossy(&list), platform, current)
}

/// Fetch the release's file into `dir`, checked against its line in
/// `SHA256SUMS.txt`: the path of the whole, checked file, or why not.
/// Nothing is left behind on a failure.
pub async fn download(
    client: &reqwest::Client,
    available: &Available,
    dir: &Path,
    progress: impl Fn(u64, u64),
) -> Result<PathBuf, String> {
    let sums = read_small(client, &available.sums, MAX_SUMS).await?;
    let expected = sum_for(&String::from_utf8_lossy(&sums), &available.asset)
        .ok_or_else(|| format!("в {SUMS} нет строки для {}", available.asset))?;
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|e| format!("не удалось создать папку для загрузки: {e}"))?;
    let path = dir.join(&available.asset);
    let part = dir.join(format!("{}.part", available.asset));
    let result = async {
        let actual = fetch_to(client, &available.url, &part, available.size, &progress).await?;
        if actual != expected {
            return Err(
                "файл пришёл не тот, что в релизе: контрольная сумма не сошлась".to_owned(),
            );
        }
        tokio::fs::rename(&part, &path)
            .await
            .map_err(|e| format!("не удалось сохранить файл: {e}"))?;
        Ok(path)
    }
    .await;
    let _ = tokio::fs::remove_file(&part).await;
    result
}

/// A small body whole, no more than `limit` bytes of it.
async fn read_small(client: &reqwest::Client, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let response = client.get(url).send().await.map_err(describe)?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("GitHub ответил кодом {}", status.as_u16()));
    }
    let mut stream = response.bytes_stream();
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(describe)?;
        if body.len() as u64 + chunk.len() as u64 > limit {
            return Err("ответ GitHub оказался больше ожидаемого".to_owned());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Stream `url` into `to`, hashing as it arrives: its SHA-256 in hex.
async fn fetch_to(
    client: &reqwest::Client,
    url: &str,
    to: &Path,
    announced: u64,
    progress: &impl Fn(u64, u64),
) -> Result<String, String> {
    let response = client.get(url).send().await.map_err(describe)?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("GitHub ответил кодом {}", status.as_u16()));
    }
    let total = response.content_length().unwrap_or(announced);
    if total > MAX_PACKAGE {
        return Err(too_large());
    }
    let mut file = tokio::fs::File::create(to)
        .await
        .map_err(|e| format!("не удалось записать файл: {e}"))?;
    let mut hasher = Sha256::new();
    let mut stream = response.bytes_stream();
    let (mut got, mut told) = (0u64, 0u64);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(describe)?;
        got += chunk.len() as u64;
        if got > MAX_PACKAGE {
            return Err(too_large());
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("не удалось записать файл: {e}"))?;
        if got - told > 256 * 1024 {
            told = got;
            progress(got, total);
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("не удалось записать файл: {e}"))?;
    progress(got, total);
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn too_large() -> String {
    format!(
        "файл больше {} МБ — это не Bliss",
        MAX_PACKAGE / 1024 / 1024
    )
}

/// reqwest's own words name the URL; these are by kind.
fn describe(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "GitHub замолчал больше чем на минуту".to_owned()
    } else if e.is_connect() {
        "не удалось соединиться с GitHub".to_owned()
    } else {
        "загрузка оборвалась".to_owned()
    }
}

/// Put `new` where the running executable is and keep the running one
/// beside it as `<name>.old`, which the next start deletes
/// (`forget_the_old`): Windows lets a running program's file be renamed but
/// not replaced or deleted. The new file is renamed in when it is on the
/// same volume and copied otherwise. On a failure the running file goes
/// back where it was. The path the new version now has.
#[cfg(windows)]
pub fn replace_running(new: &Path) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("не нашёл свой файл: {e}"))?;
    replace(&exe, new)
}

/// `replace_running` for any file, so a test can do it to one of its own.
#[cfg_attr(not(windows), allow(dead_code))]
fn replace(exe: &Path, new: &Path) -> Result<PathBuf, String> {
    let old = old_beside(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| {
        format!(
            "не удалось подвинуть {}: {e} — папка может быть закрыта для записи",
            exe.display()
        )
    })?;
    let placed = std::fs::rename(new, exe).or_else(|_| std::fs::copy(new, exe).map(|_| ()));
    if let Err(e) = placed {
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::rename(&old, exe);
        return Err(format!("не удалось положить новую версию: {e}"));
    }
    let _ = std::fs::remove_file(new);
    Ok(exe.to_path_buf())
}

/// `bliss.exe.old` beside `bliss.exe`.
fn old_beside(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    exe.with_file_name(name)
}

/// Delete the version an update left beside this one, once it has ended.
#[allow(dead_code)]
pub fn forget_the_old() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_beside(&exe);
        if old.exists() {
            refresh_icons(&exe);
            match std::fs::remove_file(&old) {
                Ok(()) => tracing::info!("update: the version before it is gone"),
                Err(e) => tracing::debug!("update: {} stays for now: {e}", old.display()),
            }
        }
    }
}

/// Have Explorer draw this file's icon again. It keeps a picture of every
/// icon it has drawn, by path, so a desktop shortcut to `bliss.exe` went on
/// showing the old icon after an update put a file with a new one at the
/// same path — the user found it so with 0.5.23. Once per update, as the new
/// copy first starts.
#[cfg(windows)]
fn refresh_icons(exe: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_IDLIST, SHCNF_PATHW,
        SHChangeNotify,
    };
    let wide: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: a NUL-terminated path that outlives both calls, and no second
    // item; the second call takes no items at all.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            Some(wide.as_ptr().cast()),
            None,
        );
        SHChangeNotify(
            SHCNE_ASSOCCHANGED,
            SHCNF_IDLIST | SHCNF_FLUSHNOWAIT,
            None,
            None,
        );
    }
    tracing::info!("update: Explorer asked to draw the new icon");
}

#[cfg(not(windows))]
fn refresh_icons(_exe: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, files: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "tag_name": tag,
            "html_url": format!("https://github.example/releases/{tag}"),
            "body": format!("notes for {tag}"),
            "draft": false,
            "prerelease": tag.contains('-'),
            "assets": files.iter().map(|name| serde_json::json!({
                "name": name,
                "size": 1000,
                "browser_download_url": format!("https://github.example/{tag}/{name}"),
            })).collect::<Vec<_>>(),
        })
    }

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(newer("v0.5.10", "0.5.9"));
        assert!(newer("0.6.0", "0.5.20"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("0.5.20", "0.5.20"));
        assert!(!newer("0.5.19", "0.5.20"));
        assert!(
            !newer("0.6.0-rc1", "0.5.20"),
            "a prerelease is never offered"
        );
        assert!(!newer("latest", "0.5.20"));
    }

    /// The newest stable release that has this platform's file and the
    /// checksums; drafts, prereleases, older ones and ones missing a file are
    /// passed over, wherever they stand in the list.
    #[test]
    fn the_newest_usable_release_is_picked() {
        let list = serde_json::json!([
            release("v0.7.0-rc1", &["bliss-v0.7.0-rc1-windows-x86_64.exe", SUMS]),
            release("v0.6.1", &["bliss-v0.6.1-android-arm64.apk", SUMS]),
            release(
                "v0.6.0",
                &[
                    "bliss-v0.6.0-windows-x86_64.exe",
                    "bliss-v0.6.0-android-arm64.apk",
                    SUMS
                ]
            ),
            release("v0.5.21", &["bliss-v0.5.21-windows-x86_64.exe"]),
            release("v0.5.19", &["bliss-v0.5.19-windows-x86_64.exe", SUMS]),
        ])
        .to_string();

        let windows = pick(&list, Platform::Windows, "0.5.20").unwrap().unwrap();
        assert_eq!(windows.version, "0.6.0");
        assert_eq!(windows.asset, "bliss-v0.6.0-windows-x86_64.exe");
        assert_eq!(
            windows.url,
            "https://github.example/v0.6.0/bliss-v0.6.0-windows-x86_64.exe"
        );
        assert_eq!(windows.sums, "https://github.example/v0.6.0/SHA256SUMS.txt");
        assert_eq!(windows.notes, "notes for v0.6.0");

        let android = pick(&list, Platform::Android, "0.5.20").unwrap().unwrap();
        assert_eq!(android.version, "0.6.1");

        assert_eq!(pick(&list, Platform::Windows, "0.6.0").unwrap(), None);
        assert_eq!(pick(&list, Platform::Linux, "0.5.20").unwrap(), None);
        assert!(pick("<html>", Platform::Windows, "0.5.20").is_err());
    }

    #[test]
    fn a_checksum_is_found_by_its_file() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let sums = format!(
            "{a}  bliss-0.6.0-windows-x86_64.exe\n{b} *bliss-0.6.0-android-arm64.apk\nshort  other\n"
        );
        assert_eq!(sum_for(&sums, "bliss-0.6.0-windows-x86_64.exe"), Some(a));
        assert_eq!(
            sum_for(&sums, "bliss-0.6.0-android-arm64.apk"),
            Some("b".repeat(64))
        );
        assert_eq!(sum_for(&sums, "other"), None, "not a SHA-256");
        assert_eq!(
            sum_for(&sums, "bliss-0.6.0-windows"),
            None,
            "a whole name, not a part"
        );
    }

    /// The new file takes the running one's place and the running one stays
    /// beside it as `.old`; an `.old` from an update before is replaced.
    #[test]
    fn the_new_version_takes_the_place_of_the_running_one() {
        let dir = std::env::temp_dir().join(format!("bliss-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("downloads")).unwrap();
        let exe = dir.join("bliss.exe");
        let new = dir.join("downloads").join("bliss-0.6.0-windows-x86_64.exe");
        std::fs::write(&exe, "running").unwrap();
        std::fs::write(old_beside(&exe), "older still").unwrap();
        std::fs::write(&new, "new").unwrap();

        assert_eq!(replace(&exe, &new).unwrap(), exe);
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(
            std::fs::read_to_string(old_beside(&exe)).unwrap(),
            "running"
        );
        assert!(!new.exists());

        // A new file that is not there leaves the running one in its place.
        assert!(replace(&exe, &dir.join("missing")).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GitHub's list saved by hand (`BLISS_RELEASES_JSON`), read as the
    /// program reads it, from a machine whose own HTTP client cannot reach
    /// GitHub.
    #[test]
    #[ignore]
    fn a_saved_list_reads() {
        let path = std::env::var("BLISS_RELEASES_JSON").expect("BLISS_RELEASES_JSON");
        let list = std::fs::read_to_string(path).unwrap();
        for platform in [Platform::Windows, Platform::Android, Platform::Linux] {
            let found = pick(&list, platform, "0.0.1").unwrap().expect("a release");
            eprintln!(
                "{platform:?}: {} {} {} bytes",
                found.version, found.asset, found.size
            );
        }
    }

    /// The real list, read as the program reads it
    /// (`cargo test -p bliss -- --ignored real_releases`).
    #[tokio::test]
    #[ignore]
    async fn real_releases_read() {
        let client = client(None).unwrap();
        let found = check(&client, Platform::Windows, "0.0.1").await.unwrap();
        let found = found.expect("a release with a Windows file");
        eprintln!("{} {} {} bytes", found.version, found.asset, found.size);
        assert!(found.size > 1_000_000);
    }
}

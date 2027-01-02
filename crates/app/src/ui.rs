//! The window.
//!
//! Screen 1c from the mockups, wired to the engine, plus the connections table
//! that xray-core cannot supply. The system frame is off: the title bar here is
//! ours, as the design has it, which means the drag region and the three window
//! buttons are ours to implement too.
//!
//! CSS stays inside the subset both renderers handle (see
//! `docs/spike-1.0-renderer.md`): no `color-mix`, no `text-overflow`, and long
//! text trimmed in code. Today that costs nothing and it keeps the Blitz door
//! open.
//!
//! **Two rules about inline styles, both paid for in bugs.** Dioxus does not
//! simply write the `style` attribute: it records the properties the node
//! already has inline, writes the new string, and then puts back every property
//! the new string did not mention (`dioxus-interpreter-js`,
//! `setAttributeInner`, case `"style"`). Two consequences:
//!
//! 1. **A property that varies by state must never simply disappear** from the
//!    string, or it is restored and sticks forever. State belongs in a class.
//!    This is why the rail kept its accent bar on every item ever clicked.
//! 2. **No `var()` inside a shorthand whose longhands cannot resolve.** Such a
//!    value is a pending substitution, the longhands read back empty, and the
//!    restore loop writes those empties over the shorthand — destroying it.
//!    Applied repeatedly it alternates: this is the rounding that flickered
//!    between round and square on the rail.
//!
//! Which properties that second rule covers was measured rather than guessed,
//! by applying each one four times through a replica of the renderer's own
//! function. Unstable: `border-radius`, `background`, `border-right` and its
//! siblings. Stable: `background-color`, `box-shadow`, `color`, `font-family`
//! — and, unexpectedly, the `font:` shorthand itself, so splitting that one up
//! fixed nothing and is kept only for being clearer.
//!
//! Both of these only bite a style string that actually changes between
//! renders; a constant one is never rewritten. That is not something to lean
//! on, though — a later edit that interpolates one value into a previously
//! constant string would bring the bug back with no warning. So none of the
//! inline styles here carry an unstable shorthand, whether they change or not,
//! and `radius_literals_match_the_design_tokens` holds the mirrored numbers to
//! the tokens they came from.

use std::sync::LazyLock;

use base64::Engine as _;
use dioxus::desktop::tao::window::{Icon, Window};
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;

use crate::engine::{Command, Controller, Frame, Link, State};
use crate::labels::action_key;
use bliss_proto::{Action, ProxyMode};

mod achievements;
mod components;
mod connection;
mod dns;
mod forms;
mod routing;
mod servers;
mod settings;
mod subscriptions;
#[cfg(test)]
mod tests;
mod traffic;
mod vpn;

use achievements::Achievements;
use components::*;
use connection::{Connection, tones};
use forms::{CardDialog, ServerFormDialog};
use routing::Routing;
use servers::{Servers, favorites_first, reach_text, reach_tone};
use settings::Settings;
use subscriptions::Subscriptions;
use traffic::Connections;

#[cfg(target_os = "linux")]
#[path = "tray_linux.rs"]
mod tray_linux;
#[cfg(target_os = "linux")]
use tray_linux::Tray;

/// The mark alone, 96 px: at the head of the rail, and the window's icon and
/// the tray's off Windows, where there are no resources to take it from (on
/// Windows those are `bliss.ico`'s frame of the same size).
pub(crate) const MARK: &[u8] = include_bytes!("../assets/bliss-mark.png");

/// A second copy's asks to show the window (`instance.rs`), for `Tray` to take.
#[cfg(target_os = "linux")]
static RAISES: std::sync::Mutex<Option<Raises>> = std::sync::Mutex::new(None);

/// Whether something on this desktop draws tray icons, decided once at launch
/// (`tray_linux::host`). Without one a window hidden in the tray could not be
/// brought back by anything but starting bliss again, so it closes instead.
#[cfg(target_os = "linux")]
static TRAY_HOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The window, built hidden on Linux as dioxus-desktop builds it on Windows,
/// is to be shown once its page exists (`App`): every start but one in the
/// tray.
#[cfg(target_os = "linux")]
static SHOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A start in the tray on a desktop with no tray: the window opens minimized
/// instead, once its page exists (`App`), never before — rule 20 holds for
/// every webview here, whatever WebKitGTK would put up with.
#[cfg(target_os = "linux")]
static ICONIFY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The window's palette, type and radii — a calm neon; see theme.css.
const THEME: &str = include_str!("../assets/theme.css");
const APP_CSS: &str = include_str!("../assets/app.css");
/// The status card's night scene; see `.status-card` in app.css.
const SCENE: &[u8] = include_bytes!("../assets/status-card.jpg");
/// How app.css names the scene, for `STYLES` to replace.
const SCENE_URL: &str = "url(status-card.jpg)";
/// The cat asleep at the foot of the rail; see `.rail-cat` in app.css.
const RAIL_CAT: &[u8] = include_bytes!("../assets/rail-cat.jpg");
/// How app.css names the cat, for `STYLES` to replace.
const RAIL_CAT_URL: &str = "url(rail-cat.jpg)";
/// The bunny in the corner of the tray's menu; see `.tray-card` in app.css.
const TRAY_BUNNY: &[u8] = include_bytes!("../assets/tray-bunny.jpg");
/// How app.css names the bunny, for `STYLES` to replace.
const TRAY_BUNNY_URL: &str = "url(tray-bunny.jpg)";
/// How app.css names the mark at the head of the rail, for `STYLES` to replace.
const MARK_URL: &str = "url(bliss-mark.png)";
/// Comfortaa, subset to what the window draws; see the @font-face in theme.css.
const FONT: &[u8] = include_bytes!("../assets/comfortaa.woff2");
/// How theme.css names the font, for `THEME_STYLES` to replace.
const FONT_URL: &str = "url(comfortaa.woff2)";
/// Noto Color Emoji's country flags, the phone's: Windows draws a flag as
/// its two letters.
const FLAGS: &[u8] = include_bytes!("../assets/noto-flags.woff2");
const FLAGS_URL: &str = "url(noto-flags.woff2)";

/// The achievements' pictures (`crate::achievements`), each a class of its
/// own in `STYLES`: `.ach-pic-<name>`.
const ACHIEVEMENT_PICTURES: &[(&str, &[u8])] = &[
    ("bell", include_bytes!("../assets/achievements/bell.webp")),
    ("bow", include_bytes!("../assets/achievements/bow.webp")),
    (
        "cat_head",
        include_bytes!("../assets/achievements/cat_head.webp"),
    ),
    (
        "cat_moon",
        include_bytes!("../assets/achievements/cat_moon.webp"),
    ),
    (
        "cloud_heart",
        include_bytes!("../assets/achievements/cloud_heart.webp"),
    ),
    (
        "crying",
        include_bytes!("../assets/achievements/crying.webp"),
    ),
    ("cup", include_bytes!("../assets/achievements/cup.webp")),
    (
        "headphones",
        include_bytes!("../assets/achievements/headphones.webp"),
    ),
    ("heart", include_bytes!("../assets/achievements/heart.webp")),
    (
        "heart_plaid",
        include_bytes!("../assets/achievements/heart_plaid.webp"),
    ),
    (
        "heart_planet",
        include_bytes!("../assets/achievements/heart_planet.webp"),
    ),
    ("lying", include_bytes!("../assets/achievements/lying.webp")),
    (
        "moon_star",
        include_bytes!("../assets/achievements/moon_star.webp"),
    ),
    ("no", include_bytes!("../assets/achievements/no.webp")),
    ("paw", include_bytes!("../assets/achievements/paw.webp")),
    ("peek", include_bytes!("../assets/achievements/peek.webp")),
    (
        "planet",
        include_bytes!("../assets/achievements/planet.webp"),
    ),
    (
        "question",
        include_bytes!("../assets/achievements/question.webp"),
    ),
    ("scarf", include_bytes!("../assets/achievements/scarf.webp")),
    ("sleep", include_bytes!("../assets/achievements/sleep.webp")),
    (
        "teacup",
        include_bytes!("../assets/achievements/teacup.webp"),
    ),
];

/// A `url(...)` holding the file's bytes, so the file ships inside bliss.exe
/// the way the stylesheets do instead of having to sit next to it.
fn data_url(mime: &str, bytes: &[u8]) -> String {
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("url(data:{mime};base64,{data})")
}

/// app.css with its pictures inlined. Built once: encoding a picture on every
/// render would be work for nothing.
static STYLES: LazyLock<String> = LazyLock::new(|| {
    APP_CSS
        .replace(SCENE_URL, &data_url("image/jpeg", SCENE))
        .replace(RAIL_CAT_URL, &data_url("image/jpeg", RAIL_CAT))
        .replace(TRAY_BUNNY_URL, &data_url("image/jpeg", TRAY_BUNNY))
        .replace(MARK_URL, &data_url("image/png", MARK))
        + &ACHIEVEMENT_PICTURES
            .iter()
            .map(|(name, bytes)| {
                format!(
                    ".ach-pic-{name} {{ background-image: {} }}\n",
                    data_url("image/webp", bytes)
                )
            })
            .collect::<String>()
});

/// theme.css with the font inlined. Nothing is fetched: the window opens before
/// the tunnel, for people whose network may well block a font CDN.
static THEME_STYLES: LazyLock<String> = LazyLock::new(|| {
    THEME
        .replace(FONT_URL, &data_url("font/woff2", FONT))
        .replace(FLAGS_URL, &data_url("font/woff2", FLAGS))
});

/// The wrapper every screen sits in, so the fade-in has something to animate.
/// `min-width:0` so a line that must not wrap clips inside the screen instead
/// of stretching it past the window's edge.
const SCREEN: &str = "flex:1;min-height:0;min-width:0;display:flex;flex-direction:column";

/// How wide a digit's box is, in ems, for a number that changes while someone
/// is looking at it. `.figure` in app.css is the box; this is its width.
///
/// Comfortaa has no tabular figures. Every `font-variant-numeric:tabular-nums`
/// in this file has therefore never done anything: the property asks for a
/// `tnum` feature the file does not carry, and the font's digits run from 378
/// to 647 units of 1000 — a spread of 0.269em. At 14px the clock on the status
/// card moved the rest of its line by up to twenty pixels a second, which the
/// user reported as text hopping about. A digit centred in a box of the widest
/// digit's width *is* a tabular figure, so that is what `Ticking` draws.
///
/// The width itself lives in `.figure` in app.css, where a box belongs; this
/// is the measurement it has to keep up with, and a test holds the two
/// together.
#[cfg(test)]
const FIGURE_EM: &str = "0.65";
/// Soft pink, `--color-accent` in theme.css: what is on, chosen or clickable.
const ACCENT: &str = "var(--color-accent)";
const PROXY_TONE: &str = "#ee82c4";
/// Neutral-400: window controls and anything else that should recede.
const MUTED: &str = "#b5a9c4";
/// `--color-good`: a quick server, a rule that sends traffic direct.
const GOOD: &str = "#72cf9e";
/// `--color-bad`: a failure, a server that did not answer, a blocking rule.
const BAD: &str = "#e56b6f";
/// `--color-vpn`: the work VPN, and a rule that sends traffic through it.
const VPN_TONE: &str = "#7eb3ee";

// Status is carried by colour rather than by a word, so these are the only
// place the state is spelled out: border, outer glow, inner bloom. Connected is
// the accent with a soft glow, as in the mockup the theme came from; the glow
// is the whole "calm neon", and it stays faint on purpose.
const ON: (&str, &str, &str) = (ACCENT, "var(--ring-glow)", "var(--glow)");
// Starting gets violet rather than a premature pink: it is not connected yet.
const BUSY: (&str, &str, &str) = ("#a98ce8", "rgba(169,140,232,.26)", "rgba(169,140,232,.12)");
// Off is quiet rather than alarming: a tunnel someone turned off is not a problem.
const IDLE: (&str, &str, &str) = ("#766a88", "rgba(118,106,136,.16)", "rgba(118,106,136,.08)");
// A failure is the one state that asks to be looked at.
const FAILED: (&str, &str, &str) = (BAD, "rgba(229,107,111,.26)", "rgba(229,107,111,.12)");

// The spacing scale, which every screen keeps: 12px between any two cards —
// the rail and the screen beside it too, so a screen's left padding is 12px
// and its right 20px, the rail's own distance from the window's edge — 18px
// above and below, 16px inside a card, 12px inside a tile within a card. The
// cards had grown 14, 15, 18 and 20px of their own, side by side on one
// screen, and the rail stood 20px from everything; the user saw both.

/// A screen's heading row (every screen but the main one, which opens on its
/// cards): as tall as a heading with a button beside it, so the first card
/// starts at one height on every screen, and clear of the window's buttons
/// floating at its right end (`WindowControls`: 98px, 26px in from the edge,
/// and a 12px gap, less the screen's own 20px).
const SCREEN_HEAD: &str =
    "display:flex;align-items:baseline;gap:10px;min-height:34px;flex:none;padding-right:116px";
/// A screen's scrolling column. It reaches into the screen's right padding by
/// its scrollbar's width (9px, and 3px to spare), so its cards end where
/// every other screen's do rather than 9px short of them.
const SCROLL_COLUMN: &str =
    "flex:1;min-height:0;overflow-y:scroll;overflow-x:hidden;margin-right:-12px;padding-right:3px";

/// Whether the window is lent to the tray's menu rather than showing the
/// program, and the shape to give it back in (`into_menu`, `out_of_menu`).
static TRAY_MENU: GlobalSignal<bool> = Signal::global(|| false);
/// Whether the menu has had the focus yet. It closes when the focus goes, but
/// the first thing that arrives after it opens is the losing of the focus it
/// never had: shown from a click on the tray, the window is not the foreground
/// one, and it closed itself before it had been seen.
static MENU_HELD: GlobalSignal<bool> = Signal::global(|| false);
/// When it opened. Windows hands the focus around as a window appears, and a
/// menu that took the first loss of it for an answer closed before it was seen.
static MENU_OPENED: GlobalSignal<Option<std::time::Instant>> = Signal::global(|| None);
static NORMAL_SHAPE: GlobalSignal<Option<(i32, i32, u32, u32)>> = Signal::global(|| None);

/// Whether the page has let frames go by because nobody could see it, and so
/// has to be brought up to date before anyone can (`catch_up`). Not a signal:
/// nothing draws from it.
static BEHIND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Asks for the program's window to come back out of the tray, counting up
/// per ask; `Tray` shows it once the page has painted the program.
static BRING_BACK: GlobalSignal<u64> = Signal::global(|| 0);
/// Whether the connections screen is open. The table goes into the frame
/// while it is and the page can be seen; in the tray it is let go as well,
/// and asked for again on the way back (`catch_up`).
static TABLE_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The tray icon's tooltip. The icon is seen with the window in the tray,
/// which is when the page gets no frames; this is the one thing that still
/// follows them there, and a change of it re-runs `Tray` and nothing else.
static TOOLTIP: GlobalSignal<String> = Signal::global(String::new);

/// Keys that mean something anywhere in the window: Ctrl+V or Shift+Insert
/// adds whatever is on the clipboard, and Esc closes whatever is open.
///
/// Heard in the page itself. A key goes to whatever has focus, and with nothing
/// focused that is the document — outside every element rsx can put a handler
/// on, which is where the window is most of the time. Blitz runs no script, so
/// a Blitz build would need these keys some other way.
const KEY_LISTENER: &str = r#"
window.addEventListener("keydown", (event) => {
    if (event.key === "Tab") {
        const modal = document.querySelector("[data-modal]");
        if (!modal) return;
        const items = Array.from(modal.querySelectorAll("button, input, select, textarea, a[href], [tabindex]"))
            .filter(el => el.tabIndex >= 0 && !el.matches(":disabled") && el.getClientRects().length);
        const i = items.indexOf(document.activeElement);
        if (i < 0 || i === (event.shiftKey ? 0 : items.length - 1)) {
            event.preventDefault();
            items[event.shiftKey ? items.length - 1 : 0]?.focus();
        }
        return;
    }
    if (event.key === "Escape") {
        dioxus.send("escape");
        return;
    }
    // By position, not by letter: on a Russian layout the V key types "м".
    const paste = (event.ctrlKey && !event.altKey && !event.shiftKey && event.code === "KeyV")
        || (event.shiftKey && !event.ctrlKey && !event.altKey && event.code === "Insert");
    if (!paste || event.repeat) return;
    const target = event.target;
    const typing = target
        && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable);
    // A text box pastes into itself, and an open dialog is somebody's work.
    if (typing || document.querySelector("[data-modal]")) return;
    event.preventDefault();
    dioxus.send("paste");
});
await new Promise(() => {});
"#;

/// What the traffic chart says under the pointer: a guide, a dot on the sample
/// nearest it, and that sample's rate, from the chart's `data-rates` and
/// `data-labels`.
///
/// A script, placing them on every frame while the pointer is over the chart:
/// the samples glide out from under a pointer that holds still, which no
/// handler in rsx would hear, and only the page knows where the glide stands.
/// It writes custom properties and `data-hover` on `.chart`, to which rsx gives
/// no style and no such attribute, so no render takes them back. Only the
/// samples on the chart are read, not the one past each edge. Blitz runs no
/// script, and would show no readout.
const CHART_HOVER: &str = r#"
if (!window.blissChartHover) {
    window.blissChartHover = true;
    let pointer = null;
    let frame = 0;
    const matrix = (element) => {
        const transform = getComputedStyle(element).transform;
        return new DOMMatrixReadOnly(transform === "none" ? undefined : transform);
    };
    const hide = () => {
        pointer = null;
        for (const chart of document.querySelectorAll(".chart[data-hover]")) {
            chart.removeAttribute("data-hover");
        }
    };
    const draw = () => {
        frame = 0;
        if (!pointer) return;
        const under = document.elementFromPoint(pointer.x, pointer.y);
        const chart = under && under.closest(".chart");
        const layer = chart && chart.querySelector(".glide");
        const group = chart && chart.querySelector(".chart-scale");
        const tip = chart && chart.querySelector(".chart-tip");
        const rates = chart ? (chart.dataset.rates || "").split(",").map(Number) : [];
        const labels = chart ? (chart.dataset.labels || "").split("|") : [];
        if (!layer || !group || !tip || rates.length < 3) {
            hide();
            return;
        }
        const box = chart.getBoundingClientRect();
        const shift = matrix(layer).m41;
        const step = layer.offsetWidth / (rates.length - 1);
        const first = Math.ceil(-shift / step - 0.001);
        const last = Math.floor((box.width - shift) / step + 0.001);
        const k = Math.max(first, Math.min(last, Math.round((pointer.x - box.left - shift) / step)));
        const x = shift + k * step;
        // The group maps a KB/s to its height out of the chart's 100 units.
        const y = (1 + matrix(group).m22 * rates[k] / 1024 / 100) * layer.offsetHeight;
        tip.textContent = labels[k] || "";
        const tipX = x + 12 + tip.offsetWidth <= box.width ? x + 12 : x - 12 - tip.offsetWidth;
        const tipY = Math.max(0, Math.min(box.height - tip.offsetHeight, y - tip.offsetHeight - 10));
        chart.style.setProperty("--hover-x", x + "px");
        chart.style.setProperty("--hover-y", y + "px");
        chart.style.setProperty("--tip-x", tipX + "px");
        chart.style.setProperty("--tip-y", tipY + "px");
        chart.setAttribute("data-hover", "");
        frame = requestAnimationFrame(draw);
    };
    document.addEventListener("pointermove", (event) => {
        pointer = { x: event.clientX, y: event.clientY };
        if (!frame) frame = requestAnimationFrame(draw);
    }, { passive: true });
    document.documentElement.addEventListener("pointerleave", hide);
    window.addEventListener("blur", hide);
}
"#;

/// A second copy's asks to show the window: the activation token each came
/// with, if any.
pub type Raises = tokio::sync::mpsc::UnboundedReceiver<Option<String>>;

/// Open the window, or leave it in the tray: `--minimized` is what the session
/// passes when it starts bliss at sign-in and the settings ask for that.
///
/// Never returns: the event loop ends the process itself, after `LoopDestroyed`
/// — which is where the system proxy is put back on the way out. Code after
/// this call, which is where it used to be, never ran: «Выход» left the machine
/// pointed at a port nobody listened on until bliss next started.
pub fn launch(
    controller: Controller,
    minimized: bool,
    work_dir: std::path::PathBuf,
    raises: Option<Raises>,
) {
    #[cfg(target_os = "linux")]
    let tray = {
        if let Ok(mut held) = RAISES.lock() {
            *held = raises;
        }
        // A start in the tray is the one at sign-in, which can come before
        // the desktop's tray does: that one waits for it a while.
        let host = tray_linux::host(minimized);
        SHOW.store(!minimized || !host, std::sync::atomic::Ordering::Relaxed);
        ICONIFY.store(minimized && !host, std::sync::atomic::Ordering::Relaxed);
        if !host {
            tracing::info!(
                "no tray on this desktop: closing the window leaves Bliss, and a start \
                 in the tray opens minimized instead"
            );
        }
        TRAY_HOST.store(host, std::sync::atomic::Ordering::Relaxed);
        host
    };
    #[cfg(not(target_os = "linux"))]
    let tray = {
        let _ = raises;
        true
    };

    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("Bliss")
                // The design draws its own chrome, so Windows must not draw
                // any. Everything the frame used to do — drag, minimise,
                // maximise, close — is re-implemented in WindowControls and
                // DragStrip below.
                .with_decorations(false)
                .with_inner_size(LogicalSize::new(1040.0, 660.0))
                .with_min_inner_size(LogicalSize::new(880.0, 560.0))
                // Started in the tray, the window is simply never
                // shown. dioxus-desktop builds every window hidden and
                // shows it after the first render, so the webview is
                // created in the window Windows is happy with either
                // way; minimized instead, WebView2 refuses to be
                // created at all (rule 20 of AGENTS.md §6).
                //
                // On Linux dioxus builds it as asked, and bliss always asks
                // for hidden and shows it itself (`SHOW`): a page in a window
                // built visible applies each change on an animation frame,
                // which a hidden window never gets, and the whole program
                // stood still once it went into the tray (rule 27).
                .with_visible(!minimized && cfg!(not(target_os = "linux")))
                // Dioxus puts its own logo on any window built without one.
                .with_window_icon(app_icon(None)),
        )
        // The window is the program's, not a document's: its close
        // button and Alt+F4 put it in the tray, where bliss goes on
        // serving. Leaving is a deliberate act, from the tray (`Tray`).
        // A desktop with no tray has nowhere to put it, and there
        // closing the window is leaving.
        .with_close_behaviour(if tray {
            dioxus::desktop::WindowCloseBehaviour::WindowHides
        } else {
            dioxus::desktop::WindowCloseBehaviour::WindowCloses
        })
        // The clicks on the icon are answered here, not by Dioxus.
        .with_tray_icon_show_window_on_click(false)
        .with_on_window(|window, _| set_icons(&window, window.scale_factor()))
        // The last thing the event loop does before it ends the process.
        .with_custom_event_handler(move |event, _| {
            if let dioxus::desktop::tao::event::Event::LoopDestroyed = event
                && let Err(e) = bliss_core::sysproxy::leave(&work_dir)
            {
                tracing::error!("could not restore the system proxy on the way out: {e}");
            }
        });
    #[cfg(target_os = "linux")]
    let config = linux_config(config);
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(controller)
        .launch(App);
}

/// What Linux's webview needs said that Windows' does not.
///
/// - Dioxus's switch for WebKitGTK's GPU path changes the environment after
///   threads exist and sends every child to X11; `main` has made the same
///   choice already, first thing (`webkit_environment`).
/// - Without a folder of its own, WebKit keeps its data in
///   `~/.local/share/<program>` — which for bliss is the work dir. It goes
///   under the cache instead, named after the executable as WebView2's is.
/// - The window is shown before the page has loaded, unlike on Windows, so
///   its ground is the page's colour rather than a white flash.
#[cfg(target_os = "linux")]
fn linux_config(config: Config) -> Config {
    let stem = std::env::current_exe()
        .ok()
        .and_then(|path| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "bliss".to_owned());
    let mut config = config
        .with_disable_dma_buf_on_wayland(false)
        .with_background_color((0x14, 0x0f, 0x1d, 0xff));
    if let Some(base) = directories::BaseDirs::new() {
        config = config.with_data_directory(base.cache_dir().join(stem).join("webview"));
    }
    config
}

/// The icon build.rs compiles into bliss.exe (resource 1 in bliss.rc), with a
/// side in physical pixels, or at the system's default size.
#[cfg(windows)]
fn app_icon(side: Option<u32>) -> Option<Icon> {
    use dioxus::desktop::tao::dpi::PhysicalSize;
    use dioxus::desktop::tao::platform::windows::IconExtWindows;

    Icon::from_resource(1, side.map(|side| PhysicalSize::new(side, side)))
        .inspect_err(|e| tracing::warn!("could not load the application icon: {e}"))
        .ok()
}

/// The mark from the PNG built into the binary, whatever side is asked: X11
/// scales it, and a Wayland desktop takes the icon from the program's
/// `.desktop` entry rather than from the window.
#[cfg(not(windows))]
fn app_icon(_side: Option<u32>) -> Option<Icon> {
    dioxus::desktop::icon_from_memory(MARK)
        .inspect_err(|e| tracing::warn!("could not load the application icon: {e}"))
        .ok()
}

/// bliss's icon beside the clock, and what clicking it does.
///
/// Built here rather than through Dioxus's `init_tray_icon` because there is no
/// native menu to give it: Windows draws those in its own font and colours, and
/// bliss's own menu is this window in a compact shape (`into_menu`).
///
/// Its tooltip comes from `TOOLTIP`, not from the frame, so this runs only when
/// the words change, which is exactly when the shell has to be told (rule 17
/// of AGENTS.md §6) — and goes on running in the tray, where the page gets no
/// frames. The frame's signal is here to be brought up to date before the
/// window is shown (`catch_up`).
#[cfg(windows)]
#[component]
fn Tray(frame: Signal<Frame>) -> Element {
    use dioxus::desktop::trayicon::{
        MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    };

    let controller = use_context::<Controller>();
    let window = dioxus::desktop::use_window();
    // The engine's words, or, before its first frame, the ones in the frame
    // the page started with.
    let tooltip = match TOOLTIP() {
        words if words.is_empty() => tray_tooltip(&frame.peek()),
        words => words,
    };
    let side = icon_side(16.0, window.scale_factor());
    let icon = use_hook(|| {
        // No menu of Windows' own, and not only because it cannot be styled:
        // `TrackPopupMenu` runs a loop of its own inside the shell's message,
        // which holds up every event this window has to answer — including the
        // one that puts bliss's own menu on the screen. With a menu attached,
        // a right click opened that and nothing else ever happened.
        let mut builder = TrayIconBuilder::new().with_tooltip("Bliss");
        if let Some(mark) = tray_mark(side) {
            builder = builder.with_icon(mark);
        }
        builder
            .build()
            .inspect_err(|e| tracing::warn!("no tray icon: {e}"))
            .ok()
            .map(std::rc::Rc::new)
    });
    if let Some(icon) = &icon {
        let _ = icon.set_tooltip(Some(&tooltip));
    }

    // The menu is shown only once the page has painted it: shown cloaked, so
    // WebView2 paints into a window that is up, and uncloaked after the paint
    // (`cloaked`, `when_painted`; see `into_menu`).
    let showing = window.clone();
    use_effect(move || {
        use dioxus::desktop::tao::platform::windows::WindowExtWindows;
        if TRAY_MENU() {
            cloaked(&showing, true);
            showing.set_visible(true);
            let _ = showing.set_skip_taskbar(true);
            let showing = showing.clone();
            when_painted(move || {
                cloaked(&showing, false);
                // Esc, or another click, may have put it away meanwhile.
                if *TRAY_MENU.peek() {
                    showing.set_focus();
                }
            });
        }
    });

    // And the program, the same way, when it comes back out of the tray
    // (`out_of_the_tray`). The count says a new ask has come.
    let bringing = window.clone();
    let answered = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(0u64)));
    use_effect(move || {
        let asked = BRING_BACK();
        if asked == answered.get() {
            return;
        }
        answered.set(asked);
        // Gone into the menu meanwhile: the menu shows itself.
        if *TRAY_MENU.peek() {
            return;
        }
        cloaked(&bringing, true);
        bringing.set_visible(true);
        bringing.set_minimized(false);
        let window = bringing.clone();
        when_painted(move || {
            cloaked(&window, false);
            window.set_focus();
        });
    });

    let clicked = window.clone();
    let asking = controller.clone();
    dioxus::desktop::use_tray_icon_event_handler(move |event| {
        // On the release: a click is a press and a release, and both arrive.
        let TrayIconEvent::Click {
            button,
            button_state: MouseButtonState::Up,
            position,
            ..
        } = event
        else {
            return;
        };
        match button {
            // The left button is for the program itself.
            MouseButton::Left => {
                if TRAY_MENU() {
                    out_of_menu(&clicked, true);
                } else {
                    catch_up(&clicked, frame, &asking);
                    out_of_the_tray(&clicked);
                }
            }
            // The right one is for the menu — unless the program is already
            // open, in which case raising it is the useful answer and taking
            // its window away to make a menu of it would not be.
            MouseButton::Right => {
                if TRAY_MENU() {
                    out_of_menu(&clicked, false);
                } else if clicked.is_visible() {
                    catch_up(&clicked, frame, &asking);
                    out_of_the_tray(&clicked);
                } else {
                    // Up to date before the menu is drawn from it, in the
                    // same render that puts the menu on the page.
                    catch_up(&clicked, frame, &asking);
                    // Read now, not captured: this handler is made once,
                    // and the presets change under it.
                    let presets = frame.peek().routing.presets.len();
                    into_menu(&clicked, (position.x, position.y), presets);
                }
            }
            MouseButton::Middle => {}
        }
    });

    // Back from the taskbar, or anywhere else bliss did not bring it back
    // from itself: up to date at once rather than at the next frame.
    let restored = window.clone();
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        use dioxus::desktop::tao::event::{Event, WindowEvent};
        if let Event::WindowEvent {
            event: WindowEvent::Focused(true) | WindowEvent::Resized(_),
            ..
        } = event
            && seen(&restored)
        {
            catch_up(&restored, frame, &controller);
        }
    });

    // A menu closes when you look elsewhere — once it has been looked at.
    let unfocused = window.clone();
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        use dioxus::desktop::tao::event::{Event, WindowEvent};
        let Event::WindowEvent {
            event: WindowEvent::Focused(focused),
            ..
        } = event
        else {
            return;
        };
        if !TRAY_MENU() {
            return;
        }
        let settled =
            MENU_OPENED().is_some_and(|at| at.elapsed() > std::time::Duration::from_millis(250));
        if *focused {
            *MENU_HELD.write() = true;
        } else if MENU_HELD() && settled {
            out_of_menu(&unfocused, false);
        }
    });

    rsx! {}
}

/// Neither Windows nor Linux: no tray.
#[cfg(not(any(windows, target_os = "linux")))]
#[component]
fn Tray(frame: Signal<Frame>) -> Element {
    let _ = frame;
    rsx! {}
}

/// How tall the menu is with this many presets: its own shape, and a heading
/// and a line for each preset, four at most — more scroll (`.tray-presets`).
/// Grown rather than taken from the server list, which is what the menu was
/// made taller for.
#[cfg_attr(not(windows), allow(dead_code))]
fn menu_height(presets: usize) -> f64 {
    match presets {
        0 => MENU_SIZE.1,
        n => MENU_SIZE.1 + 37.0 + PRESET_LINE * n.min(PRESET_LINES) as f64,
    }
}

/// A preset's line in the menu, gap included, and how many show before the
/// list scrolls; `.tray-presets` in app.css is that tall, less the last gap.
#[cfg_attr(not(windows), allow(dead_code))]
const PRESET_LINE: f64 = 28.0;
#[cfg_attr(not(windows), allow(dead_code))]
const PRESET_LINES: usize = 4;

/// How big the tray's menu is, in logical pixels, and the smallest the program
/// itself may be — the menu has to undo that floor to fit.
///
/// Everything but the server list takes about 270px (Comfortaa's line is
/// 1.115em); the rest is the list's, up to `.tray-list`'s `max-height` in
/// app.css. At 372px that was three servers and a half, and the user asked for
/// more: 460px holds six and the edge of a seventh, which says it scrolls.
#[cfg_attr(not(windows), allow(dead_code))]
const MENU_SIZE: (f64, f64) = (300.0, 460.0);
const MIN_SIZE: (f64, f64) = (880.0, 560.0);

/// Lend the window to the tray's menu: small, above everything, out of the
/// taskbar, beside the icon, with the program's screen folded away under it.
#[cfg_attr(not(windows), allow(dead_code))]
fn into_menu(window: &dioxus::desktop::DesktopContext, near: (f64, f64), presets: usize) {
    use dioxus::desktop::tao::dpi::LogicalSize;

    if !TRAY_MENU() {
        let size = window.inner_size();
        if let Ok(at) = window.outer_position() {
            *NORMAL_SHAPE.write() = Some((at.x, at.y, size.width, size.height));
        }
    }
    *TRAY_MENU.write() = true;
    *MENU_HELD.write() = false;
    *MENU_OPENED.write() = Some(std::time::Instant::now());
    // Shaped out of sight, and shown by the effect in `Tray` once the page has
    // drawn the menu. Shown first, the window stood there for a frame holding
    // the whole program shrunk into 300 pixels.
    window.set_visible(false);
    window.set_always_on_top(true);
    // A menu has one shape. The window has no frame, but tao still lets a
    // borderless window be dragged by its edges while it is resizable (its
    // WM_NCHITTEST), and Win+Up maximizes anything with a maximize box — the
    // menu stretched either way. Both come back in `out_of_menu`.
    window.set_resizable(false);
    window.set_maximizable(false);
    window.set_min_inner_size(None::<LogicalSize<f64>>);
    let height = menu_height(presets);
    window.set_inner_size(LogicalSize::new(MENU_SIZE.0, height));
    window.set_outer_position(menu_corner(window, near, height));
}

/// Give the window back: the program's shape, and shown or away.
fn out_of_menu(window: &dioxus::desktop::DesktopContext, show: bool) {
    use dioxus::desktop::tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};

    *TRAY_MENU.write() = false;
    *MENU_HELD.write() = false;
    *MENU_OPENED.write() = None;
    // Out of sight before it changes shape. Given its size and place back while
    // still on screen, the window flashed the whole program in the middle of
    // the screen for a frame — on the way out of the menu and out of bliss.
    // And out of sight at once rather than faded, or the fade follows the
    // window to its new place (see `animated`).
    animated(window, false);
    window.set_visible(false);
    window.set_always_on_top(false);
    #[cfg(windows)]
    {
        use dioxus::desktop::tao::platform::windows::WindowExtWindows;
        let _ = window.set_skip_taskbar(false);
    }
    window.set_resizable(true);
    window.set_maximizable(true);
    window.set_min_inner_size(Some(LogicalSize::new(MIN_SIZE.0, MIN_SIZE.1)));
    if let Some((x, y, width, height)) = NORMAL_SHAPE() {
        window.set_inner_size(PhysicalSize::new(width, height));
        window.set_outer_position(PhysicalPosition::new(x, y));
    }
    // Back on for the program, which opens and minimizes the way windows do.
    animated(window, true);
    if show {
        out_of_the_tray(window);
    }
}

/// Let Windows animate the window's showing and hiding, or not.
///
/// Under the frame bliss draws, the window keeps a caption style (tao keeps
/// it, for the shadow and for snapping), so Windows fades it out when it is
/// hidden — and the fade follows the window. `out_of_menu` hides the menu and
/// gives the window back the program's place in the same breath, so the
/// fading menu flashed wherever the program stands, the top-left corner for a
/// bliss started in the tray; the user saw it on every click away from the
/// menu. Hidden with the fade off, the menu goes at once, the way a menu does.
#[cfg(windows)]
fn animated(window: &dioxus::desktop::DesktopContext, on: bool) {
    use dioxus::desktop::tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};

    // A Win32 BOOL, four bytes: true turns the animations off.
    let off = i32::from(!on);
    // SAFETY: the handle is this window's own and lives as long as its
    // context; the value is the four bytes the attribute is documented to take.
    let set = unsafe {
        DwmSetWindowAttribute(
            HWND(window.hwnd() as *mut core::ffi::c_void),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const off).cast(),
            size_of::<i32>() as u32,
        )
    };
    if let Err(e) = set {
        tracing::debug!("window animations not switched: {e}");
    }
}

#[cfg(not(windows))]
fn animated(_window: &dioxus::desktop::DesktopContext, _on: bool) {}

/// Keep a shown window off the screen, or let the screen show it.
///
/// A cloaked window is up — shown, sized, given its paints — and DWM simply
/// leaves it out of the picture. What the screen shows when the cloak comes
/// off is then the page as WebView2 painted it while cloaked, never what it
/// presented before it was hidden (`when_painted`).
#[cfg(windows)]
fn cloaked(window: &dioxus::desktop::DesktopContext, on: bool) {
    use dioxus::desktop::tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};

    // A Win32 BOOL, four bytes.
    let cloak = i32::from(on);
    // SAFETY: the handle is this window's own and lives as long as its
    // context; the value is the four bytes the attribute is documented to take.
    let set = unsafe {
        DwmSetWindowAttribute(
            HWND(window.hwnd() as *mut core::ffi::c_void),
            DWMWA_CLOAK,
            (&raw const cloak).cast(),
            size_of::<i32>() as u32,
        )
    };
    if let Err(e) = set {
        tracing::debug!("window not {}cloaked: {e}", if on { "" } else { "un" });
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
fn cloaked(_window: &dioxus::desktop::DesktopContext, _on: bool) {}

/// Put the menu by the icon and keep it on the screen the pointer is on: a
/// menu half off the edge is worse than one a little away from the click.
#[cfg_attr(not(windows), allow(dead_code))]
fn menu_corner(
    window: &dioxus::desktop::DesktopContext,
    near: (f64, f64),
    height: f64,
) -> dioxus::desktop::tao::dpi::PhysicalPosition<i32> {
    use dioxus::desktop::tao::dpi::PhysicalPosition;

    let scale = window.scale_factor();
    let (width, height) = ((MENU_SIZE.0 * scale) as i32, (height * scale) as i32);
    let (x, y) = (near.0 as i32, near.1 as i32);
    let screen = window
        .available_monitors()
        .find(|monitor| {
            let at = monitor.position();
            let size = monitor.size();
            (at.x..at.x + size.width as i32).contains(&x)
                && (at.y..at.y + size.height as i32).contains(&y)
        })
        .or_else(|| window.current_monitor());
    let Some(screen) = screen else {
        return PhysicalPosition::new(x - width / 2, y - height - 12);
    };
    let at = screen.position();
    let size = screen.size();
    let margin = (12.0 * scale) as i32;
    let left = (x - width / 2).clamp(at.x + margin, at.x + size.width as i32 - width - margin);
    // Above the pointer, which is over the tray; below it if there is no room.
    let above = y - height - margin;
    let top = if above >= at.y + margin {
        above
    } else {
        (y + margin).min(at.y + size.height as i32 - height - margin)
    };
    PhysicalPosition::new(left, top)
}

/// Put the menu away, whatever was chosen in it.
fn close_menu() {
    out_of_menu(&dioxus::desktop::window(), false);
}

/// Set once the new version has been started, so it is started once.
static RESTARTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Start the version an update put in place and leave. It waits for this
/// one to let go of the window (`--after-update`), which it does as it
/// ends; leaving is «Выход», so the system proxy goes back first.
fn restart_into(exe: &std::path::Path, window: &dioxus::desktop::DesktopContext) {
    match std::process::Command::new(exe)
        .arg(crate::AFTER_UPDATE)
        .spawn()
    {
        Ok(_) => {
            tracing::info!("update: the new version has started; leaving");
            quit(window);
        }
        Err(e) => {
            // The new file is in place: the next start is the new version.
            tracing::error!("update: could not start {}: {e}", exe.display());
        }
    }
}

/// End the program. The window hides when it closes, so leaving has to say
/// otherwise first; then it is the last window, and that ends the program.
fn quit(window: &dioxus::desktop::DesktopContext) {
    // Away first: closing while the menu was up put the window back into its
    // full shape on the way out, which is a flash of the program at the centre
    // of the screen as bliss leaves.
    *TRAY_MENU.write() = false;
    window.set_visible(false);
    window.set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowCloses);
    window.close();
}

/// Leave as «Выход» does when asked to by a signal: SIGTERM, which ends
/// every program of a session as it closes, SIGHUP, and SIGINT from a
/// terminal. Unheard, a signal ended the process where it stood, nothing put
/// the proxy back, and the next session started on bliss's dead port. glib
/// hears them on this thread, between two events, and the window closes as
/// the last one does: `LoopDestroyed` puts the settings back.
#[cfg(target_os = "linux")]
fn leave_on_signals(window: &dioxus::desktop::DesktopContext) {
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        let window = window.clone();
        gtk::glib::unix_signal_add_local(signal, move || {
            tracing::info!("signal {signal}: leaving");
            window.set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowCloses);
            window.close();
            gtk::glib::ControlFlow::Continue
        });
    }
}

/// The mark out of bliss.exe's own resources, at the size the tray draws.
#[cfg(windows)]
fn tray_mark(side: u32) -> Option<dioxus::desktop::trayicon::Icon> {
    dioxus::desktop::trayicon::Icon::from_resource(1, Some((side, side)))
        .inspect_err(|e| tracing::warn!("could not load the tray icon: {e}"))
        .ok()
}

/// Whether anyone can see the page: the program's window on the screen, or
/// the tray's menu. A window behind others still counts; there is no cheap
/// way to know it is covered.
fn seen(window: &dioxus::desktop::DesktopContext) -> bool {
    *TRAY_MENU.peek() || (window.is_visible() && !window.is_minimized())
}

/// Bring a page that let frames go by up to date, before whatever is about to
/// show it does, and let WebView2 have its memory back.
fn catch_up(
    window: &dioxus::desktop::DesktopContext,
    mut frame: Signal<Frame>,
    controller: &Controller,
) {
    if BEHIND.swap(false, std::sync::atomic::Ordering::Relaxed) {
        wake(window, controller);
        frame.set(controller.frame());
    }
}

/// Undo what going out of sight did: WebView2's memory, and the table if its
/// screen is open. The table arrives a moment later, through the engine.
fn wake(window: &dioxus::desktop::DesktopContext, controller: &Controller) {
    rest(window, false);
    if TABLE_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
        controller.send(Command::Table(true));
    }
}

/// Let WebView2 give memory back while nobody can see the page, and ask for
/// it again when somebody can.
///
/// Microsoft's switch for an app that has gone inactive: its scripts go on
/// running — the tray's menu and the keys need them — and the browser
/// processes trim what they hold. Only a hint, and it lasts until it is
/// changed back, which `catch_up` and the frame loop do. It needs WebView2
/// 114 or later; an older one ignores it.
#[cfg(windows)]
fn rest(window: &dioxus::desktop::DesktopContext, idle: bool) {
    use dioxus::desktop::wry::{MemoryUsageLevel, WebViewExtWindows};
    let level = if idle {
        MemoryUsageLevel::Low
    } else {
        MemoryUsageLevel::Normal
    };
    if let Err(e) = window.webview.set_memory_usage_level(level) {
        tracing::debug!("webview memory level not changed: {e}");
    }
}

#[cfg(not(windows))]
fn rest(_window: &dioxus::desktop::DesktopContext, _idle: bool) {}

/// Bring the window back out of the tray.
///
/// From hidden, it is shown once the page has painted the program, by the
/// effect in `Tray` (`BRING_BACK`): shown at once, it stood for a frame with
/// whatever was painted last — the tray's menu, or the program in the menu's
/// shape. Already on the screen, or minimized, it shows the program as it is,
/// and is raised at once.
fn out_of_the_tray(window: &dioxus::desktop::DesktopContext) {
    // Linux shows and raises in one call, and has no cloak to paint under
    // (`tray_linux::present`).
    #[cfg(target_os = "linux")]
    {
        tray_linux::present(window, None);
        return;
    }
    #[allow(unreachable_code)]
    if window.is_visible() {
        window.set_minimized(false);
        window.set_focus();
    } else {
        *BRING_BACK.write() += 1;
    }
}

/// Answers once the page has painted what the last render put on it: the
/// first animation frame after a render comes before the paint that shows
/// it, the second after. Within 150ms whatever happens, so a page that is not
/// painting cannot keep the window away.
#[cfg_attr(not(windows), allow(dead_code))]
const PAINTED: &str = r#"
let answered = false;
const answer = () => {
    if (!answered) {
        answered = true;
        dioxus.send(true);
    }
};
let frames = 0;
const tick = () => {
    frames += 1;
    if (frames >= 4) {
        answer();
    } else {
        requestAnimationFrame(tick);
    }
};
requestAnimationFrame(tick);
setTimeout(answer, 200);
"#;

/// Do `then` once the page has painted (`PAINTED`).
///
/// Measured on 1 October by grabbing the screen under the tray's menu as it
/// appeared: for its first 10 to 70ms it was the program, cut to the menu's
/// shape, in every one of ten openings, in this build and in the one before
/// it. The render is Dioxus's, the paint is WebView2's and comes later, and
/// a window shown in between shows whatever was presented last. Waiting for
/// the paint alone was not enough: a hidden window's paints are not
/// presented, so the menu's first opening still showed the program. The
/// window is shown cloaked, painted into, and uncloaked here.
#[cfg_attr(not(windows), allow(dead_code))]
fn when_painted(then: impl FnOnce() + 'static) {
    let mut painted = document::eval(PAINTED);
    spawn(async move {
        let _ = painted.recv::<bool>().await;
        then();
    });
}

/// The tray's menu: the window itself, small, beside the icon.
///
/// Not a menu of Windows' own — those are drawn in the system's font and
/// colours, and this one is the program, in the program's look. Every item
/// gives the window back as it acts (`close_menu`), the way a menu closes.
#[component]
fn TrayMenu(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let on = frame.state.is_on();
    let (tone, outer, inner) = tones(frame.state);
    let chosen = frame.proxy_mode;
    let drifted = frame.routing.drifted;
    let presets: Vec<(String, bool)> = frame
        .routing
        .presets
        .iter()
        .map(|name| {
            let current = frame.routing.current_preset.as_deref() == Some(name.as_str());
            (name.clone(), current)
        })
        .collect();

    rsx! {
        div { class: "tray-card",
            div { style: "display:flex;align-items:center;gap:11px",
                div {
                    class: "ring",
                    style: "width:38px;height:38px;flex:none;border-radius:50%;display:grid;\
                            place-items:center;border-width:1px;border-style:solid;border-color:{tone};\
                            box-shadow:0 0 18px {outer}, inset 0 0 10px {inner}",
                    title: if on { "Отключить" } else { "Подключить" },
                    onclick: {
                        let controller = controller.clone();
                        move |_| controller.send(Command::Toggle { was_on: on })
                    },
                    crate::icons::Heart { size: 19, color: tone, filled: on }
                }
                div { style: "min-width:0;display:flex;flex-direction:column;gap:2px",
                    span {
                        style: "font:700 15px/1.1 var(--font-heading);color:{tone}",
                        "{frame.connection_label()}"
                    }
                    span {
                        style: "font-size:var(--text-small);color:var(--color-neutral-500);\
                                min-width:0;overflow:hidden;white-space:nowrap",
                        "{elide(&frame.server_tag, 26)}"
                    }
                }
            }

            div { class: "tray-sep" }
            span { class: "tray-head", "Серверы" }
            div { class: "tray-list",
                for (index, server) in favorites_first(&frame.servers) {
                    div {
                        key: "{index}",
                        // Marked by class, as everywhere else here: an inline
                        // property that comes and goes is restored and sticks.
                        class: if server.current { "srv current" } else { "srv" },
                        style: "display:flex;align-items:center;gap:8px;padding:6px 8px;\
                                border-radius:4px",
                        onclick: {
                            let controller = controller.clone();
                            move |_| {
                                controller.send(Command::Select(index));
                                close_menu();
                            }
                        },
                        span {
                            style: "flex:1;min-width:0;overflow:hidden;white-space:nowrap;\
                                    font-size:var(--text-small)",
                            "{elide(&server.tag, 22)}"
                        }
                        span {
                            style: "font-size:var(--text-small);color:{reach_tone(server)}",
                            "{reach_text(server)}"
                        }
                    }
                }
            }

            if !presets.is_empty() {
                div { class: "tray-sep" }
                span { class: "tray-head", "Пресеты правил" }
                div { class: "tray-presets",
                    for (name, current) in presets {
                        div {
                            key: "{name}",
                            class: if current { "act choice on" } else { "act choice" },
                            style: "display:flex;align-items:center;gap:9px;padding:5px 8px;\
                                    border-radius:4px;font-size:var(--text-small);color:{choice_tint(current)}",
                            onclick: {
                                let controller = controller.clone();
                                let name = name.clone();
                                move |_| {
                                    controller.send(Command::ApplyPreset(name.clone()));
                                    close_menu();
                                }
                            },
                            div {
                                style: "width:11px;height:11px;flex:none;border-radius:50%;\
                                        box-shadow:inset 0 0 0 1px {choice_ring(current)};\
                                        display:grid;place-items:center",
                                if current {
                                    div {
                                        style: "width:5px;height:5px;border-radius:50%;\
                                                background-color:var(--color-accent)",
                                    }
                                }
                            }
                            span { style: "min-width:0;overflow:hidden;white-space:nowrap", "{name}" }
                            if current && drifted {
                                span {
                                    title: "Правила сдвинулись с этого пресета",
                                    style: "width:5px;height:5px;flex:none;border-radius:50%;\
                                            background-color:#a98ce8",
                                }
                            }
                        }
                    }
                }
            }

            div { class: "tray-sep" }
            span { class: "tray-head", "Системный прокси" }
            div { style: "display:flex;flex-direction:column;gap:2px",
                for mode in [ProxyMode::Unchanged, ProxyMode::Set, ProxyMode::Clear] {
                    div {
                        key: "{mode.key()}",
                        class: if mode == chosen { "act choice on" } else { "act choice" },
                        style: "display:flex;align-items:center;gap:9px;padding:5px 8px;\
                                border-radius:4px;font-size:var(--text-small);color:{choice_tint(mode == chosen)}",
                        onclick: {
                            let controller = controller.clone();
                            move |_| {
                                controller.send(Command::Proxy(mode));
                                close_menu();
                            }
                        },
                        div {
                            style: "width:11px;height:11px;flex:none;border-radius:50%;\
                                    box-shadow:inset 0 0 0 1px {choice_ring(mode == chosen)};\
                                    display:grid;place-items:center",
                            if mode == chosen {
                                div {
                                    style: "width:5px;height:5px;border-radius:50%;\
                                            background-color:var(--color-accent)",
                                }
                            }
                        }
                        "{mode.label()}"
                    }
                }
            }

            div { class: "tray-sep tray-foot" }
            div { style: "display:flex;gap:8px",
                div {
                    class: "act tray-act",
                    onclick: move |_| out_of_menu(&dioxus::desktop::window(), true),
                    "Открыть"
                }
                div {
                    class: "act tray-act",
                    onclick: move |_| quit(&dioxus::desktop::window()),
                    "Выход"
                }
            }
        }
    }
}

impl Frame {
    fn tun_issue(&self) -> Option<&str> {
        self.tun
            .problem
            .as_deref()
            .filter(|_| self.state == State::Running && self.tun.on && !self.tun.carrying)
    }

    fn connection_label(&self) -> &'static str {
        if self.tun_issue().is_some() {
            "Ошибка TUN"
        } else if self.blocked && self.state == State::Running {
            "Блокировка"
        } else {
            self.state.label()
        }
    }
}

/// What the icon says when the pointer rests on it: the state, and the server
/// it is about. Not the rates — they change twice a second, these words are
/// read only while the pointer is on the icon, and every change is a call into
/// the shell.
fn tray_tooltip(frame: &Frame) -> String {
    match frame.server_tag.as_str() {
        "" => format!("Bliss — {}", frame.connection_label()),
        tag => format!("Bliss — {} · {tag}", frame.connection_label()),
    }
}

/// The frames of `assets/bliss.ico` a window icon is drawn from. The file's two
/// larger frames are Explorer's, for its large views.
const MARK_FRAMES: [u32; 13] = [16, 20, 24, 28, 32, 36, 40, 48, 56, 64, 72, 80, 96];

/// The side to ask for, for an icon `at_100` px across at 100% scale.
///
/// Rounded down to a frame the file has. Given a side it has no frame for,
/// `LoadImageW` resizes the nearest one, which above 300% can be one of
/// Explorer's large frames.
fn icon_side(at_100: f64, scale: f64) -> u32 {
    let want = (at_100 * scale).round() as u32;
    MARK_FRAMES
        .into_iter()
        .rev()
        .find(|&side| side <= want)
        .unwrap_or(MARK_FRAMES[0])
}

/// Sets the window's icons at the sizes a monitor of this scale draws.
///
/// The builder's copy only keeps Dioxus from installing its logo. It is loaded
/// before the event loop makes the process DPI-aware, at the default 32 px, and
/// set as the small icon with no large one; nobody sees it, because the window
/// is built hidden and this runs before it is shown. Called for the monitor the
/// window is built on, and by `WindowIcons` whenever the scale changes.
fn set_icons(window: &Window, scale: f64) {
    // The shell's small and large icons are 16 and 32 px at 100%.
    if let Some(small) = app_icon(Some(icon_side(16.0, scale))) {
        window.set_window_icon(Some(small));
    }
    #[cfg(windows)]
    if let Some(large) = app_icon(Some(icon_side(32.0, scale))) {
        use dioxus::desktop::tao::platform::windows::WindowExtWindows;
        window.set_taskbar_icon(Some(large));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Connection,
    Servers,
    Traffic,
    Subscriptions,
    Routing,
    Dns,
    Achievements,
    Settings,
}

impl Screen {
    fn key(self) -> &'static str {
        match self {
            Self::Connection => "connection",
            Self::Servers => "servers",
            Self::Traffic => "traffic",
            Self::Subscriptions => "subscriptions",
            Self::Routing => "routing",
            Self::Dns => "dns",
            Self::Achievements => "achievements",
            Self::Settings => "settings",
        }
    }
}

/// The lower card on the connection screen holds two things, not one.
///
/// Tabs rather than more sidebar destinations: both are about the connection
/// you have right now, so they belong next to it. The server list was a third
/// tab, until it got a screen of its own (`Servers`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Traffic,
    Actions,
}

impl Tab {
    fn key(self) -> &'static str {
        match self {
            Self::Traffic => "traffic",
            Self::Actions => "actions",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Traffic => "Трафик",
            Self::Actions => "Действия",
        }
    }
}

#[component]
fn App() -> Element {
    let controller = use_context::<Controller>();
    let mut frame = use_signal(|| controller.frame());
    let screen = use_signal(|| Screen::Connection);
    let tab = use_signal(|| Tab::Traffic);
    let window = dioxus::desktop::use_window();

    // The engine pushes; we never poll. A watch notification needs no timer, so
    // this works regardless of which executor is under the renderer.
    //
    // The controller is captured from the render scope rather than fetched
    // inside the closure: use_context is a hook, and hooks may only be called
    // while rendering.
    //
    // A frame nobody can see is not drawn. The window spends most of its life
    // in the tray, and drawing there cost as much as anything bliss did: every
    // frame rebuilt the page, and WebView2 laid it out and painted it into a
    // window that was not on the screen. The tray icon's tooltip still follows
    // (`TOOLTIP`), and whatever brings the window back draws the latest frame
    // first (`catch_up`); gone out of sight, WebView2 is told it may give
    // memory back (`rest`).
    let watcher = controller.clone();
    let watching = window.clone();
    use_future(move || {
        let mut controller = watcher.clone();
        let window = watching.clone();
        async move {
            loop {
                controller.changed().await;
                // The new version is in place: start it and leave as «Выход»
                // does, so the proxy goes back before it starts. Once.
                if let crate::engine::UpdatePhase::Ready(exe) =
                    controller.read(|f| f.update.phase.clone())
                    && !RESTARTING.swap(true, std::sync::atomic::Ordering::Relaxed)
                {
                    restart_into(&exe, &window);
                }
                let words = controller.read(tray_tooltip);
                if *TOOLTIP.peek() != words {
                    *TOOLTIP.write() = words;
                }
                // The tray's own menu on Linux, which is wanted most while
                // the page gets no frames.
                #[cfg(target_os = "linux")]
                {
                    let model = controller.read(tray_linux::model);
                    if *tray_linux::MODEL.peek() != model {
                        *tray_linux::MODEL.write() = model;
                    }
                }
                if seen(&window) {
                    if BEHIND.swap(false, std::sync::atomic::Ordering::Relaxed) {
                        wake(&window, &controller);
                    }
                    frame.set(controller.frame());
                } else if !BEHIND.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    rest(&window, true);
                    if TABLE_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
                        controller.send(Command::Table(false));
                    }
                }
            }
        }
    });

    // See KEY_LISTENER.
    let keys = controller.clone();
    use_future(move || {
        let controller = keys.clone();
        async move {
            let mut listener = document::eval(KEY_LISTENER);
            while let Ok(key) = listener.recv::<String>().await {
                match key.as_str() {
                    // Whatever is there goes to the engine, which says what it
                    // made of it; an empty clipboard is an answer too.
                    "paste" => controller.send(Command::Import {
                        text: Link(crate::clipboard::paste().await.unwrap_or_default()),
                        from_form: false,
                    }),
                    "escape" => {
                        // The tray's menu is the outermost thing open, if it is.
                        if TRAY_MENU() {
                            out_of_menu(&dioxus::desktop::window(), false);
                        }
                        traffic::close_menus();
                        routing::close_editor();
                        subscriptions::close_editor();
                        forms::close_editor();
                        controller.send(Command::CloseCard);
                    }
                    _ => {}
                }
            }
        }
    });

    // See CHART_HOVER.
    use_hook(|| {
        let _ = document::eval(CHART_HOVER);
    });

    // The window on Linux, now that the page is there: shown, unless it
    // starts in the tray, and minimized where there is no tray to start in
    // (`SHOW`, `ICONIFY`). Shown through tao, which shows what GTK packed
    // into it too; a window GTK alone shows stays empty.
    #[cfg(target_os = "linux")]
    {
        let shown = window.clone();
        use_effect(move || {
            if SHOW.swap(false, std::sync::atomic::Ordering::Relaxed) {
                shown.set_visible(true);
                if ICONIFY.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    shown.set_minimized(true);
                }
            }
        });
        let leaving = window.clone();
        use_hook(move || leave_on_signals(&leaving));
    }

    let prefs = LOOK();
    let palette = ["rose", "lilac", "mint"][prefs.palette];
    let density = if prefs.compact { "compact" } else { "regular" };
    let live = frame;
    let frame = frame();

    rsx! {
        Styles {}
        WindowIcons {}
        WindowZoom {}
        Tray { frame: live }
        ToastLine { toast: toast_shown(frame.toast.clone(), TRAY_MENU()) }
        if !TRAY_MENU() {
            if let Some(card) = frame.card.clone() {
                CardDialog { card }
            }
            ServerFormDialog { saved: frame.saved.clone() }
        }
        if TRAY_MENU() {
            TrayMenu { frame: frame.clone() }
        }
        // The rail and the screen side by side, reaching the window's top;
        // the window's buttons and the strip it is dragged by float over
        // them. Folded away by class while the tray has the window: an
        // inline `display` would be restored and stick.
        div {
            class: if TRAY_MENU() { "shell folded".to_string() } else { format!("shell {palette} {density}") },
            // `display` is in `.shell`, not here: an inline property outranks
            // every class rule, and the tray's menu folds this away by class.
            style: "position:relative;width:100vw;height:100vh;flex-direction:column;\
                    background-color:var(--color-bg);overflow:hidden;color:var(--color-text)",
            DragStrip {}
            WindowControls {}
            div { style: "flex:1;min-height:0;display:flex",
                Sidebar { screen, frame: frame.clone() }
                // The key changes with the screen, which forces a fresh node
                // and lets the fade-in replay instead of being skipped.
                {
                    let key = screen().key();
                    match screen() {
                        Screen::Connection => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Connection { frame: frame.clone(), tab, screen }
                            }
                        },
                        Screen::Servers => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Servers { frame: frame.clone() }
                            }
                        },
                        Screen::Traffic => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Connections { frame: frame.clone() }
                            }
                        },
                        Screen::Subscriptions => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Subscriptions { frame: frame.clone() }
                            }
                        },
                        Screen::Routing => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Routing { frame: frame.clone() }
                            }
                        },
                        Screen::Dns => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                dns::DnsScreen { frame: frame.clone() }
                            }
                        },
                        Screen::Achievements => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Achievements { items: frame.achievements.clone() }
                            }
                        },
                        Screen::Settings => rsx! {
                            div { key: "{key}", class: "screen", style: SCREEN,
                                Settings { frame: frame.clone() }
                            }
                        },
                    }
                }
            }
        }
    }
}

/// Both stylesheets, in a component of their own so they render once.
///
/// A component without props is never re-run by its parent. Inline in `App`,
/// which renders twice a second, every render copied the whole CSS — the font
/// and the picture inlined in it, about a hundred kilobytes — into fresh
/// strings only to find them unchanged.
#[component]
fn Styles() -> Element {
    rsx! {
        style { dangerous_inner_html: THEME_STYLES.as_str() }
        style { dangerous_inner_html: STYLES.as_str() }
    }
}

/// Picks the window's icons again whenever its monitor's scale changes.
///
/// `set_icons` chooses frames for the monitor the window is built on. Dragged
/// to a monitor with another scale, Windows would stretch or shrink those —
/// the very thing choosing by scale is for.
#[component]
fn WindowIcons() -> Element {
    let desktop = dioxus::desktop::window();
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        use dioxus::desktop::tao::event::{Event, WindowEvent};
        if let Event::WindowEvent {
            window_id,
            event: WindowEvent::ScaleFactorChanged { scale_factor, .. },
            ..
        } = event
            && *window_id == desktop.window.id()
        {
            set_icons(&desktop.window, *scale_factor);
        }
    });
    rsx! {}
}

// --- chrome ---------------------------------------------------------------

/// The window's three buttons, floating in its top-right corner.
///
/// There is no title bar: the rail and the cards reach the window's top with
/// the margin they keep at its foot, and these sit over the corner, level
/// with the screens' headings, on the main screen inside the numbers' card,
/// whose rows start below them. Small rounded plates rather than Windows'
/// 46x38 strip, which would have bitten a corner out of that card. Their look
/// is `.wctl` and `.wbtn` in app.css; drawn as SVG rather than typed as a
/// glyph, because the characters for these sit on a text baseline and come
/// out thin and off-centre at any size.
#[component]
fn WindowControls() -> Element {
    let window = dioxus::desktop::use_window();
    rsx! {
        div { class: "wctl",
            WindowButton {
                kind: "min",
                onclick: {
                    let window = window.clone();
                    move |_| window.set_minimized(true)
                },
            }
            WindowButton {
                kind: "max",
                onclick: {
                    let window = window.clone();
                    move |_| toggle_maximized(&window)
                },
            }
            WindowButton {
                kind: "close",
                onclick: {
                    let window = window.clone();
                    move |_| window.close()
                },
            }
        }
    }
}

/// The strip along the window's top edge, in the margin above the cards: with
/// the head of the rail, what the window is dragged by. A double click
/// maximizes, as on a title bar.
#[component]
fn DragStrip() -> Element {
    let window = dioxus::desktop::use_window();
    rsx! {
        div {
            class: "drag-strip",
            onmousedown: {
                let window = window.clone();
                move |_| window.drag()
            },
            ondoubleclick: move |_| toggle_maximized(&window),
        }
    }
}

fn toggle_maximized(window: &dioxus::desktop::DesktopContext) {
    let maximized = window.is_maximized();
    window.set_maximized(!maximized);
}

/// One of the three window controls.
#[component]
fn WindowButton(kind: &'static str, onclick: EventHandler<MouseEvent>) -> Element {
    const SIZE: u32 = 14;
    let class = if kind == "close" {
        "wbtn wbtn-close"
    } else {
        "wbtn"
    };
    rsx! {
        div {
            class: "{class}",
            onclick: move |e| onclick.call(e),
            match kind {
                "min" => rsx! { crate::icons::Minimise { size: SIZE, color: MUTED } },
                "max" => rsx! { crate::icons::Maximise { size: SIZE, color: MUTED } },
                _ => rsx! { crate::icons::Close { size: SIZE, color: MUTED } },
            }
        }
    }
}

// --- sidebar --------------------------------------------------------------

/// Direction 1a's navigation: labels, not just icons. Six destinations is past
/// the point where an icon rail stays guessable.
#[component]
fn Sidebar(screen: Signal<Screen>, frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let window = dioxus::desktop::use_window();
    let here = screen();
    let on_connection = here == Screen::Connection;
    let at_servers = here == Screen::Servers;
    let mut pets = use_signal(|| 0u32);
    let cat = frame.achievements.iter().find(|a| a.id == "cat");
    let start = use_hook(|| {
        cat.filter(|a| a.got.is_none())
            .map_or(0, |a| a.permille / 100)
    });
    let mut hearts = use_signal(Vec::<u32>::new);

    rsx! {
        div {
            // A card like the ones on the screens beside it, inset by the same
            // 18px at the top and bottom that the screens pad themselves with,
            // so its edges line up with theirs. 216px is what «Маршрутизация»
            // and a two-digit count need in Comfortaa at 14px.
            style: "width:216px;flex:none;display:flex;flex-direction:column;gap:2px;\
                    margin:18px 0 18px 20px;padding:10px;border-radius:12px;\
                    background-color:var(--color-surface);box-shadow:var(--shadow-sm)",

            // With the strip along the top edge, what the window is dragged
            // by now that there is no title bar.
            div {
                class: "rail-brand",
                onmousedown: {
                    let window = window.clone();
                    move |_| window.drag()
                },
                ondoubleclick: move |_| toggle_maximized(&window),
                div { class: "rail-brand-mark" }
                span {
                    style: "font-weight:700;font-size:20px;line-height:1;\
                            font-family:var(--font-heading);color:var(--color-text)",
                    "Bliss"
                }
            }

            NavItem {
                label: "Подключение",
                active: on_connection,
                enabled: true,
                onclick: move |_| screen.set(Screen::Connection),
                icon: rsx! {
                    crate::icons::Power { size: 18, color: nav_tint(on_connection, true) }
                },
            }
            NavItem {
                label: "Логи и трафик",
                active: here == Screen::Traffic,
                enabled: true,
                onclick: move |_| screen.set(Screen::Traffic),
                icon: rsx! {
                    crate::icons::Terminal { size: 18, color: nav_tint(here == Screen::Traffic, true) }
                },
            }
            NavItem {
                label: "Серверы",
                count: frame.servers.len(),
                active: at_servers,
                enabled: true,
                onclick: move |_| screen.set(Screen::Servers),
                icon: rsx! { crate::icons::Globe { size: 18, color: nav_tint(at_servers, true) } },
            }

            NavItem {
                label: "Подписки",
                count: frame.subscriptions.len(),
                active: here == Screen::Subscriptions,
                enabled: true,
                onclick: move |_| screen.set(Screen::Subscriptions),
                icon: rsx! {
                    crate::icons::Rss { size: 18, color: nav_tint(here == Screen::Subscriptions, true) }
                },
            }
            NavItem {
                label: "Маршрутизация",
                count: frame.routing.rules.len(),
                active: here == Screen::Routing,
                enabled: true,
                onclick: move |_| screen.set(Screen::Routing),
                icon: rsx! {
                    crate::icons::Split { size: 18, color: nav_tint(here == Screen::Routing, true) }
                },
            }
            NavItem {
                label: "Защита DNS",
                active: here == Screen::Dns,
                enabled: true,
                onclick: move |_| screen.set(Screen::Dns),
                icon: rsx! {
                    crate::icons::Shield { size: 18, color: nav_tint(here == Screen::Dns, true) }
                },
            }
            NavItem {
                label: "Ачивки",
                count: frame.achievements.iter().filter(|a| a.got.is_some()).count(),
                active: here == Screen::Achievements,
                enabled: true,
                onclick: move |_| screen.set(Screen::Achievements),
                icon: rsx! {
                    crate::icons::Star { size: 18, color: nav_tint(here == Screen::Achievements, true), filled: false }
                },
            }
            NavItem {
                label: "Настройки",
                active: here == Screen::Settings,
                enabled: true,
                onclick: move |_| screen.set(Screen::Settings),
                icon: rsx! {
                    crate::icons::Gear { size: 18, color: nav_tint(here == Screen::Settings, true) }
                },
            }

            // A cat asleep on the clouds, in the room the navigation leaves above
            // the engine: `.rail-cat` in app.css, the first thing to give way in a
            // short window.
            div {
                class: "rail-cat",
                // Petted, it counts: «Кис-кис» in the achievements.
                onclick: {
                    let controller = controller.clone();
                    move |_| {
                        let id = pets.with_mut(|n| {
                            *n += 1;
                            *n
                        });
                        hearts.write().push(id);
                        controller.send(Command::Achieve(crate::achievements::Event::Pet))
                    }
                },
                title:"Погладить котика",
                for (count, tenth, drift) in hearts.read().iter().map(|&id| {
                    let drift = [0, -23, 18, -10, 27][id as usize % 5];
                    (id, (start + id).is_multiple_of(10), drift)
                }) {
                    div {
                        key: "pet-{count}",
                        class: if tenth { "pet jackpot" } else { "pet" },
                        style: "--drift:{drift}px",
                        onanimationend: move |event| {
                            if matches!(event.animation_name().as_str(), "pet-hop" | "cat-party") {
                                hearts.write().retain(|id| *id != count);
                            }
                        },
                        span { "♥" }
                        if tenth {
                            b {"Кис-кис!"}
                            Sparkles {}
                        }
                    }
                }
            }

            div {
                // A faint tint rather than the surface colour: the rail is that
                // colour now, and the box would vanish into it.
                style: "padding:12px;display:flex;flex-direction:column;gap:5px;\
                        border-radius:12px;background-color:rgba(239,232,245,.03)",
                span {
                    style: "font-size:var(--text-small);letter-spacing:.1em;text-transform:uppercase;\
                            color:var(--color-neutral-500)",
                    "Движок"
                }
                span {
                    style: "font-size:14px",
                    match (&frame.engine_setup, frame.engine.is_empty()) {
                        (crate::engine::EngineSetup::Installing { .. }, _) => "устанавливается…".to_owned(),
                        (crate::engine::EngineSetup::Missing { .. }, true) => "не установлен".to_owned(),
                        (_, true) => "не запущен".to_owned(),
                        (_, false) => frame.engine.clone(),
                    }
                }
                // bliss's own version, and the way to a new one.
                if let Some(offer) = frame.update.offer.clone() {
                    button {
                        class: "rail-update",
                        title: "Bliss {env!(\"CARGO_PKG_VERSION\")} — открыть настройки",
                        onclick: move |_| screen.set(Screen::Settings),
                        crate::icons::Refresh { size: 15, color: "currentColor" }
                        "Обновление {offer.version}"
                    }
                } else {
                    span { style: "font-size:var(--text-small);color:var(--color-neutral-600)",
                        "Bliss {env!(\"CARGO_PKG_VERSION\")}"
                    }
                }
            }
        }
    }
}

#[component]
fn NavItem(
    icon: Element,
    label: String,
    #[props(default = usize::MAX)] count: usize,
    active: bool,
    enabled: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    // State by class only. The inline style below is the same string for every
    // item in every state, and it has to stay that way: Dioxus restores any
    // inline property a new style string leaves out (see the note at the top of
    // this file), so an accent bar written inline for the active item was put
    // back on every item that had ever been clicked. The look for each state is
    // `.nav-item`, `.nav-item.active` and `.nav-item.disabled` in app.css.
    let class = match (active, enabled) {
        (true, _) => "nav-item active",
        (false, true) => "nav-item",
        (false, false) => "nav-item disabled",
    };
    rsx! {
        button {
            class: "{class}",
            disabled: !enabled,
            aria_current: if active { "page" } else { "false" },
            style: "display:flex;align-items:center;gap:9px;padding:9px 10px;\
                    border-radius:12px;font-size:14px",
            onclick: move |e| if enabled { onclick.call(e) },
            {icon}
            "{label}"
            if count != usize::MAX {
                span {
                    style: "margin-left:auto;font-size:var(--text-small);color:var(--color-neutral-600);\
                            font-variant-numeric:tabular-nums",
                    "{count}"
                }
            }
        }
    }
}

/// Icons follow the label's colour, since Blitz will not inherit it for us.
fn nav_tint(active: bool, enabled: bool) -> &'static str {
    match (active, enabled) {
        (true, _) => ACCENT,
        (false, true) => "#b5a9c4",
        (false, false) => "#5a506a",
    }
}

// --- zoom -----------------------------------------------------------------

/// How much to scale the page for a window this size, in logical pixels.
///
/// The screens are laid out for the default window, 1040 by 660. Maximised on
/// a large monitor, the same cards stretched across twice the width with the
/// same 14-pixel text: a small window's content lost in a big one. So past the
/// default size the page grows with the window — by the smaller of the two
/// ratios, so neither direction overflows, and by only half of it, so more
/// room still shows more rather than the same things blown up. In steps of 5%,
/// so a live resize does not reflow the page at every pixel.
fn zoom_for(width: f64, height: f64) -> f64 {
    const BASE: (f64, f64) = (1040.0, 660.0);
    const GROWTH: f64 = 0.5;
    const MOST: f64 = 1.6;
    let ratio = (width / BASE.0).min(height / BASE.1);
    if !ratio.is_finite() || ratio <= 1.0 {
        return 1.0;
    }
    let zoom = (1.0 + (ratio - 1.0) * GROWTH).min(MOST);
    (zoom * 20.0).floor() / 20.0
}

#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Appearance {
    palette: usize,
    scale: usize,
    compact: bool,
}

static LOOK: GlobalSignal<Appearance> = Signal::global(|| {
    let mut prefs: Appearance = crate::work_dir()
        .ok()
        .and_then(|p| std::fs::read(p.join("appearance.json")).ok())
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    prefs.palette = prefs.palette.min(2);
    prefs.scale = prefs.scale.min(3);
    prefs
});

fn save_look(prefs: Appearance) {
    *LOOK.write() = prefs;
    if let Ok(dir) = crate::work_dir()
        && let Ok(bytes) = serde_json::to_vec(&prefs)
        && let Err(err) = std::fs::write(dir.join("appearance.json"), bytes)
    {
        tracing::warn!("appearance: {err}");
    }
}

fn display_zoom(width: f64, height: f64) -> f64 {
    let auto = zoom_for(width, height);
    if TRAY_MENU() {
        return auto;
    }
    let factor = [1.0, 0.9, 1.1, 1.2][LOOK().scale];
    (auto * factor).min((width / 810.0).min(height / 510.0).max(1.0))
}

/// Scales the page with the window; see `zoom_for`.
#[component]
fn WindowZoom() -> Element {
    let desktop = dioxus::desktop::window();
    let applied = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(1.0_f64)));
    use_effect({
        let desktop = desktop.clone();
        let applied = applied.clone();
        move || apply_zoom(&desktop, &applied)
    });
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        use dioxus::desktop::tao::event::{Event, WindowEvent};
        if let Event::WindowEvent {
            window_id,
            event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
            ..
        } = event
            && *window_id == desktop.window.id()
        {
            apply_zoom(&desktop, &applied);
        }
    });
    rsx! {}
}

fn apply_zoom(desktop: &dioxus::desktop::DesktopContext, applied: &std::cell::Cell<f64>) {
    let (width, height) = logical_size(&desktop.window);
    // Minimised, the window reports next to no size; keep the zoom it had.
    if width < 100.0 || height < 100.0 {
        return;
    }
    let zoom = display_zoom(width, height);
    if zoom != applied.get() {
        applied.set(zoom);
        desktop.set_zoom_level(zoom);
    }
}

/// The window's inside, in logical pixels.
fn logical_size(window: &Window) -> (f64, f64) {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    (size.width, size.height)
}

/// The page's size in CSS pixels: the window's, divided by its zoom.
fn viewport() -> (f64, f64) {
    let desktop = dioxus::desktop::window();
    let (width, height) = logical_size(&desktop.window);
    let zoom = display_zoom(width, height);
    (width / zoom, height / zoom)
}

/// The actions a choice offers. The fourth only once there is a VPN to send
/// connections to — or when it is what is chosen already, so a rule that sends
/// there after the VPN's profile was removed still says where it sends.
fn actions(vpn: bool, chosen: Action) -> Vec<Action> {
    let mut all = vec![Action::Proxy, Action::Direct, Action::Block];
    if vpn || chosen == Action::Vpn {
        all.push(Action::Vpn);
    }
    all
}

fn action_phrase(action: Action) -> &'static str {
    match action {
        Action::Proxy => "Через прокси",
        Action::Direct => "Напрямую",
        Action::Block => "Блокировать",
        Action::Vpn => "Через VPN",
    }
}

/// The class of one of three action choices: which action, and whether it is
/// the chosen one. State by class, never inline (see the note at the top).
fn choice_class(base: &str, on: bool, action: Action) -> String {
    let on = if on { " on" } else { "" };
    format!("{base} {}{on}", action_key(action))
}

#[path = "process_icon.rs"]
mod process_icon;

//! Controls and display helpers shared by the desktop screens.

use dioxus::prelude::*;

use crate::labels::plural;

/// A label over a field in the editor.
pub(super) const LABEL: &str = "font-size:var(--text-small);letter-spacing:.08em;text-transform:uppercase;\
                     color:var(--color-neutral-500)";

#[component]
pub(super) fn Options(
    labels: Vec<&'static str>,
    selected: usize,
    choose: EventHandler<usize>,
) -> Element {
    rsx! {
        div { class: "options",
            for (i, label) in labels.into_iter().enumerate() {
                button { key: "{label}", class: if selected == i { "pick chosen" } else { "pick" },
                    onclick: move |_| choose.call(i), "{label}"
                }
            }
        }
    }
}

pub(super) fn choice_tint(chosen: bool) -> &'static str {
    if chosen {
        "var(--color-neutral-200)"
    } else {
        "var(--color-neutral-500)"
    }
}

pub(super) fn choice_ring(chosen: bool) -> &'static str {
    if chosen {
        "var(--color-accent)"
    } else {
        "rgba(239,232,245,.22)"
    }
}

/// A small button with an icon, for the one or two places a card needs one.
#[component]
pub(super) fn Button(
    icon: Element,
    label: String,
    enabled: bool,
    onclick: EventHandler<MouseEvent>,
    /// Short text for the server checks in narrow windows.
    #[props(default)]
    compact_label: String,
) -> Element {
    let tone = if enabled {
        "color:var(--color-neutral-200);box-shadow:inset 0 0 0 1px rgba(238,130,196,.35)"
    } else {
        "color:var(--color-neutral-700);box-shadow:inset 0 0 0 1px rgba(239,232,245,.07)"
    };
    rsx! {
        button {
            class: if enabled { "act" } else { "act disabled" },
            disabled: !enabled,
            aria_label: "{label}",
            style: "display:inline-flex;align-items:center;gap:7px;padding:6px 13px;border-radius:4px;\
                    font-size:14px;white-space:nowrap;flex:none;{tone}",
            onclick: move |e| if enabled { onclick.call(e) },
            {icon}
            if !compact_label.is_empty() {
                span { class: "squeeze", "{label}" }
                span { class: "short-label", "{compact_label}" }
            } else {
                "{label}"
            }
        }
    }
}

/// A second way to do something: accent text with its icon and no frame, so
/// a row has one bordered button — the thing most people do there — and
/// the others read as alternatives to it. Six framed buttons of one weight
/// in two rows under the server list told nobody where to start. Its look
/// is `.quiet-act` in app.css; the inline style never changes (rule 1).
#[component]
pub(super) fn QuietButton(
    icon: Element,
    label: String,
    #[props(default)] title: String,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button { class: "quiet-act", title, onclick: move |e| onclick.call(e),
            {icon}
            "{label}"
        }
    }
}

/// A line of text that gives way a part at a time: each part is shown whole
/// or not at all, the ones that no longer fit wrapping onto a second line
/// that `.gives-way` keeps out of sight (rule 19's trick). The heading's count,
/// the hints beside the search boxes and the main screen's line of details
/// were clipped where the room ended instead, mid-word or mid-letter
/// ("остальнои", "visior"), which reads as a rendering fault.
///
/// The first item is empty, so that even the first part can go: the first
/// item on a line is never wrapped off it, however wide it is. It holds a
/// zero-width space, so it has a baseline: a heading row aligns by them, and
/// an empty one put the line a few pixels above the heading beside it.
#[component]
pub(super) fn GivesWay(parts: Vec<String>, style: String) -> Element {
    rsx! {
        span { class: "gives-way", style: "{style}",
            span { "\u{200B}" }
            for (i, part) in parts.iter().enumerate() {
                span { key: "{i}", "{part}" }
            }
        }
    }
}

/// Trim to a width. `text-overflow` is not in the renderer subset we committed
/// to, so the ellipsis is ours.
pub(super) fn elide(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_owned();
    }
    let keep: String = s.chars().take(width.saturating_sub(1)).collect();
    format!("{keep}\u{2026}")
}

// --- shared pieces ----------------------------------------------------------

/// The line about what the last action did. Keyed by its id, so a new line
/// fades in even when it replaces one still showing.
/// The line, unless the window is the tray's menu. A line answers a click in
/// the program, and the menu is the same window in a small shape: switching
/// TUN on without administrator rights and closing the window to the tray
/// left the refusal standing across the menu, which has no TUN switch at all.
pub(super) fn toast_shown(
    toast: Option<crate::engine::Toast>,
    in_menu: bool,
) -> Option<crate::engine::Toast> {
    toast.filter(|_| !in_menu)
}

#[component]
pub(super) fn Sparkles() -> Element {
    rsx! {
        div {class:"sparkles",
            for i in 0..12 {
                i {key:"{i}",style:"transform:rotate({i*30}deg)",b {"✦"}}
            }
        }
    }
}

#[component]
pub(super) fn ToastLine(toast: Option<crate::engine::Toast>) -> Element {
    let Some(toast) = toast else {
        return rsx! {};
    };
    rsx! {
        div { key: "{toast.id}", class: if toast.bad { "toast bad" } else { "toast" },
            if toast.text.starts_with("Ачивка:") {Sparkles {}}
            "{toast.text}"
        }
    }
}

/// A small square button with an icon and no label, for the tools on a row.
///
/// It keeps its click to itself: the row under it has a click of its own.
#[component]
pub(super) fn IconButton(
    icon: Element,
    title: String,
    enabled: bool,
    #[props(default)] danger: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let class = match (enabled, danger) {
        (false, _) => "icon-btn disabled",
        (true, true) => "icon-btn danger",
        (true, false) => "icon-btn",
    };
    rsx! {
        button {
            class: "{class}",
            title: "{title}",
            aria_label: "{title}",
            disabled: !enabled,
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                if enabled {
                    onclick.call(e);
                }
            },
            {icon}
        }
    }
}

/// How many characters of text `px` wide fit, at `size` pixels a letter.
///
/// The renderer subset has no `text-overflow` (rule 5), so text is cut in
/// code, and a guess at the letter's width is all there is: Comfortaa's
/// letters average about half an em, wide capitals and Cyrillic more, so 0.6
/// leaves room for a name of capitals rather than cutting it mid-letter.
pub(super) fn letters_in(px: f64, size: f64) -> usize {
    ((px / (size * 0.6)).floor() as usize).max(4)
}

/// How long ago, in the words a person would use.
pub(super) fn ago(then: i64, now: i64) -> String {
    let seconds = now.saturating_sub(then).max(0).unsigned_abs();
    match seconds {
        0..60 => "только что".to_owned(),
        60..3600 => format!(
            "{} назад",
            plural(seconds / 60, "минуту", "минуты", "минут")
        ),
        3600..86_400 => format!("{} назад", plural(seconds / 3600, "час", "часа", "часов")),
        _ => format!("{} назад", plural(seconds / 86_400, "день", "дня", "дней")),
    }
}

/// A day, the way a Russian date is written.
pub(super) fn date(unix: i64) -> Option<String> {
    let zoned = jiff::Timestamp::from_second(unix)
        .ok()?
        .to_zoned(jiff::tz::TimeZone::system());
    Some(zoned.strftime("%d.%m.%Y").to_string())
}

/// A choice that is on or off: a box with a tick, a title, and a line on what
/// it does. How each state looks is `.check-row` in app.css — classes, not
/// inline style (the note at the top of ui.rs).
#[component]
pub(super) fn CheckRow(
    checked: bool,
    enabled: bool,
    title: String,
    #[props(default)] hint: String,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let class = match (enabled, checked) {
        (false, _) => "check-row disabled",
        (true, true) => "check-row on",
        (true, false) => "check-row",
    };
    rsx! {
        button {
            class: "{class}",
            disabled: !enabled,
            role: "switch",
            aria_checked: "{checked}",
            style: "display:flex;align-items:flex-start;gap:11px;margin:0 -10px;padding:9px 10px;\
                    border-radius:4px",
            onclick: move |e| if enabled { onclick.call(e) },
            div { class: if checked {"rule-switch on"}else{"rule-switch"},
                div { class:"rule-knob" }
            }
            div { style: "display:flex;flex-direction:column;gap:3px;min-width:0",
                span { style: "font-size:14.5px", "{title}" }
                if !hint.is_empty() {
                    span {
                        style: "font-size:var(--text-small);line-height:1.45;color:var(--color-neutral-600)",
                        "{hint}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wider column shows more of a name, and a name that fits is whole.
    #[test]
    fn a_wider_column_cuts_a_name_later() {
        let name = "Netherlands · Amsterdam · VPN premium 10 Gbit/s";
        let narrow = elide(name, letters_in(150.0, 14.5));
        let wide = elide(name, letters_in(450.0, 14.5));
        assert!(
            narrow.ends_with('\u{2026}') && narrow.chars().count() < 20,
            "{narrow}"
        );
        assert_eq!(wide, name);
    }

    #[test]
    fn the_time_since_an_update_reads_like_speech() {
        assert_eq!(ago(1_000, 1_030), "только что");
        assert_eq!(ago(1_000, 1_000 + 5 * 60), "5 минут назад");
        assert_eq!(ago(1_000, 1_000 + 3600), "1 час назад");
        assert_eq!(ago(1_000, 1_000 + 3 * 86_400), "3 дня назад");
        assert_eq!(ago(5_000, 1_000), "только что", "a clock that moved back");
    }
}

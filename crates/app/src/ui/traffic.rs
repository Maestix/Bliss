//! Connections table, process groups and log viewer.

use dioxus::prelude::*;

use super::{
    ACCENT, BAD, GOOD, MUTED, PROXY_TONE, SCREEN_HEAD, TABLE_OPEN, VPN_TONE, action_phrase,
    actions, components::*, process_icon, viewport,
};
use crate::engine::{Command, Controller, Frame, bytes, rate};
use crate::labels::{action_key, plural};
use crate::profile_file::Subject;
use bliss_proto::Action;

/// The log pane's height on the logs screen, in CSS pixels. Global, because
/// the screen is built afresh on every visit and the height should outlive it.
static LOG_HEIGHT: GlobalSignal<f64> = Signal::global(|| DEFAULT_LOG_HEIGHT);
const DEFAULT_LOG_HEIGHT: f64 = 230.0;
const MIN_LOG_HEIGHT: f64 = 150.0;

static TABLE_GROUPED: GlobalSignal<bool> = Signal::global(|| false);

/// What the connections table is narrowed to, and in which order.
static TABLE_QUERY: GlobalSignal<String> = Signal::global(String::new);
static TABLE_SORT: GlobalSignal<Sort> = Signal::global(|| Sort::Newest);
/// The right-click menu over a connection, while it is open. Global so Esc,
/// heard at the top of the window, can close it.
static ROW_MENU: GlobalSignal<Option<RowMenu>> = Signal::global(|| None);

/// The rule the connections table is narrowed to; `None` for every rule.
static TABLE_RULE: GlobalSignal<Option<String>> = Signal::global(|| None);

/// Whether the list of rules to narrow the table to is open.
static RULE_MENU: GlobalSignal<bool> = Signal::global(|| false);

/// How the connections table is ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    /// As the engine hands the rows over: live first, newest first.
    Newest,
    DownMost,
    DownLeast,
    UpMost,
    UpLeast,
    TotalMost,
    TotalLeast,
}

/// A connection someone right-clicked, and where.
#[derive(Clone, Debug, PartialEq)]
struct RowMenu {
    x: f64,
    y: f64,
    target: String,
    host: String,
    process: Option<String>,
    route: bliss_core::Route,
    rule: String,
    /// The row as the clipboard gets it.
    text: String,
}

/// The connections table's columns: host, program, route, received, sent.
///
/// The first two take the room that is left and never more. A bare `1.6fr`
/// track is at least as wide as its longest unbreakable word, and a host name
/// has no break in it; every row is a grid of its own, so in a narrow window a
/// long name moved its own row's columns and no other's.
pub(super) const CONNECTION_COLUMNS: &str =
    "grid-template-columns:minmax(0,1.6fr) minmax(0,1fr) 88px 92px 92px;gap:10px";

pub(super) fn close_menus() {
    *ROW_MENU.write() = None;
    *RULE_MENU.write() = false;
}

#[component]
pub(super) fn Connections(frame: Frame) -> Element {
    // Same click-to-copy as the log below it, and the same note.
    let mut copied = use_signal(String::new);
    let note = copied();
    let query = TABLE_QUERY();
    let rule = TABLE_RULE();
    let rows = table_rows(&frame.connections, &query, rule.as_deref(), TABLE_SORT());
    let grouped = TABLE_GROUPED();
    let mut folded = use_signal(std::collections::HashSet::<String>::new);
    let groups = traffic_groups(&rows, grouped, TABLE_SORT());
    let choices = rule_choices(&frame.routing, &frame.connections);
    let narrowed = !query.trim().is_empty() || rule.is_some();
    let nothing = match &rule {
        Some(rule) if query.trim().is_empty() => {
            format!("Сейчас нет соединений по правилу «{}».", elide(rule, 32))
        }
        _ => format!("Ничего не нашлось по «{}».", elide(&query, 32)),
    };
    // The table is copied into the frame only while this screen is open to
    // show it (`Command::Table`), so it is asked for on the way in and let go
    // on the way out.
    let controller = use_context::<Controller>();
    use_hook({
        let controller = controller.clone();
        move || {
            TABLE_OPEN.store(true, std::sync::atomic::Ordering::Relaxed);
            controller.send(Command::Table(true));
        }
    });
    // The menus belong to this screen; leaving the screen closes them.
    use_drop(move || {
        TABLE_OPEN.store(false, std::sync::atomic::Ordering::Relaxed);
        controller.send(Command::Table(false));
        *ROW_MENU.write() = None;
        *RULE_MENU.write() = false;
    });

    rsx! {
        div {
            // The same padding as the other screens, so the rail's card lines up
            // with this one's too.
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px",
            div { style: "{SCREEN_HEAD}",
                h4 { style: "margin:0;font-size:21px;white-space:nowrap;flex:none", "Логи и трафик" }
                // The part that gives way, by whole parts: the heading and the
                // buttons beside it keep one line. `flex:1`, so the button
                // stays at the right end when the rates beside it are hidden.
                GivesWay {
                    style: "flex:1;font-size:var(--text-small);color:var(--color-neutral-500)",
                    parts: vec![
                        plural(frame.active, "соединение", "соединения", "соединений"),
                        "сейчас".to_owned(),
                        format!("· {} за сессию", frame.opened),
                    ],
                }
                // `.head-hint`: hidden in a narrow window, where the heading,
                // the rates and the button no longer fit beside the window's
                // buttons; the main screen's numbers have the rates too.
                span {
                    class: "head-hint",
                    style: "margin-left:auto;font-size:var(--text-small);color:var(--color-neutral-500);\
                            font-variant-numeric:tabular-nums;white-space:nowrap;flex:none",
                    "↓ {rate(frame.down_rate)}   ↑ {rate(frame.up_rate)}"
                }
                Button {
                    label: "Скопировать таблицу",
                    enabled: !rows.is_empty(),
                    onclick: {
                        // Keep the immutable snapshot and format only on click.
                        let snapshot = frame.connections.clone();
                        let query = query.clone();
                        let rule = rule.clone();
                        let sort = TABLE_SORT();
                        move |_| {
                            let rows = table_rows(&snapshot, &query, rule.as_deref(), sort);
                            let groups = traffic_groups(&rows, grouped, sort);
                            let text = groups.iter().flat_map(|g| g.rows.iter().copied())
                                .map(row_as_text).collect::<Vec<_>>().join("\n");
                            copied.set(if crate::clipboard::copy(&text) {
                                format!("скопировано {}", crate::clipboard::lines(rows.len()))
                            } else {
                                "буфер обмена занят другой программой".to_owned()
                            });
                        }
                    },
                    icon: rsx! { crate::icons::Copy { size: 15, color: ACCENT } },
                }
            }

            div { class:"table-controls",
                // The box keeps its width and the hint beside it gives way:
                // squeezed by the hint, it cut its own placeholder short.
                div { class: "search", style: "flex:1 1 156px;min-width:124px",
                    crate::icons::Search { size: 15, color: MUTED }
                    input {
                        class: "field bare",
                        r#type: "text",
                        value: "{query}",
                        placeholder: "Программа или адрес",
                        autocomplete: "off",
                        spellcheck: "false",
                        style: "flex:1;min-width:0;padding:7px 0;border:none;\
                                color:var(--color-text);font-size:14px",
                        oninput: move |e| *TABLE_QUERY.write() = e.value(),
                    }
                    if !query.is_empty() {
                        IconButton {
                            title: "Очистить",
                            enabled: true,
                            onclick: move |_| TABLE_QUERY.write().clear(),
                            icon: rsx! { crate::icons::Close { size: 14, color: MUTED } },
                        }
                    }
                }
                RuleFilter { choices, total: frame.connections.len() }
                button { class: if grouped {"pick chosen"} else {"pick"}, onclick:move |_| *TABLE_GROUPED.write() = !grouped, "По процессам" }
                SortHeader {label:"Всего",most:Sort::TotalMost,least:Sort::TotalLeast}
                GivesWay {
                    style: "flex:1 1 0;font-size:var(--text-small);color:var(--color-neutral-600)",
                    parts: vec![if !note.is_empty() {
                        note.to_string()
                    } else if narrowed {
                        format!("показано {} из {}", rows.len(), frame.connections.len())
                    } else {
                        String::new()
                    }],
                }
            }

            div {
                // The same gutter as the scrolling rows under it: `.list-head`.
                class: "list-head",
                style: "display:grid;{CONNECTION_COLUMNS};padding:0 8px 7px;font-size:var(--text-small);\
                        letter-spacing:.035em;text-transform:uppercase;\
                        color:var(--color-neutral-500);border-bottom-width:1px;border-bottom-style:solid;border-bottom-color:var(--color-divider)",
                span { "Хост" }
                span { "Процесс" }
                span { "Маршрут" }
                SortHeader { label: "Приём", most: Sort::DownMost, least: Sort::DownLeast }
                SortHeader { label: "Отдача", most: Sort::UpMost, least: Sort::UpLeast }
            }

            div { style: "flex:1;min-height:90px;overflow-y:scroll;overflow-x:hidden",
                // The first frame after the screen opens may still be one
                // without the table: nothing yet, rather than "empty".
                if !frame.table {
                } else if frame.connections.is_empty() {
                    div {
                        style: "padding:28px 8px;font-size:14.5px;color:var(--color-neutral-600)",
                        "Соединений пока нет"
                    }
                } else if rows.is_empty() {
                    div {
                        style: "padding:28px 8px;font-size:14.5px;color:var(--color-neutral-600)",
                        "{nothing}"
                    }
                }
                for group in &groups {
                    div { key:"group-{group.name}",
                        if grouped {
                            button { class:"process-head",
                                onclick:{
                                    let name=group.name.clone();
                                    move |_| {
                                        let mut set=folded.write();
                                        if !set.remove(&name) {set.insert(name.clone());}
                                    }
                                },
                                if folded.read().contains(&group.name) {"▸"} else {"▾"}
                                ProcessIcon { name:group.name.clone() }
                                "{group.name} · {group.rows.len()}"
                                span {style:"margin-left:auto", "↓ {bytes(group.down)}   ↑ {bytes(group.up)}" }
                            }
                        }
                        if !grouped || !folded.read().contains(&group.name) {
                for row in group.rows.iter().copied() {
                    div {
                        key: "{row.id}",
                        class: "row",
                        style: "display:grid;{CONNECTION_COLUMNS};align-items:center;padding:7px 8px;\
                                border-bottom:1px solid rgba(239,232,245,.05)",
                        onclick: {
                            let text = row_as_text(row);
                            move |_| {
                                copied.set(if crate::clipboard::copy(&text) {
                                    format!("скопировано: {}", elide(&text, 44))
                                } else {
                                    "буфер обмена занят другой программой".to_owned()
                                });
                            }
                        },
                        // A rule for its program or its site, right from here.
                        oncontextmenu: {
                            let row = row.clone();
                            move |e: MouseEvent| {
                                e.prevent_default();
                                let point = e.client_coordinates();
                                *ROW_MENU.write() = Some(row_menu(&row, point.x, point.y));
                            }
                        },
                        // One line each, cut at the column's edge: a name that
                        // wrapped at its hyphens made its row twice as tall.
                        span {
                            style: "min-width:0;overflow:hidden;white-space:nowrap;font-size:14px;\
                                    font-family:ui-monospace,Consolas,monospace",
                            title: "{row.target}",
                            "{elide(&row.target, 40)}"
                        }
                        span {
                            style: "min-width:0;overflow:hidden;white-space:nowrap;font-size:var(--text-small);\
                                    color:var(--color-neutral-400)",
                            class:"process-cell",
                            if let Some(name)=row.process.clone() { ProcessIcon { name } }
                            "{row.process.clone().unwrap_or_else(|| String::from(\"—\"))}"
                        }
                        span {
                            style: "overflow:hidden;white-space:nowrap;font-size:var(--text-small);\
                                    color:{route_color(row.route,row.closed_at.is_some())}",
                            title: "правило: {row.rule}",
                            if row.closed_at.is_some() { "закрыто" } else { "{route_short(row.route)}" }
                        }
                        span {
                            style: "text-align:right;white-space:nowrap;font-size:var(--text-small);\
                                    font-variant-numeric:tabular-nums;color:var(--color-neutral-300)",
                            "{bytes(row.down)}"
                        }
                        span {
                            style: "text-align:right;white-space:nowrap;font-size:var(--text-small);\
                                    font-variant-numeric:tabular-nums;color:var(--color-neutral-300)",
                            "{bytes(row.up)}"
                        }
                    }
                }
            }

                }
                }
                }
            // Inside the padded column, not after it: a closing brace once
            // ended the column early, and the log ran edge to edge beneath it.
            LogDock { revision: crate::logs::revision() }
        }
        if let Some(menu) = ROW_MENU() {
            RowMenuView { menu, copied, vpn: frame.vpn.name.is_some() }
        }
    }
}

fn route_color(route: bliss_core::Route, closed: bool) -> &'static str {
    if closed {
        "var(--color-neutral-600)"
    } else {
        match route {
            bliss_core::Route::Direct => GOOD,
            bliss_core::Route::Proxy => PROXY_TONE,
            bliss_core::Route::Blocked => BAD,
            bliss_core::Route::Vpn => VPN_TONE,
        }
    }
}

/// The live log, as in mockup 1b.
///
/// It is the thing that makes the window look like it is doing something, and
/// the only place a REALITY failure is visible at all — the protocol's whole
/// design is that a rejected client cannot tell it was rejected.
///
/// Reads the buffer directly rather than taking it as a prop: piping several
/// hundred lines through every frame, twice a second, would cost more than the
/// pane is worth. What it does take is the buffer's `revision`, and that is not
/// decoration: a component is re-run by its parent only when its props change,
/// so with none at all the pane drew the buffer once and after that only when
/// its own copy note changed — a "live" log that moved when clicked.
#[component]
fn LogStrip(revision: u64) -> Element {
    // Compared, not read: a new line is a new value, and that is the point.
    let _ = revision;
    /// Enough to scroll back through without asking the renderer to diff the
    /// whole buffer twice a second.
    const SHOWN: usize = 200;

    let mut paused = use_signal(|| None::<Vec<crate::logs::Line>>);
    let mut level = use_signal(|| 0usize);
    let mut search = use_signal(String::new);
    let query = search();
    let frozen = paused.read().is_some();
    let mut lines = paused().unwrap_or_else(|| crate::logs::history(crate::logs::CAPACITY));
    filter_log(&mut lines, level(), &query);
    let limit = if frozen || !query.trim().is_empty() || level() != 0 {
        crate::logs::CAPACITY
    } else {
        SHOWN
    };
    // What the last copy did. Stays until the next one rather than fading on a
    // timer: a confirmation that disappears while you are still looking at it
    // leaves you unsure whether you saw it.
    let mut copied = use_signal(String::new);
    let note = copied();

    rsx! {
        div {
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:9px",
            div { style: "display:flex;align-items:center;gap:10px",
                span { style: "font:700 14px/1 var(--font-heading)", "Журнал" }
                button {class:if frozen {"pick chosen"} else {"pick"},
                    onclick:move |_| paused.set((!frozen).then(||crate::logs::history(crate::logs::CAPACITY))),
                    if frozen {"Продолжить"} else {"Пауза"}
                }
                button { class:"pick",title:"Очистить журнал в окне. Файл останется на диске.",
                    onclick:move |_| {
                        crate::logs::clear();
                        if frozen {paused.set(Some(Vec::new()));}
                        copied.set("Журнал очищен".into());
                    }, "Очистить"
                }
                span {
                    style: "margin-left:auto;font-size:var(--text-small);color:var(--color-neutral-600);\
                            min-width:0;overflow:hidden;white-space:nowrap",
                    "{note}"
                }
                Button {
                    label: "Копировать",
                    enabled: !lines.is_empty(),
                    onclick: {
                        let all=lines.clone();
                        move |_| {
                        // Oldest first, the other way round from the screen. A
                        // log is read downwards through time once it has been
                        // pasted somewhere, and the note says which way it went
                        // so the order is not a surprise.

                        let text = all
                            .iter()
                            .rev()
                            .map(as_text)
                            .collect::<Vec<_>>()
                            .join("\n");
                        copied.set(if crate::clipboard::copy(&text) {
                            format!("скопировано {} — сверху старые", crate::clipboard::lines(all.len()))
                        } else {
                            "буфер обмена занят другой программой".to_owned()
                        });
                    }},
                    icon: rsx! { crate::icons::Copy { size: 15, color: ACCENT } },
                }
            }
            div {class:"tool-line",
                Options {labels:vec!["Все","Info","Warn","Error"],selected:level(),choose:move |i| level.set(i)}
                input {class:"field",style:"flex:1;min-width:110px;padding:7px 10px;border:none;color:var(--color-text);font-size:14px",placeholder:"Поиск в журнале",value:"{search}",oninput:move |e| search.set(e.value())}
            }
            div {
                style: "flex:1;min-height:0;overflow-y:scroll;overflow-x:hidden;\
                        background-color:var(--field-bg);border-radius:8px;padding:9px 12px;\
                        display:flex;flex-direction:column;gap:4px;\
                        font-family:ui-monospace,Consolas,monospace;font-size:var(--text-small);line-height:1.5",
                if lines.is_empty() {
                    span { style: "color:var(--color-neutral-700)", "пока тихо" }
                }
                for (n, line) in lines.iter().take(limit).enumerate() {
                    div {
                        key: "{n}",
                        class: "logline",
                        style: "display:flex;gap:10px;align-items:baseline;\
                                border-radius:3px;margin:0 -4px;padding:0 4px",
                        onclick: {
                            let text = as_text(line);
                            move |_| {
                                copied.set(if crate::clipboard::copy(&text) {
                                    format!("скопировано: {}", elide(&text, 40))
                                } else {
                                    "буфер обмена занят другой программой".to_owned()
                                });
                            }
                        },
                        span {
                            style: "color:var(--color-neutral-700);flex:none",
                            "{line.time}"
                        }
                        span {
                            style: "color:{line.level.colour()};width:46px;flex:none",
                            "{line.level.label()}"
                        }
                        // Wraps instead of being cut: a log line that runs off
                        // the edge is a log line you cannot read.
                        span {
                            style: "color:var(--color-neutral-300);min-width:0;word-break:break-word",
                            "{line.text}"
                        }
                    }
                }
            }
        }
    }
}

/// One table row as text.
///
/// Tab-separated, because what people do with a copied table is paste it
/// somewhere that understands columns — and because a rule name can contain
/// spaces, so spaces cannot be the separator.
fn row_as_text(row: &bliss_core::Snapshot) -> String {
    format!(
        "{}\t{}\t{}\t{}\t↓ {}\t↑ {}",
        row.target,
        row.process.as_deref().unwrap_or("—"),
        if row.closed_at.is_some() {
            "закрыто"
        } else {
            "открыто"
        },
        row.rule,
        bytes(row.down),
        bytes(row.up)
    )
}

fn filter_log(lines: &mut Vec<crate::logs::Line>, level: usize, search: &str) {
    let query = search.trim().to_lowercase();
    let severity = ["", "info", "warn", "error"][level];
    lines.retain(|line| {
        (level == 0 || severity == line.level.label())
            && (query.is_empty() || as_text(line).to_lowercase().contains(&query))
    });
}

/// One log line as text, which is what goes on the clipboard.
///
/// The level is padded so a pasted block lines up in whatever it is pasted
/// into — the same reason the pane gives the column a fixed width.
fn as_text(line: &crate::logs::Line) -> String {
    format!("{}  {:<5}  {}", line.time, line.level.label(), line.text)
}

// --- the connections table ----------------------------------------------------

/// The connections the table shows: those matching the search and decided by
/// the chosen rule, in the order asked for. A stable sort, so rows with equal
/// traffic keep the engine's newest-first order.
fn table_rows<'a>(
    rows: &'a [bliss_core::Snapshot],
    query: &str,
    rule: Option<&str>,
    sort: Sort,
) -> Vec<&'a bliss_core::Snapshot> {
    let query = query.trim().to_lowercase();
    let mut shown: Vec<&bliss_core::Snapshot> = rows
        .iter()
        .filter(|row| rule.is_none_or(|rule| row.rule == rule))
        .filter(|row| {
            // Only what the table shows. A rule's name is not in it, so the
            // search used to match rows for a reason nobody could see.
            query.is_empty()
                || row.target.to_lowercase().contains(&query)
                || row
                    .process
                    .as_deref()
                    .is_some_and(|process| process.to_lowercase().contains(&query))
        })
        .collect();
    match sort {
        Sort::Newest => {}
        Sort::TotalMost => shown.sort_by_key(|r| std::cmp::Reverse(r.down.saturating_add(r.up))),
        Sort::TotalLeast => shown.sort_by_key(|r| r.down.saturating_add(r.up)),
        Sort::DownMost => shown.sort_by_key(|row| std::cmp::Reverse(row.down)),
        Sort::DownLeast => shown.sort_by_key(|row| row.down),
        Sort::UpMost => shown.sort_by_key(|row| std::cmp::Reverse(row.up)),
        Sort::UpLeast => shown.sort_by_key(|row| row.up),
    }
    shown
}

#[derive(Default)]
struct ProcessGroup<'a> {
    name: String,
    rows: Vec<&'a bliss_core::Snapshot>,
    down: u64,
    up: u64,
}

fn traffic_groups<'a>(
    rows: &[&'a bliss_core::Snapshot],
    grouped: bool,
    sort: Sort,
) -> Vec<ProcessGroup<'a>> {
    if !grouped {
        return vec![ProcessGroup {
            rows: rows.to_vec(),
            ..Default::default()
        }];
    }
    let mut by_name = std::collections::HashMap::new();
    let mut groups = Vec::<ProcessGroup>::new();
    for &row in rows {
        let name = row.process.as_deref().unwrap_or("Без процесса");
        let i = *by_name.entry(name).or_insert_with(|| {
            groups.push(ProcessGroup {
                name: name.to_owned(),
                ..Default::default()
            });
            groups.len() - 1
        });
        let g = &mut groups[i];
        g.down = g.down.saturating_add(row.down);
        g.up = g.up.saturating_add(row.up);
        g.rows.push(row);
    }
    if sort != Sort::Newest {
        groups.sort_by_key(|g| {
            let size = match sort {
                Sort::DownMost | Sort::DownLeast => g.down,
                Sort::UpMost | Sort::UpLeast => g.up,
                _ => g.up.saturating_add(g.down),
            };
            if matches!(sort, Sort::DownLeast | Sort::UpLeast | Sort::TotalLeast) {
                size
            } else {
                u64::MAX - size
            }
        });
    }
    groups
}

#[component]
fn ProcessIcon(name: String) -> Element {
    let icon = process_icon::lookup(&name);
    if let Some(url) = icon {
        rsx! {span { class:"app-icon",style:"background-image:{url}" }}
    } else {
        let initial = name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        rsx! {span {class:"app-icon initial","{initial}"}}
    }
}

/// A column header that orders the table by its traffic: most first, then
/// least first, then back to the engine's own order.
#[component]
fn SortHeader(label: &'static str, most: Sort, least: Sort) -> Element {
    let sort = TABLE_SORT();
    let (mark, tip) = if sort == most {
        (" ↓", "сначала больше всего; ещё клик — сначала меньше")
    } else if sort == least {
        (" ↑", "сначала меньше всего; ещё клик — как было")
    } else {
        (" ↕", "упорядочить по трафику")
    };
    rsx! {
        span {
            class: if sort == most || sort == least { "sort on" } else { "sort" },
            style: "text-align:right",
            title: "{tip}",
            onclick: move |_| {
                *TABLE_SORT.write() = if sort == most {
                    least
                } else if sort == least {
                    Sort::Newest
                } else {
                    most
                };
            },
            "{label}{mark}"
        }
    }
}

fn route_short(route: bliss_core::Route) -> &'static str {
    match route {
        bliss_core::Route::Proxy => "прокси",
        bliss_core::Route::Direct => "напрямую",
        bliss_core::Route::Blocked => "блок",
        bliss_core::Route::Vpn => "VPN",
    }
}

fn route_word(route: bliss_core::Route) -> &'static str {
    match route {
        bliss_core::Route::Proxy => "через прокси",
        bliss_core::Route::Direct => "напрямую",
        bliss_core::Route::Blocked => "заблокировано",
        bliss_core::Route::Vpn => "через VPN",
    }
}

fn row_menu(row: &bliss_core::Snapshot, x: f64, y: f64) -> RowMenu {
    let host = bliss_core::Target::parse_authority(&row.target)
        .map(|target| target.host())
        .unwrap_or_else(|_| row.target.clone());
    RowMenu {
        x,
        y,
        target: row.target.clone(),
        host,
        process: row.process.clone(),
        route: row.route,
        rule: row.rule.clone(),
        text: row_as_text(row),
    }
}

fn subject_label(subject: &Subject) -> String {
    // Allow for the prefix in the menu's 280px title.
    match subject {
        Subject::Program(name) => format!("программа · {}", elide(name, 14)),
        Subject::Site(site) => format!("сайт · {}", elide(site, 19)),
        Subject::Address(ip) => format!("адрес · {}", elide(ip, 18)),
    }
}

/// The menu's second line: which rule sent the connection where it went.
fn decided_by(rule: &str) -> String {
    match rule {
        "по умолчанию" => "ни одно правило не подошло".to_owned(),
        rule => format!("по правилу «{}»", elide(rule, 16)),
    }
}

/// What a right-click on a connection offers: the three routes for its
/// program, the three for its site, and a copy of the row.
#[component]
fn RowMenuView(menu: RowMenu, mut copied: Signal<String>, vpn: bool) -> Element {
    let controller = use_context::<Controller>();
    // A connection that named an address has no site; the address stands in.
    let place = match crate::rule_text::site(&menu.host) {
        Some(site) => Subject::Site(site),
        None => Subject::Address(
            menu.host
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_owned(),
        ),
    };
    let subjects: Vec<Subject> = menu
        .process
        .clone()
        .map(Subject::Program)
        .into_iter()
        .chain(std::iter::once(place))
        .collect();

    // Kept inside the window: opened upwards when it would run off the bottom.
    let (width, height) = viewport();
    let groups = subjects.len() as f64;
    let lines = actions(vpn, Action::Proxy).len() as f64;
    let tall = 12.0 + 30.0 + 23.0 + groups * (11.0 + 30.0 + lines * 34.0) + 11.0 + 34.0;
    let left = menu.x.min(width - 286.0).max(4.0);
    let top = if menu.y + tall > height - 6.0 {
        (menu.y - tall).max(4.0)
    } else {
        menu.y
    };
    let target = menu.target.clone();
    let process = menu.process.clone();
    let text = menu.text.clone();

    rsx! {
        div {
            class: "menu-veil",
            onclick: move |_| *ROW_MENU.write() = None,
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                *ROW_MENU.write() = None;
            },
        }
        div { class: "menu", style: "left:{left}px;top:{top}px",
            // Two lines: the route, then what decided it. On one, «сейчас
            // через прокси · по умолчанию» ran past the menu's 250px and was
            // cut mid-word; the user found it so.
            div { class: "menu-title", "сейчас {route_word(menu.route)}" }
            div { class: "menu-title sub", "{decided_by(&menu.rule)}" }
            for subject in subjects {
                div { key: "{subject.value()}",
                    div { class: "menu-sep" }
                    div { class: "menu-title", "{subject_label(&subject)}" }
                    for action in actions(vpn, Action::Proxy) {
                        div {
                            key: "{action_key(action)}",
                            class: "menu-item",
                            onclick: {
                                let controller = controller.clone();
                                let subject = subject.clone();
                                let target = target.clone();
                                let process = process.clone();
                                move |_| {
                                    controller.send(Command::RouteOne {
                                        subject: subject.clone(),
                                        action,
                                        target: target.clone(),
                                        process: process.clone(),
                                    });
                                    *ROW_MENU.write() = None;
                                }
                            },
                            span { class: "menu-dot {action_key(action)}" }
                            "{action_phrase(action)}"
                        }
                    }
                }
            }
            div { class: "menu-sep" }
            div {
                class: "menu-item",
                onclick: move |_| {
                    copied.set(if crate::clipboard::copy(&text) {
                        format!("скопировано: {}", elide(&text, 44))
                    } else {
                        "буфер обмена занят другой программой".to_owned()
                    });
                    *ROW_MENU.write() = None;
                },
                crate::icons::Copy { size: 14, color: MUTED }
                "Скопировать строку"
            }
        }
    }
}

/// The log under the connections table, and the bar that shares the height
/// between them.
#[component]
fn LogDock(revision: u64) -> Element {
    use dioxus::prelude::dioxus_elements::input_data::MouseButton;

    // Where a drag began: the pointer's height on the page, and the log's.
    let mut drag = use_signal(|| None::<(f64, f64)>);
    let height = LOG_HEIGHT();
    rsx! {
        div {
            class: if drag().is_some() { "splitter dragging" } else { "splitter" },
            title: "Потяните, чтобы изменить высоту журнала. Двойной клик — как было",
            onmousedown: move |e: MouseEvent| {
                e.prevent_default();
                drag.set(Some((e.client_coordinates().y, LOG_HEIGHT())));
            },
            ondoubleclick: move |_| *LOG_HEIGHT.write() = DEFAULT_LOG_HEIGHT,
        }
        // Over the whole window while dragging, so the moves keep coming
        // however fast the pointer leaves the bar.
        if let Some((from, start)) = drag() {
            div {
                class: "drag-veil",
                onmousemove: move |e: MouseEvent| {
                    // Released outside the window, where no mouseup reaches us.
                    if !e.held_buttons().contains(MouseButton::Primary) {
                        drag.set(None);
                        return;
                    }
                    let (_, page) = viewport();
                    let wanted = start + (from - e.client_coordinates().y);
                    *LOG_HEIGHT.write() =
                        wanted.clamp(MIN_LOG_HEIGHT, (page - 330.0).max(MIN_LOG_HEIGHT));
                },
                onmouseup: move |_| drag.set(None),
            }
        }
        div {
            style: "flex:none;height:{height}px;max-height:calc(100vh - 330px);min-height:0;\
                    display:flex;flex-direction:column",
            LogStrip { revision }
        }
    }
}

// --- narrowing the table to one rule ------------------------------------------

/// The rules to narrow the connections table to, each with how many of the
/// rows it decided: the routing table's rules in their order, then
/// "по умолчанию", then any name only the rows still carry — a rule deleted or
/// renamed since it decided them.
fn rule_choices(
    routing: &crate::engine::RoutingView,
    rows: &[bliss_core::Snapshot],
) -> Vec<(String, usize)> {
    /// What the router calls a decision no rule made.
    const FALLBACK: &str = "по умолчанию";
    let mut names: Vec<String> = Vec::new();
    let named = routing
        .rules
        .iter()
        .map(|rule| rule.name.as_str())
        .chain(std::iter::once(FALLBACK))
        .chain(rows.iter().map(|row| row.rule.as_str()));
    for name in named {
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
        .into_iter()
        .map(|name| {
            let count = rows.iter().filter(|row| row.rule == name).count();
            (name, count)
        })
        .collect()
}

/// Narrows the connections table to what one rule decided.
///
/// A list rather than words in the search box: a rule's name is not shown in
/// the table, so typing one matched rows for a reason nobody could see.
#[component]
fn RuleFilter(choices: Vec<(String, usize)>, total: usize) -> Element {
    let chosen = TABLE_RULE();
    let open = RULE_MENU();
    let label = match &chosen {
        Some(rule) => elide(rule, 22),
        None => "все правила".to_owned(),
    };
    rsx! {
        div { style: "position:relative;flex:none",
            div {
                class: if chosen.is_some() { "act filter on" } else { "act filter" },
                style: "display:inline-flex;align-items:center;gap:6px;padding:6px 8px;\
                        border-radius:4px;font-size:var(--text-small);white-space:nowrap",
                title: "Показать соединения одного правила",
                onclick: move |_| {
                    let now = RULE_MENU();
                    *RULE_MENU.write() = !now;
                },
                crate::icons::Split { size: 14, color: if chosen.is_some() { ACCENT } else { MUTED } }
                span { style: "min-width:0;overflow:hidden;text-overflow:ellipsis", "{label}" }
                crate::icons::ChevronDown { size: 14, color: MUTED }
            }
            if open {
                div { class: "menu-veil", onclick: move |_| *RULE_MENU.write() = false }
                div { class: "dropdown",
                    div {
                        class: if chosen.is_none() { "menu-item chosen" } else { "menu-item" },
                        onclick: move |_| {
                            *TABLE_RULE.write() = None;
                            *RULE_MENU.write() = false;
                        },
                        span { style: "flex:1", "Все правила" }
                        span { class: "menu-count", "{total}" }
                    }
                    div { class: "menu-sep" }
                    for (name, count) in choices {
                        div {
                            key: "{name}",
                            class: if chosen.as_deref() == Some(name.as_str()) {
                                "menu-item chosen"
                            } else if count == 0 {
                                "menu-item quiet"
                            } else {
                                "menu-item"
                            },
                            onclick: {
                                let name = name.clone();
                                move |_| {
                                    *TABLE_RULE.write() = Some(name.clone());
                                    *RULE_MENU.write() = false;
                                }
                            },
                            span { style: "flex:1;min-width:0;overflow:hidden;white-space:nowrap",
                                "{elide(&name, 30)}"
                            }
                            span { class: "menu-count", "{count}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_searches_and_sorts_what_it_shows() {
        let row = |id: u64, target: &str, process: Option<&str>, down: u64, up: u64| {
            bliss_core::Snapshot {
                id,
                target: target.to_owned(),
                route: bliss_core::Route::Proxy,
                rule: "по умолчанию".to_owned(),
                process: process.map(str::to_owned),
                opened_at: jiff::Timestamp::UNIX_EPOCH,
                closed_at: None,
                up,
                down,
            }
        };
        let rows = [
            row(3, "a.example:443", Some("Chrome.exe"), 10, 500),
            row(2, "b.example:443", Some("telegram.exe"), 900, 5),
            row(1, "c.example:443", None, 50, 50),
        ];
        let mut rows = rows;
        rows[1].rule = "Локальная сеть".to_owned();
        let ids =
            |shown: Vec<&bliss_core::Snapshot>| shown.iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(table_rows(&rows, "", None, Sort::Newest)), [3, 2, 1]);
        assert_eq!(
            ids(table_rows(&rows, "CHROME", None, Sort::Newest)),
            [3],
            "any case"
        );
        assert_eq!(
            ids(table_rows(&rows, " example ", None, Sort::DownMost)),
            [2, 1, 3]
        );
        assert_eq!(ids(table_rows(&rows, "", None, Sort::DownLeast)), [3, 1, 2]);
        assert_eq!(ids(table_rows(&rows, "", None, Sort::UpMost)), [3, 1, 2]);
        assert_eq!(ids(table_rows(&rows, "", None, Sort::UpLeast)), [2, 1, 3]);
        assert!(table_rows(&rows, "nothing", None, Sort::Newest).is_empty());

        // A rule is chosen from its list, not typed: its name is not in the
        // table, and a search that matched it found rows showing no reason.
        assert!(table_rows(&rows, "Локальная", None, Sort::Newest).is_empty());
        let local = Some("Локальная сеть");
        assert_eq!(ids(table_rows(&rows, "", local, Sort::Newest)), [2]);
        assert!(table_rows(&rows, "chrome", local, Sort::Newest).is_empty());
        assert_eq!(ids(table_rows(&rows, "", None, Sort::TotalMost)), [2, 3, 1]);
        rows[2].process = Some("Chrome.exe".into());
        rows[2].down = 500;
        let shown = table_rows(&rows, "", None, Sort::TotalMost);
        let groups = traffic_groups(&shown, true, Sort::TotalMost);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "Chrome.exe");
        assert_eq!((groups[0].down, groups[0].up), (510, 550));
        assert_eq!(
            traffic_groups(&shown, true, Sort::TotalLeast)[0].name,
            "telegram.exe"
        );
    }

    #[test]
    fn log_search_intersects_severity_and_ignores_case() {
        use crate::logs::{Line, Severity};
        let line = |level, text: &str| Line {
            time: "12:34".into(),
            level,
            text: text.into(),
        };
        let mut lines = vec![
            line(Severity::Info, "Сервер"),
            line(Severity::Warn, "Нет сервера"),
            line(Severity::Warn, "Timeout"),
        ];
        filter_log(&mut lines, 2, " СЕРВЕР ");
        assert_eq!(lines, [line(Severity::Warn, "Нет сервера")]);
    }

    #[test]
    fn the_rule_list_offers_every_rule_with_its_count() {
        let row = |id: u64, rule: &str| bliss_core::Snapshot {
            id,
            target: "a.example:443".to_owned(),
            route: bliss_core::Route::Proxy,
            rule: rule.to_owned(),
            process: None,
            opened_at: jiff::Timestamp::UNIX_EPOCH,
            closed_at: None,
            up: 0,
            down: 0,
        };
        let rule = |position: usize, name: &str| crate::engine::RuleView {
            position,
            name: name.to_owned(),
            action: Action::Direct,
            conditions: Vec::new(),
            enabled: true,
        };
        let routing = crate::engine::RoutingView {
            rules: vec![rule(1, "Реклама"), rule(2, "Локальная сеть")],
            ..Default::default()
        };
        let rows = [
            row(1, "по умолчанию"),
            row(2, "Локальная сеть"),
            row(3, "по умолчанию"),
            row(4, "удалённое"),
        ];
        assert_eq!(
            rule_choices(&routing, &rows),
            [
                ("Реклама".to_owned(), 0),
                ("Локальная сеть".to_owned(), 1),
                ("по умолчанию".to_owned(), 2),
                // A rule deleted since still decided a connection on screen.
                ("удалённое".to_owned(), 1),
            ]
        );
    }
}

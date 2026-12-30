//! Server list, filters, grouping and reachability.

use dioxus::prelude::*;

use super::{ACCENT, BAD, GOOD, MUTED, SCREEN_HEAD, components::*, forms::ImportForm};
use crate::engine::{Check, Command, Controller, Frame, Ping};
use crate::labels::plural;

/// The server list's own width, as its header measures it, and the two
/// columns someone dragged to a width of their own (`None`: the default
/// share). Global so the widths survive a change of screen.
static SERVER_LIST_WIDTH: GlobalSignal<f64> = Signal::global(|| 0.0);

static SERVER_FILTER: GlobalSignal<usize> = Signal::global(|| 0);
static SERVER_ORDER: GlobalSignal<usize> = Signal::global(|| 0);

static SERVER_KIND_WIDTH: GlobalSignal<Option<f64>> = Signal::global(|| None);

/// Subscription groups in the server list someone opened or closed, by id.
/// The rest are open only while they hold the server in use.
static GROUP_OPEN: GlobalSignal<std::collections::HashMap<String, bool>> =
    Signal::global(std::collections::HashMap::new);

/// The servers' screen: the list and nothing over it.
///
/// It was a tab of the connection screen, under the status cards, which took
/// a third of the window from a list of dozens; the user asked for the list
/// alone. The connection screen keeps its traffic and its actions.
#[component]
pub(super) fn Servers(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let probing = sweeping(&frame);
    let checks = checking(&frame);
    let none = frame.servers.is_empty();
    rsx! {
        div {
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px",
            div { style: "{SCREEN_HEAD}",
                h4 { style: "margin:0;font-size:21px;white-space:nowrap;flex:none", "Серверы" }
                GivesWay {
                    style: "flex:1;font-size:var(--text-small);color:var(--color-neutral-500)",
                    // The hint that sat under the list, when there is room.
                    parts: vec![plural(frame.servers.len() as u64, "сервер", "сервера", "серверов")],
                }
                // What the screen does to the whole list, where the other
                // screens keep theirs (`Обновить все` on the subscriptions screen).
                // What each number means is in the button's tooltip, before
                // anyone reads it as a promise the tunnel will be this fast.
                div {
                    style: "margin-left:auto;flex:none;align-self:center;display:flex;gap:8px",
                    title: "Проверить отклик: TCP-рукопожатие до сервера, мимо туннеля",
                    Button {
                        compact_label: "Отклик",
                        label: if probing { "Проверяю…" } else { "Проверить отклик" },
                        enabled: !probing && !none,
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::PingAll)
                        },
                        icon: rsx! { crate::icons::Pulse { size: 15, color: ACCENT } },
                    }
                }
                div {
                    style: "flex:none;align-self:center",
                    title: "Проверить доступ: открыть страницу через каждый сервер — дольше, но точнее",
                    Button {
                        compact_label: "Доступ",
                        label: if checks { "Проверяю доступ…" } else { "Проверить доступ" },
                        enabled: !checks && !none,
                        onclick: move |_| controller.send(Command::CheckAll),
                        icon: rsx! { crate::icons::Shield { size: 15, color: ACCENT } },
                    }
                }
            }
            div {
                style: "flex:1;min-height:0;display:flex;flex-direction:column;\
                        padding:16px;background-color:var(--color-surface);\
                        border-radius:12px;box-shadow:var(--shadow-sm)",
                ServerList { frame: frame.clone() }
            }
        }
    }
}

fn server_name_key(tag: &str) -> String {
    tag.trim_start_matches(|c: char| c.is_whitespace() || ('🇦'..='🇿').contains(&c))
        .to_lowercase()
}

fn country_key(tag: &str) -> (bool, String) {
    let code: String = tag
        .chars()
        .filter(|c| ('🇦'..='🇿').contains(c))
        .take(2)
        .map(|c| (b'a' + (c as u32 - '🇦' as u32) as u8) as char)
        .collect();
    if let Some(country) = crate::countries::name(&code) {
        return (false, country.to_lowercase());
    }
    let country = tag.split(',').nth(1).unwrap_or("").trim();
    (country.is_empty(), country.to_lowercase())
}

fn visible_servers(rows: &[crate::engine::ServerRow], filter: usize, order: usize) -> Vec<usize> {
    let mut indices: Vec<_> = (0..rows.len())
        .filter(|&i| match filter {
            1 => rows[i].favorite,
            2 => matches!(rows[i].check, Check::Ok(_)),
            _ => true,
        })
        .collect();
    match order {
        1 => indices.sort_by_key(|&i| {
            let r = &rows[i];
            match (r.prefer_ping, r.check, r.ping) {
                (false, Check::Ok(ms), _) => ms,
                (false, Check::Down, _) => u32::MAX,
                (_, _, Ping::Ok(ms)) => ms,
                _ => u32::MAX,
            }
        }),
        2 => indices
            .sort_by_cached_key(|&i| (country_key(&rows[i].tag), server_name_key(&rows[i].tag))),
        3 => indices.sort_by_cached_key(|&i| server_name_key(&rows[i].tag)),
        _ => {}
    }
    indices
}

/// Every server in the profile, with the one in use marked and the rest a
/// click away.
///
/// Switching restarts the engine, because its config names one server and
/// there is nothing to reload — so the row does not pretend to be instant.
#[component]
fn ServerList(frame: Frame) -> Element {
    // A refresh can put a different server at the same index.
    let armed = use_signal(|| None::<(usize, String)>);
    let filter = SERVER_FILTER();
    let order = SERVER_ORDER();
    let pick_label = if frame.picking {
        let total = frame.servers.len();
        let remaining = frame
            .servers
            .iter()
            .filter(|s| s.check == Check::Probing)
            .count();
        format!("Выбор {}/{total}", total - remaining)
    } else {
        "Выбрать лучший".to_owned()
    };
    let sections = if filter == 0 && order == 0 {
        server_sections(&frame.servers, &GROUP_OPEN())
    } else {
        vec![Section {
            starred: false,
            group: None,
            open: true,
            has_current: false,
            rows: visible_servers(&frame.servers, filter, order),
        }]
    };
    let controller = use_context::<Controller>();
    let busy = checking(&frame) || frame.picking;
    let grid = server_grid();
    let mut drag = use_signal(|| None::<(f64, f64)>);

    rsx! {
        div { style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:7px",
            div { class: "tool-line",
                div { title: "Доступные — серверы, прошедшие проверку доступа",
                    Options { labels: vec!["Все","Избранные","Доступные"], selected:filter, choose:move |i| *SERVER_FILTER.write() = i }
                }
                select { class:"pick", title:"Сортировка серверов", value:"{order}",
                    onchange:move |e| *SERVER_ORDER.write() = e.value().parse().unwrap_or_default(),
                    option { value:"0", selected:order==0, "По группам" }
                    option { value:"1", selected:order==1, "По задержке" }
                    option { value:"2", selected:order==2, "По стране" }
                    option { value:"3", selected:order==3, "По названию" }
                }
                div { style:"margin-left:auto", title:"Проверить все серверы и выбрать самый быстрый из доступных. Отключённый туннель останется отключённым.",
                    Button { label: pick_label,
                        enabled: !busy && !frame.servers.is_empty(),
                        onclick:move |_| controller.send(Command::PickBest),
                        icon:rsx! { crate::icons::Pulse { size:16,color:ACCENT } }
                    }
                }
            }
            div {
                class: "list-head",
                style: "display:grid;{grid};position:relative;padding:0 10px 6px;font-size:var(--text-small);\
                        letter-spacing:.035em;text-transform:uppercase;\
                        color:var(--color-neutral-500);\
                        border-bottom-width:1px;border-bottom-style:solid;border-bottom-color:var(--color-divider)",
                // The content box: the padding and the scrollbar's gutter are
                // left out, as the rows below have them.
                onresize: move |e: ResizeEvent| {
                    if let Ok(size) = e.get_content_box_size() {
                        let width = size.width + SERVER_PAD * 2.0;
                        if (SERVER_LIST_WIDTH() - width).abs() >= 1.0 {
                            *SERVER_LIST_WIDTH.write() = width;
                        }
                    }
                },
                if let Some(c) = server_columns(SERVER_LIST_WIDTH(), SERVER_KIND_WIDTH()) {
                    div {
                        class: "col-grip", style:"left:{SERVER_PAD + c.0}px",
                        title:"Изменить ширину. Двойной клик — сбросить",
                        onmousedown:move |e:MouseEvent| {e.prevent_default();drag.set(Some((e.client_coordinates().x,c.1)));},
                        ondoubleclick:move |_| *SERVER_KIND_WIDTH.write()=None,
                    }
                }
                span { "Сервер и адрес" }
                span { "Протокол" }
                // The hint beside the tabs says it too, and leaves a narrow window.
                span {
                    style: "text-align:right",
                    title: "TCP-рукопожатие до сервера, мимо туннеля",
                    "Отклик"
                }
                span {}
            }
            // Over the whole window while dragging, as the log's bar has it.
            if let Some((from, start)) = drag() {
                div {
                    class: "drag-veil cols",
                    onmousemove: move |e: MouseEvent| {
                        use dioxus::prelude::dioxus_elements::input_data::MouseButton;
                        if !e.held_buttons().contains(MouseButton::Primary) {
                            drag.set(None);
                            return;
                        }
                        let moved = e.client_coordinates().x - from;
                        let width = SERVER_LIST_WIDTH();
                        if let Some((_,kind)) = server_columns(width,Some(start-moved)) {
                            *SERVER_KIND_WIDTH.write()=Some(kind);
                        }
                    },
                    onmouseup: move |_| drag.set(None),
                }
            }

            div { style: "flex:1;min-height:0;overflow-y:scroll;overflow-x:hidden",
                if frame.servers.is_empty() {
                    div { style: "padding:22px 10px;font-size:14.5px;color:var(--color-neutral-600)",
                        "Серверов пока нет"
                    }
                }
                if filter != 0 && !frame.servers.is_empty() && sections.iter().all(|s| s.rows.is_empty()) {
                    div { class:"empty-hint", if filter==1 {"Отметьте серверы звёздочкой"} else {"Нет подтверждённых серверов. Нажмите «Проверить доступ»."} }
                }
                for section in sections {
                    if section.starred {
                        div {
                            key: "head-{section.starred}",
                            style: "display:flex;align-items:center;gap:9px;margin-top:4px;\
                                    padding:9px 10px",
                            crate::icons::Star { size: 15, color: ACCENT, filled: true }
                            span { style: "font-size:14px;font-weight:700", "Избранное" }
                        }
                    }
                    // A subscription's servers sit under its name, closed
                    // unless the server in use is among them.
                    if let Some((id, name)) = section.group.clone() {
                        button {
                            key: "head-{id}",
                            class: "group-head",
                            aria_expanded: "{section.open}",
                            style: "display:flex;align-items:center;gap:9px;margin-top:4px;\
                                    padding:9px 10px;border-radius:4px",
                            onclick: {
                                let open = section.open;
                                move |_| {
                                    GROUP_OPEN.write().insert(id.clone(), !open);
                                }
                            },
                            if section.open {
                                crate::icons::ChevronDown { size: 15, color: MUTED }
                            } else {
                                crate::icons::ChevronRight { size: 15, color: MUTED }
                            }
                            crate::icons::Rss { size: 14, color: ACCENT }
                            span {
                                style: "font-size:14px;font-weight:700;min-width:0;overflow:hidden;\
                                        white-space:nowrap",
                                "{elide(&name, 34)}"
                            }
                            span {
                                style: "font-size:var(--text-small);color:var(--color-neutral-600);white-space:nowrap",
                                "{plural(section.rows.len() as u64, \"сервер\", \"сервера\", \"серверов\")}"
                            }
                            if !section.open && section.has_current {
                                span {
                                    style: "margin-left:auto;font-size:var(--text-small);white-space:nowrap;\
                                            color:var(--color-accent-300)",
                                    "здесь текущий сервер"
                                }
                            }
                        }
                    }
                    if section.open {
                        for index in section.rows.iter().copied() {
                            ServerLine {
                                key: "{index}",
                                index,
                                server: frame.servers[index].clone(),
                                grouped: section.group.is_some(),
                                armed,
                            }
                        }
                    }
                }
            }

            ImportForm { frame: frame.clone(), placeholder: "vless://, trojan://, ss://… или адрес подписки", manual: true }
        }
    }
}

/// Is a sweep under way? Both buttons that start one ask this, so they cannot
/// disagree about whether it is available.
pub(super) fn sweeping(frame: &Frame) -> bool {
    frame.servers.iter().any(|s| s.ping == Ping::Probing)
}

/// Are real checks under way (`Check`)? The same for their buttons.
pub(super) fn checking(frame: &Frame) -> bool {
    frame.servers.iter().any(|s| s.check == Check::Probing)
}

/// The list and tray have one column for two measurements. Show the one
/// requested last and keep both in the tooltip.
pub(super) fn reach_text(server: &crate::engine::ServerRow) -> String {
    if server.prefer_ping {
        return ping_text(server.ping);
    }
    match server.check {
        Check::Ok(ms) => format!("{ms} мс"),
        Check::Down => "нет".to_owned(),
        Check::Probing if server.ping == Ping::Udp || server.ping == Ping::Unknown => {
            "…".to_owned()
        }
        _ => ping_text(server.ping),
    }
}

pub(super) fn reach_tone(server: &crate::engine::ServerRow) -> &'static str {
    if server.prefer_ping {
        return ping_tone(server.ping);
    }
    match server.check {
        // A page through it takes two round trips' worth more than a
        // handshake, so its bands sit higher.
        Check::Ok(ms) if ms < 300 => GOOD,
        Check::Ok(ms) if ms < 800 => "var(--color-accent-2-300)",
        Check::Ok(_) => "var(--color-neutral-400)",
        Check::Down => BAD,
        _ => ping_tone(server.ping),
    }
}

fn reach_title(server: &crate::engine::ServerRow) -> String {
    let handshake = match server.ping {
        Ping::Ok(ms) => format!("рукопожатие TCP — {ms} мс"),
        Ping::Down => "рукопожатие TCP — нет ответа".to_owned(),
        Ping::Udp => {
            "сервер работает по UDP — рукопожатие TCP до него ничего не измерит".to_owned()
        }
        Ping::Probing => "проверяю отклик TCP…".to_owned(),
        Ping::Unknown => String::new(),
    };
    let page = match server.check {
        Check::Ok(ms) => format!("страница через сервер — {ms} мс"),
        Check::Down => "через сервер страница не открылась".to_owned(),
        Check::Probing => "проверяю, открывается ли страница через сервер…".to_owned(),
        Check::Unknown => String::new(),
    };
    let lines = if server.prefer_ping {
        [handshake, page]
    } else {
        [page, handshake]
    };
    lines
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn ping_text(ping: Ping) -> String {
    use Ping;
    match ping {
        Ping::Unknown => "—".to_owned(),
        Ping::Probing => "…".to_owned(),
        Ping::Ok(ms) => format!("{ms} мс"),
        Ping::Down => "нет".to_owned(),
        Ping::Udp => "UDP".to_owned(),
    }
}

/// Three bands, not a gradient: the eye reads "fine / usable / slow" and a
/// per-millisecond colour would only invite comparing numbers that move.
fn ping_tone(ping: Ping) -> &'static str {
    use Ping;
    match ping {
        Ping::Ok(ms) if ms < 120 => GOOD,
        Ping::Ok(ms) if ms < 300 => "var(--color-accent-2-300)",
        Ping::Ok(_) => "var(--color-neutral-400)",
        Ping::Down => BAD,
        Ping::Unknown | Ping::Probing | Ping::Udp => "var(--color-neutral-600)",
    }
}

// --- the server list ------------------------------------------------------------

/// The server and address share the flexible track.
pub(super) const SERVER_COLUMNS: &str =
    "grid-template-columns:minmax(0,1fr) 136px 78px 104px;gap:12px";
const SERVER_FIXED: f64 = 78.0 + 104.0 + 36.0;
const SERVER_PAD: f64 = 10.0;
fn server_columns(width: f64, kind: Option<f64>) -> Option<(f64, f64)> {
    let room = width - 2.0 * SERVER_PAD - SERVER_FIXED;
    if room < 200.0 {
        return None;
    }
    let kind = kind.unwrap_or(136.0).clamp(70.0, (room - 130.0).min(320.0));
    Some((room - kind, kind))
}
fn server_grid() -> String {
    server_columns(SERVER_LIST_WIDTH(), SERVER_KIND_WIDTH()).map_or_else(
        || SERVER_COLUMNS.into(),
        |(_, kind)| format!("grid-template-columns:minmax(0,1fr) {kind}px 78px 104px;gap:12px"),
    )
}

/// A run of the server list: the starred servers, the servers added by hand,
/// or one subscription's.
#[derive(Clone, Debug, PartialEq)]
struct Section {
    /// The starred servers, wherever they came from: always open, first.
    starred: bool,
    /// The subscription's id and name; `None` for servers added by hand.
    group: Option<(String, String)>,
    /// Places in `frame.servers`, which is what a click selects by.
    rows: Vec<usize>,
    open: bool,
    has_current: bool,
}

/// The servers with their places in the list, the starred ones first and the
/// rest in their order: the tray's menus list them so.
pub(super) fn favorites_first(
    servers: &[crate::engine::ServerRow],
) -> Vec<(usize, &crate::engine::ServerRow)> {
    let mut rows: Vec<_> = servers.iter().enumerate().collect();
    rows.sort_by_key(|(_, server)| !server.favorite);
    rows
}

/// The server list in sections: the starred ones first, from wherever they
/// came, then the servers added by hand, then each subscription's under its
/// name, in the order they first appear. A starred server is not shown again
/// in its own section.
///
/// A subscription can bring hundreds of servers, so its group starts closed,
/// unless the server in use is in it; a group someone opened or closed stays
/// the way they left it (`open`).
fn server_sections(
    servers: &[crate::engine::ServerRow],
    open: &std::collections::HashMap<String, bool>,
) -> Vec<Section> {
    let starred: Vec<usize> = servers
        .iter()
        .enumerate()
        .filter(|(_, server)| server.favorite)
        .map(|(i, _)| i)
        .collect();
    let mine: Vec<usize> = servers
        .iter()
        .enumerate()
        .filter(|(_, server)| server.group_id.is_none() && !server.favorite)
        .map(|(i, _)| i)
        .collect();
    let mut sections = Vec::new();
    if !starred.is_empty() {
        sections.push(Section {
            starred: true,
            group: None,
            rows: starred,
            open: true,
            has_current: false,
        });
    }
    if !mine.is_empty() {
        sections.push(Section {
            starred: false,
            group: None,
            rows: mine,
            open: true,
            has_current: false,
        });
    }
    for (i, server) in servers.iter().enumerate() {
        let Some(id) = server.group_id.as_ref().filter(|_| !server.favorite) else {
            continue;
        };
        let existing = sections
            .iter_mut()
            .find(|section| section.group.as_ref().is_some_and(|(known, _)| known == id));
        match existing {
            Some(section) => {
                section.rows.push(i);
                section.has_current |= server.current;
            }
            None => sections.push(Section {
                starred: false,
                group: Some((id.clone(), server.group.clone().unwrap_or_default())),
                rows: vec![i],
                open: false,
                has_current: server.current,
            }),
        }
    }
    for section in &mut sections {
        if let Some((id, _)) = &section.group {
            section.open = open.get(id).copied().unwrap_or(section.has_current);
        }
    }
    sections
}

/// A click selects a server. Deletion requires a separate confirmation.
#[component]
fn ServerLine(
    index: usize,
    server: crate::engine::ServerRow,
    grouped: bool,
    mut armed: Signal<Option<(usize, String)>>,
) -> Element {
    let controller = use_context::<Controller>();
    let select = controller.clone();
    let arming = armed
        .read()
        .as_ref()
        .is_some_and(|(at, tag)| *at == index && tag == &server.tag);
    let grid = server_grid();
    let tag = server.tag.clone();
    let star = controller.clone();
    let star_tag = server.tag.clone();
    let favorite = server.favorite;
    // Indented under its subscription's name. Always present, so a changing
    // value is all the renderer ever sees here (the note at the top).
    let left = if grouped { 30 } else { 10 };
    let title = if server.group.is_some() {
        "Удалить — вернётся при обновлении подписки"
    } else {
        "Удалить"
    };
    rsx! {
        div {
            // Marked by class, not by inline style: see the note in NavItem. A
            // property that vanishes from a style string is restored by the
            // renderer, so the previous server would keep its marker.
            class: if server.current { "srv current" } else { "srv" },
            style: "display:grid;{grid};align-items:center;padding:8px 10px 8px {left}px;\
                    border-radius:4px",
            onclick: move |_| select.send(Command::Select(index)),
            onmouseleave: move |_| {
                if arming {
                    armed.set(None);
                }
            },
            onkeydown: move |e: KeyboardEvent| {
                if arming && e.key() == Key::Escape {
                    armed.set(None);
                }
            },
            button { class:"server-id", aria_pressed: "{server.current}",
                span { title:"{server.tag}", "{server.tag}" }
                small { title:"{server.addr}", "{server.addr}" }
            }
            if arming {
                div {
                    class: "server-confirm",
                    onclick: move |e| e.stop_propagation(),
                    button {
                        class: "quiet-act danger",
                        aria_label: "Удалить сервер {server.tag}",
                        onclick: move |_| {
                            armed.set(None);
                            controller.send(Command::DeleteServer { index, tag: tag.clone() });
                        },
                        "Удалить сервер"
                    }
                    button {
                        class: "quiet-act",
                        autofocus: true,
                        onclick: move |_| armed.set(None),
                        "Отмена"
                    }
                }
            } else {
                span {
                    style: "overflow:hidden;white-space:nowrap;font-size:var(--text-small);color:var(--color-neutral-500)",
                    title: "{server.detail}",
                    "{server.kind}"
                }
                span {
                    style: "text-align:right;font-size:var(--text-small);\
                            font-variant-numeric:tabular-nums;color:{reach_tone(&server)}",
                    title: "{reach_title(&server)}",
                    "{reach_text(&server)}"
                }
                div { style: "display:flex;justify-content:flex-end;gap:4px",
                    // Shown in full on a starred server, as the bin is on a hovered row.
                    div { class: if favorite { "srv-star on" } else { "srv-star" },
                        IconButton {
                            title: if favorite { "Убрать из избранного" } else { "В избранное — выше всех в списке" },
                            enabled: true,
                            onclick: move |_| {
                                star.send(Command::Favorite { index, tag: star_tag.clone(), on: !favorite });
                            },
                            icon: rsx! {
                                crate::icons::Star { size: 17, color: if favorite { ACCENT } else { MUTED }, filled: favorite }
                            },
                        }
                    }
                    div { class: "srv-tools",
                        IconButton {
                            title: "Подробнее: все поля, ссылка, QR-код",
                            enabled: true,
                            onclick: {
                                let controller = controller.clone();
                                let tag = tag.clone();
                                move |_| controller.send(Command::ServerCard { index, tag: tag.clone() })
                            },
                            icon: rsx! { crate::icons::Info { size: 17, color: MUTED } },
                        }
                        IconButton {
                            title,
                            enabled: true,
                            danger: true,
                            onclick: move |_| armed.set(Some((index, tag.clone()))),
                            icon: rsx! {
                                crate::icons::Trash { size: 17, color: MUTED }
                            },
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
    fn dragged_server_columns_still_fit_the_list() {
        for width in [520.0, 700.0, 900.0, 1400.0, 2600.0] {
            for size in [None, Some(-20.0), Some(5000.0)] {
                let (name, kind) = server_columns(width, size).unwrap();
                assert!(name >= 130.0 && kind >= 70.0);
                assert!((name + kind + SERVER_FIXED + 2.0 * SERVER_PAD - width).abs() < 0.01);
            }
        }
        assert_eq!(server_columns(300.0, None), None);
    }

    #[test]
    fn server_views_retain_original_indices_and_require_real_access() {
        use crate::engine::ServerRow;
        let rows = [
            ServerRow {
                tag: "🇫🇷 Paris".into(),
                ping: Ping::Ok(4),
                check: Check::Down,
                ..Default::default()
            },
            ServerRow {
                tag: "🇦🇹 Wien".into(),
                favorite: true,
                check: Check::Ok(55),
                ..Default::default()
            },
            ServerRow {
                tag: "Berlin".into(),
                check: Check::Ok(13),
                ..Default::default()
            },
        ];
        assert_eq!(visible_servers(&rows, 0, 1), [2, 1, 0]);
        assert_eq!(visible_servers(&rows, 1, 0), [1]);
        assert_eq!(visible_servers(&rows, 2, 1), [2, 1]);
        assert_eq!(visible_servers(&rows, 0, 2), [1, 0, 2]);
        assert_eq!(visible_servers(&rows, 0, 3), [2, 0, 1]);
    }

    #[test]
    fn subscription_servers_are_grouped_and_open_where_the_server_in_use_is() {
        use crate::engine::ServerRow;
        let server = |tag: &str, group: Option<(&str, &str)>, current: bool| ServerRow {
            tag: tag.to_owned(),
            current,
            group_id: group.map(|(id, _)| id.to_owned()),
            group: group.map(|(_, name)| name.to_owned()),
            ..ServerRow::default()
        };
        let one = Some(("s1", "Провайдер"));
        let two = Some(("s2", "Второй"));
        let servers = [
            server("mine", None, false),
            server("a", one, false),
            server("b", one, true),
            server("c", two, false),
            server("also mine", None, false),
        ];

        let sections = server_sections(&servers, &Default::default());
        let shape: Vec<(Option<&str>, Vec<usize>, bool)> = sections
            .iter()
            .map(|s| {
                (
                    s.group.as_ref().map(|(id, _)| id.as_str()),
                    s.rows.clone(),
                    s.open,
                )
            })
            .collect();
        assert_eq!(
            shape,
            [
                (None, vec![0, 4], true),
                (Some("s1"), vec![1, 2], true),
                (Some("s2"), vec![3], false),
            ]
        );

        // Opened or closed by hand, a group stays that way.
        let chosen =
            std::collections::HashMap::from([("s1".to_owned(), false), ("s2".to_owned(), true)]);
        let sections = server_sections(&servers, &chosen);
        assert!(!sections[1].open && sections[1].has_current);
        assert!(sections[2].open);

        // A starred server stands first, open, and only there; the tray's
        // menus list the starred first and keep each server's place.
        let mut servers = servers;
        servers[3].favorite = true;
        servers[4].favorite = true;
        let sections = server_sections(&servers, &Default::default());
        let shape: Vec<(bool, Option<&str>, Vec<usize>)> = sections
            .iter()
            .map(|s| {
                (
                    s.starred,
                    s.group.as_ref().map(|(id, _)| id.as_str()),
                    s.rows.clone(),
                )
            })
            .collect();
        assert_eq!(
            shape,
            [
                (true, None, vec![3, 4]),
                (false, None, vec![0]),
                (false, Some("s1"), vec![1, 2]),
            ],
            "«Второй» had only the starred one"
        );
        let order: Vec<usize> = favorites_first(&servers).iter().map(|(i, _)| *i).collect();
        assert_eq!(order, [3, 4, 0, 1, 2]);
    }

    /// Bands, not a gradient — and the distinctions that have to survive
    /// someone tuning the thresholds later.
    #[test]
    fn a_ping_reads_the_same_way_at_a_glance_every_time() {
        // Inside a band the colour does not move; crossing one, it does.
        assert_eq!(ping_tone(Ping::Ok(0)), ping_tone(Ping::Ok(119)));
        assert_ne!(ping_tone(Ping::Ok(119)), ping_tone(Ping::Ok(120)));
        assert_ne!(ping_tone(Ping::Ok(299)), ping_tone(Ping::Ok(300)));

        // However slow, a server that answered is not a server that did not.
        for ms in [0, 119, 120, 299, 300, 4_000] {
            assert_ne!(ping_tone(Ping::Ok(ms)), ping_tone(Ping::Down));
        }

        // And "not measured" is a third thing again: reading it as failure
        // would condemn every server in the list for the second before the
        // first sweep lands.
        assert_ne!(ping_tone(Ping::Unknown), ping_tone(Ping::Down));
        assert_ne!(ping_text(Ping::Unknown), ping_text(Ping::Down));
        assert_eq!(ping_text(Ping::Ok(42)), "42 мс");

        // A server over UDP: the handshake says «UDP», the page through it
        // the number; the page wins whenever there is one.
        let udp = crate::engine::ServerRow {
            ping: Ping::Udp,
            ..Default::default()
        };
        assert_eq!(reach_text(&udp), "UDP");
        let checked = crate::engine::ServerRow {
            ping: Ping::Udp,
            check: Check::Ok(340),
            ..Default::default()
        };
        assert_eq!(reach_text(&checked), "340 мс");
        assert!(reach_title(&checked).contains("страница через сервер — 340 мс"));
        let dead = crate::engine::ServerRow {
            ping: Ping::Ok(40),
            check: Check::Down,
            ..Default::default()
        };
        assert_eq!(
            (reach_text(&dead), reach_tone(&dead)),
            ("нет".to_owned(), BAD)
        );
        let going = crate::engine::ServerRow {
            ping: Ping::Ok(40),
            check: Check::Probing,
            ..Default::default()
        };
        assert_eq!(
            reach_text(&going),
            "40 мс",
            "a handshake stays while the page is on its way"
        );
    }
}

//! Connection controls, status cards and the live traffic chart.

use dioxus::prelude::*;

use super::{
    ACCENT, BUSY, FAILED, IDLE, MUTED, ON, Screen, Tab,
    components::*,
    forms::ImportForm,
    routing::PresetPills,
    servers::{checking, sweeping},
    viewport,
    vpn::VpnChip,
};
use crate::engine::{Command, Controller, Frame, Reveal, State, bytes, rate};
use crate::labels::plural;
use bliss_proto::ProxyMode;

static HIDDEN_UPDATE: GlobalSignal<String> = Signal::global(|| {
    crate::work_dir()
        .ok()
        .and_then(|dir| std::fs::read_to_string(dir.join("hidden-update")).ok())
        .unwrap_or_default()
});

fn notice_title(
    version: &str,
    hidden: &str,
    phase: &crate::engine::UpdatePhase,
) -> Option<&'static str> {
    use crate::engine::UpdatePhase;
    if version.trim().is_empty() || version == hidden {
        return None;
    }
    Some(match phase {
        UpdatePhase::Downloading(..) => "Загрузка обновления",
        UpdatePhase::Ready(_) => "Обновление скачано",
        UpdatePhase::Failed(_) => "Не удалось обновить Bliss",
        _ => "Доступно обновление",
    })
}

#[component]
fn UpdateNotice(
    version: String,
    size: u64,
    phase: crate::engine::UpdatePhase,
    screen: Signal<Screen>,
) -> Element {
    let Some(title) = notice_title(&version, &HIDDEN_UPDATE.read(), &phase) else {
        return rsx! {};
    };
    let size = if size > 0 {
        format!(" · {}", bytes(size))
    } else {
        String::new()
    };
    rsx! {
        div { class: "update-notice", role: "status",
            crate::icons::Refresh { size: 20, color: ACCENT }
            div { style: "flex:1;min-width:0;display:flex;flex-direction:column;gap:2px",
                strong { "{title}" }
                span { "Bliss {version}{size}" }
            }
            button { class: "update-link", onclick: move |_| screen.set(Screen::Settings),
                "К обновлению"
            }
            button { class: "update-hide", title: "Скрыть до следующей версии",
                aria_label: "Скрыть до следующей версии",
                onclick: move |_| {
                    *HIDDEN_UPDATE.write() = version.clone();
                    if let Ok(dir) = crate::work_dir()
                        && let Err(err) = std::fs::write(dir.join("hidden-update"), &version)
                    {
                        tracing::warn!("update notice: {err}");
                    }
                },
                crate::icons::Close { size: 16, color: "currentColor" }
            }
        }
    }
}

#[component]
pub(super) fn Connection(frame: Frame, tab: Signal<Tab>, mut screen: Signal<Screen>) -> Element {
    let reason = frame.error.clone().unwrap_or_default();
    let (dns_text, dns_tone) = super::dns::indicator(&frame);
    let controller = use_context::<Controller>();

    rsx! {
        div {
            style: "flex:1;min-width:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px;overflow:hidden",

            // No heading: the screen opens on the connection itself, its card
            // level with the top of the rail. The heading said «Подключение»
            // over a card that says nothing else, and held the server's name,
            // the presets and the VPN's chip, which are the card's now.

            // Before the first server there is no status to show, so the card
            // that would hold it asks for a server instead.
            if frame.servers.is_empty() {
                AddServerCard { frame: frame.clone() }
            } else {
                StatusCards { frame: frame.clone() }
            }

            if let Some(offer) = frame.update.offer.as_ref() {
                UpdateNotice { version: offer.version.clone(), size: offer.size, phase: frame.update.phase.clone(), screen }
            }

            // The reason a start failed. The engine has always carried it in the
            // frame and the window never read it, so a failure was a red ring
            // saying "Ошибка" and nothing else — the explanation existed only in
            // the log, which is one screen away and not where anyone looks first.
            // Under the cards, which then stay where they always are.
            if let Some(problem) = frame.tun_issue() {
                div { style: "display:flex;align-items:center;gap:12px;padding:10px 14px;background:rgba(229,107,111,.10);border-radius:12px;color:#f2a7ad;font-size:14px",
                    span { style: "flex:1;overflow-wrap:anywhere", "{problem}" }
                    if frame.tun.elevated {
                        Button {
                            label: "Переподключить",
                            enabled: true,
                            onclick: move |_| controller.send(Command::Restart),
                            icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                        }
                    }
                }
            }
            if let Some(err) = &frame.dns_error {
                div { role: "alert", style: "color:#f2a7ad;overflow-wrap:anywhere",
                    "Защита DNS в TUN не настроена: {err}"
                }
            }
            if frame.blocked {
                div { style: "padding:12px;color:#f2a7ad;font-size:14px",
                    "Kill Switch заблокировал интернет. Подключитесь к серверу или выключите защиту в настройках."
                }
            } else if let Some(problem) = frame.protection_error.clone() {
                div { style: "padding:12px;color:#f2a7ad;font-size:14px",
                    "Kill Switch не работает. {problem}"
                }
            }
            if !reason.is_empty() {
                div {
                    style: "flex:none;display:flex;flex-direction:column;gap:9px;\
                            padding:12px;border-radius:12px;\
                            background-color:rgba(229,107,111,.10);\
                            box-shadow:inset 0 0 0 1px rgba(229,107,111,.26)",
                    span {
                        style: "font-size:var(--text-small);line-height:1.45;color:#f2a7ad;\
                                min-width:0;word-break:break-word",
                        "{reason}"
                    }
                    EngineInstall { setup: frame.engine_setup.clone() }
                }
            }

            div {
                style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:11px;\
                        padding:16px;background-color:var(--color-surface);\
                        border-radius:12px;box-shadow:var(--shadow-sm)",

                TabBar {
                    tab,
                    dns: rsx! {
                        button {
                            class: "dns-link {dns_tone}",
                            title: "Открыть защиту DNS",
                            onclick: move |_| screen.set(Screen::Dns),
                            crate::icons::Shield { size: 15, color: "currentColor" }
                            "{dns_text}"
                        }
                    },
                    meta: match tab() {
                        // The rates alone: the axis under the chart already
                        // says it spans the last seconds. Said here too, the
                        // line outgrew the room beside the tabs in the narrowest
                        // window once traffic reached megabytes, and the bar
                        // would hide it and show it again as the numbers moved.
                        Tab::Traffic => rsx! {
                            div {
                                style: "display:flex;align-items:baseline;gap:16px;font-size:var(--text-small);\
                                        font-variant-numeric:tabular-nums",
                                span { style: "color:var(--color-accent-300)", "↓ {rate(frame.down_rate)}" }
                                span { style: "color:var(--color-neutral-400)", "↑ {rate(frame.up_rate)}" }
                            }
                        },
                        Tab::Actions => rsx! {},
                    },
                }

                // Keyed so switching tabs replays the fade rather than swapping
                // the contents in place.
                div {
                    key: "{tab().key()}",
                    class: "screen",
                    style: "flex:1;min-height:0;display:flex;flex-direction:column",
                    match tab() {
                        Tab::Traffic => rsx! { TrafficTab { frame: frame.clone() } },
                        Tab::Actions => rsx! { ActionsTab { frame: frame.clone() } },
                    }
                }
            }
        }
    }
}

/// What the window can do about a missing engine: fetch it, and show how far
/// that has got. It used to name a console command and nothing else — run
/// from PowerShell, a command of this windowed program gives the prompt back
/// at once and prints later — and a window waiting for a click to look again.
#[component]
fn EngineInstall(setup: crate::engine::EngineSetup) -> Element {
    use crate::engine::EngineSetup;
    let controller = use_context::<Controller>();
    match setup {
        EngineSetup::Present => rsx! {},
        EngineSetup::Missing { problem } => rsx! {
            div { style: "display:flex;align-items:center;flex-wrap:wrap;gap:8px 12px",
                Button {
                    label: "Установить движок",
                    enabled: true,
                    onclick: move |_| controller.send(Command::InstallEngine),
                    icon: rsx! { crate::icons::Plus { size: 15, color: ACCENT } },
                }
                span { style: "font-size:var(--text-small);line-height:1.45;color:var(--color-neutral-500)",
                    "xray-core с GitHub, около 15 МБ; подключусь сразу после"
                }
                if let Some(problem) = problem {
                    span {
                        style: "flex-basis:100%;font-size:var(--text-small);line-height:1.45;color:#f2a7ad;\
                                word-break:break-word",
                        "Не вышло: {problem}"
                    }
                }
            }
        },
        EngineSetup::Installing { stage, percent } => rsx! {
            div { style: "display:flex;flex-direction:column;gap:6px;max-width:420px",
                span { style: "font-size:var(--text-small);color:var(--color-accent-2-300)",
                    match percent {
                        Some(percent) => format!("{stage} — {percent}%"),
                        None => format!("{stage}…"),
                    }
                }
                div {
                    style: "height:5px;border-radius:3px;overflow:hidden;\
                            background-color:rgba(239,232,245,.08)",
                    div {
                        style: "height:100%;width:{percent.unwrap_or(0)}%;border-radius:3px;\
                                background-color:#a98ce8",
                    }
                }
            }
        },
    }
}

/// The status card and the numbers beside it, for a window with a server.
#[component]
fn StatusCards(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let (tone, outer, inner) = if frame.tun_issue().is_some() || frame.blocked {
        FAILED
    } else {
        tones(frame.state)
    };
    let on = frame.state.is_on();
    let detail = server_detail(&frame.flow, &frame.fingerprint);
    // The room the server's name has: the page, less the rail, the screen's
    // padding, the numbers' card (narrower under 980px, `.stats-card`), the
    // gap, this card's padding and the ring's column. Redrawn with every
    // frame, so a resize is caught within half a second.
    let (page, _) = viewport();
    let stats = if page <= 980.0 { 190.0 } else { 232.0 };
    let name_room = page - 236.0 - 32.0 - stats - 12.0 - 32.0 - 96.0;
    // Less what shares its line: the presets ("пресет" and a pill a name,
    // about 8.4px a letter at 14px) and the VPN's chip. They give way past
    // under half the line, hiding the pills that do not fit (`PresetPills`).
    let presets: f64 = match frame.routing.presets.as_slice() {
        [] => 0.0,
        names => {
            60.0 + names
                .iter()
                .map(|name| name.chars().count() as f64 * 8.4 + 32.0)
                .sum::<f64>()
        }
    };
    let chip = if frame.vpn.name.is_some() { 72.0 } else { 0.0 };
    let shared = (presets + chip).min(name_room * 0.45);
    let name = elide(&frame.server_tag, letters_in(name_room - shared, 16.0));

    rsx! {
        div { style: "display:flex;gap:12px;align-items:stretch;flex:none",
            div {
                // The night scene behind the status: `.status-card` in app.css.
                class: "status-card",
                style: "flex:1;min-width:0;display:flex;align-items:center;gap:18px;\
                        padding:16px;background-color:var(--color-surface);\
                        border-radius:12px;box-shadow:var(--shadow-sm)",
                div {
                    style: "flex:none;display:flex;flex-direction:column;align-items:center;gap:11px",
                    button {
                        class: "ring",
                        aria_label: if on { "Отключить" } else { "Подключить" },
                        style: "width:78px;height:78px;flex:none;border-radius:50%;display:grid;\
                                place-items:center;border:1px solid {tone};\
                                box-shadow:0 0 34px {outer}, inset 0 0 20px {inner}",
                        title: if on { "Отключить" } else { "Подключить" },
                        onclick: move |_| controller.send(Command::Toggle { was_on: on }),
                        crate::icons::Heart { size: 28, color: tone, filled: on }
                    }
                    TunSwitch { tun: frame.tun.clone() }
                }
                // Everything about the connection in one place: which server,
                // in what state, where, and how it hides. The server's name
                // stood in the screen's heading and its fingerprint among the
                // numbers beside this card, three places for one thing.
                // Clips on a narrow card instead of running under the switch beside it.
                div { style: "flex:1;display:flex;flex-direction:column;gap:4px;min-width:0;overflow:hidden",
                    // The name, and on its line the presets and the VPN's
                    // chip, which stood in the screen's heading.
                    div { style: "display:flex;align-items:center;gap:10px;min-width:0;min-height:26px",
                        // Its own width, already cut to its share in code:
                        // the presets give way to it, hiding the pills that
                        // no longer fit, not the other way round.
                        span {
                            style: "flex:none;max-width:100%;font-weight:700;font-size:16px;line-height:1.3;\
                                    font-family:var(--font-heading);color:var(--color-text);\
                                    white-space:nowrap;overflow:hidden",
                            title: "{frame.server_tag}",
                            "{name}"
                        }
                        if !frame.routing.presets.is_empty() {
                            PresetPills { view: frame.routing.clone() }
                        }
                        if frame.vpn.name.is_some() {
                            VpnChip { vpn: frame.vpn.clone(), alone: frame.routing.presets.is_empty() }
                        }
                    }
                    span {
                        // Longhands, not the `font:` shorthand: see the
                        // note at the top of ui.rs.
                        style: "font-weight:700;font-size:25px;line-height:1.15;\
                                font-family:var(--font-heading);color:{tone}",
                        "{frame.connection_label()}"
                    }
                    span { style: "font-size:14px;color:var(--color-neutral-400);white-space:nowrap",
                        "{address_line(&frame.sni, &frame.server_addr)}"
                    }
                    span {
                        // One line: `VLESS · xhttp · reality · firefox` is long,
                        // and a narrow card drops its tail a part at a time
                        // rather than growing (`GivesWay`, whose look this is;
                        // the uptime is a component, so it is written out).
                        class: "gives-way",
                        style: "font-size:14px;color:var(--color-neutral-500)",
                        span { "\u{200B}" }
                        if on {
                            // Boxed digits, or the tail of this line walks left
                            // and right once a second; see `FIGURE_EM`.
                            span { "В сети " Ticking { text: frame.uptime.clone() } }
                        }
                        for (i, part) in detail.split(" · ").filter(|part| !part.is_empty()).enumerate() {
                            span { key: "{i}",
                                if on || i > 0 { "· {part}" } else { "{part}" }
                            }
                        }
                    }
                    span {
                        class: "listen",
                        style: "align-self:flex-end;font-size:var(--text-small);\
                                color:var(--color-neutral-600);white-space:nowrap",
                        "{frame.listen}"
                    }
                }
            }

            div {
                // Its width is `.stats-card` in app.css, which narrows it in a
                // narrow window so the state word beside it still fits.
                class: "stats-card",
                style: "background-color:var(--color-surface);border-radius:12px;box-shadow:var(--shadow-sm)",
                StatRow {
                    label: "Задержка",
                    value: match frame.latency_ms {
                        Some(ms) => format!("{ms} мс"),
                        None => "—".to_owned(),
                    },
                }
                // The rates were on the traffic tab alone; the fingerprint
                // that stood here is the connection's, and went to its card.
                StatRow { label: "Сейчас ↓", value: rate(frame.down_rate) }
                StatRow { label: "Сейчас ↑", value: rate(frame.up_rate) }
                StatRow { label: "Сессия ↓", value: bytes(frame.down_total) }
                StatRow { label: "Сессия ↑", value: bytes(frame.up_total) }
                StatRow { label: "Соединений", value: frame.active.to_string() }
            }
        }
    }
}

/// Where the server is: its address, and the name its TLS shows when that is
/// another name — REALITY's borrowed site, or a server reached by address.
/// When the name is the host already in the address, it is said once: the
/// card read `host · host:443`.
fn address_line(sni: &str, addr: &str) -> String {
    let host = addr
        .rsplit_once(':')
        .map_or(addr, |(host, _)| host)
        .trim_start_matches('[')
        .trim_end_matches(']');
    // A server without TLS has no name to show, and a line opening on a
    // separator looks like something fell off.
    if sni.is_empty() || sni.eq_ignore_ascii_case(host) {
        addr.to_owned()
    } else {
        format!("{} · {addr}", elide(sni, 26))
    }
}

/// How the connection hides: the protocol, transport and security, then the
/// browser its handshake imitates, when it imitates one.
fn server_detail(flow: &str, fingerprint: &str) -> String {
    match fingerprint {
        "" | "-" => flow.to_owned(),
        fingerprint if flow.is_empty() => fingerprint.to_owned(),
        fingerprint => format!("{flow} · {fingerprint}"),
    }
}

/// What goes through bliss: only what is pointed at its ports, or everything.
///
/// Two positions with a knob that slides between them, under the ring, because
/// it is the second thing about the tunnel a person decides and the first place
/// they look. How each position looks is `.tun-switch` in app.css — the inline
/// style here is one constant string, and only the class and the icons' colour
/// change with the state (the note at the top of ui.rs).
///
/// The right-hand side is where it is *asked* to be, not where it got to: a
/// copy of bliss without administrator rights cannot make an adapter, so the
/// knob moves and the colour says "on its way" rather than "done". The click
/// that could not take effect says why in a line at the bottom of the window.
#[component]
fn TunSwitch(tun: crate::engine::TunView) -> Element {
    let controller = use_context::<Controller>();
    let class = match (tun.on, tun.carrying) {
        (false, _) => "tun-switch",
        (true, true) => "tun-switch on",
        (true, false) => "tun-switch on waiting",
    };
    let (ports, machine) = match (tun.on, tun.carrying) {
        (false, _) => (ACCENT, MUTED),
        (true, true) => (MUTED, ACCENT),
        (true, false) => (MUTED, BUSY.0),
    };
    let title = match (tun.on, tun.carrying, tun.elevated) {
        (false, ..) => "Через Bliss идёт только то, что направили в его порты. \
             Включить TUN — весь трафик машины, включая UDP: звонки, игры, QUIC"
            .to_owned(),
        (true, true, _) => "Весь трафик машины идёт через bliss. Выключить".to_owned(),
        (true, false, false) => format!(
            "TUN включён, но адаптеру не хватает прав: {}",
            bliss_tun::rights_hint()
        ),
        (true, false, true) => "TUN включён, но адаптер не поднялся".to_owned(),
    };

    rsx! {
        button {
            class: "{class}",
            role: "switch",
            aria_checked: "{tun.on}",
            aria_label: "TUN",
            style: "flex:none;display:flex;align-items:center",
            title,
            onclick: {
                let on = tun.on;
                move |_| controller.send(Command::Tun(!on))
            },
            div { class: "tun-knob" }
            div { class: "tun-side",
                crate::icons::Plug { size: 15, color: ports }
            }
            div { class: "tun-side",
                crate::icons::Machine { size: 15, color: machine }
            }
        }
    }
}

/// What the connection screen shows before there is a server: the one thing
/// bliss needs from anyone, asked for in the window rather than in a file.
#[component]
fn AddServerCard(frame: Frame) -> Element {
    rsx! {
        div {
            // The same night scene as the status card it stands in for.
            class: "status-card",
            style: "flex:none;display:flex;flex-direction:column;gap:14px;padding:16px;\
                    background-color:var(--color-surface);border-radius:12px;\
                    box-shadow:var(--shadow-sm)",
            div { style: "display:flex;flex-direction:column;gap:6px;max-width:540px",
                span {
                    style: "font-weight:700;font-size:23px;line-height:1.15;\
                            font-family:var(--font-heading);color:var(--color-text)",
                    "Добавьте сервер"
                }
                span { style: "font-size:14px;line-height:1.5;color:var(--color-neutral-400)",
                    "Вставьте ссылку на сервер или адрес подписки — или нажмите Ctrl+V."
                }
            }
            ImportForm { frame, placeholder: "vless://, trojan://, ss://… или https://… подписки", manual: true }
        }
    }
}

// --- the tabbed card ------------------------------------------------------

#[component]
fn TabBar(mut tab: Signal<Tab>, dns: Element, meta: Element) -> Element {
    rsx! {
        // One line, of one height under every tab. What a tab shows beside the
        // tabs fits on that line whole or wraps onto a second one, which the
        // bar cuts off. The servers' hint used to wrap in place in a window
        // under 1000px wide: the bar grew under that tab alone, and the tabs
        // and the card below them moved 10px on every switch.
        div {
            style: "flex:none;height:30px;overflow:hidden;display:flex;flex-wrap:wrap;\
                    align-items:center;align-content:flex-start;gap:6px",
            for one in [Tab::Traffic, Tab::Actions] {
                button {
                    key: "{one.key()}",
                    aria_pressed: "{tab() == one}",
                    class: if tab() == one { "tab active" } else { "tab" },
                    style: "flex:none;padding:5px 12px;border-radius:4px;\
                            font:700 14.5px/1.35 var(--font-heading)",
                    onclick: move |_| tab.set(one),
                    "{one.label()}"
                }
            }
            {dns}
            div { style: "margin-left:auto;white-space:nowrap", {meta} }
        }
    }
}

/// Download rates over the last twenty seconds, as a line that glides.
///
/// The paths are drawn in the chart's own units, `CHART_STEP` apart and one
/// KB/s to a unit up, so they do not change when only the range does: the
/// group around them carries the range as a transform, which eases
/// (`chart_lift`). The layer glides one step left per tick and starts again on
/// each new sample (`glide_class`); the chart's section in app.css says why
/// each part is there, and `CHART_HOVER` what the pointer reads off it.
#[component]
fn TrafficTab(frame: Frame) -> Element {
    // Two of the samples are past the chart's edges for most of a tick.
    let intervals = frame.history.len().saturating_sub(2) as u128;
    let span_seconds = intervals * crate::engine::TICK.as_millis() / 1000;
    let samples = frame.samples;
    // The sample the tab opened on: until the next one there is no glide in
    // step with the ticks to join.
    let opened = use_hook(move || samples);
    let idle = frame.history.iter().all(|&rate| rate == 0);
    let glide = glide_class(samples, opened, idle);
    let (line, area) = chart_paths(&frame.history);
    let width = CHART_STEP * frame.history.len().saturating_sub(1) as f64;
    let group = format!(
        "transform:translate(0px,{CHART_HEIGHT}px) scale(1,-{:.8})",
        chart_lift(frame.scale)
    );
    let stroke = if idle { CHART_IDLE } else { ACCENT };
    // For the readout under the pointer: each sample's rate, and as the tip
    // writes it.
    let rates = frame
        .history
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let labels = frame
        .history
        .iter()
        .map(|&sample| format!("↓ {}", rate(sample)))
        .collect::<Vec<_>>()
        .join("|");
    rsx! {
        div { style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:9px",
            div { class: "chart", "data-rates": "{rates}", "data-labels": "{labels}",
                div { class: glide,
                    svg {
                        width: "100%",
                        height: "100%",
                        view_box: "0 0 {width} {CHART_HEIGHT}",
                        preserve_aspect_ratio: "none",
                        defs {
                            linearGradient {
                                id: "chart-fill",
                                x1: "0",
                                y1: "1",
                                x2: "0",
                                y2: "0",
                                stop { offset: "0", stop_color: ACCENT, stop_opacity: "0.3" }
                                stop { offset: "1", stop_color: ACCENT, stop_opacity: "0.02" }
                            }
                        }
                        g { class: "chart-scale", style: "{group}",
                            path { d: "{area}", fill: "url(#chart-fill)" }
                            path {
                                d: "{line}",
                                fill: "none",
                                stroke,
                                stroke_width: "1.8",
                                stroke_linejoin: "round",
                                vector_effect: "non-scaling-stroke",
                            }
                        }
                    }
                }
                div { class: "chart-guide" }
                div { class: "chart-dot" }
                div { class: "chart-tip" }
            }
            div {
                style: "display:flex;justify-content:space-between;font-size:var(--text-small);\
                        color:var(--color-neutral-600);font-variant-numeric:tabular-nums",
                span { "−{span_seconds} с" }
                span { "−{span_seconds / 2} с" }
                span { "сейчас" }
            }
        }
    }
}

/// The things one actually does with a client, none of which had a home.
#[component]
fn ActionsTab(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let on = frame.state.is_on();
    // The same guard the list's own button carries. Without it the two buttons
    // for one command disagreed, and this one could start sweep after sweep.
    let probing = sweeping(&frame);
    let refreshing = frame.subscriptions.iter().all(|s| s.fetching);

    rsx! {
        div {
            // As many columns as fit: two in the default window, more when it
            // grows, rather than two cards stretched across a wide screen.
            style: "flex:1;min-height:0;overflow-y:scroll;overflow-x:hidden;display:grid;\
                    grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:9px;\
                    align-content:start;padding-top:2px",

            ActionCard {
                title: if probing { "Проверяю отклик…" } else { "Проверить отклик" },
                enabled: !probing && !frame.servers.is_empty(),
                onclick: {
                    let controller = controller.clone();
                    move |_| controller.send(Command::PingAll)
                },
                icon: rsx! { crate::icons::Pulse { size: 17, color: ACCENT } },
            }
            ActionCard {
                title: if checking(&frame) { "Проверяю доступ…" } else { "Проверить доступ" },
                enabled: !checking(&frame) && !frame.servers.is_empty(),
                onclick: {
                    let controller = controller.clone();
                    move |_| controller.send(Command::CheckAll)
                },
                icon: rsx! { crate::icons::Shield { size: 17, color: ACCENT } },
            }
            ActionCard {
                title: "Перезапустить туннель",
                enabled: on,
                onclick: {
                    let controller = controller.clone();
                    move |_| controller.send(Command::Restart)
                },
                icon: rsx! { crate::icons::Refresh { size: 17, color: ACCENT } },
            }
            ActionCard {
                title: "Папка Bliss",
                enabled: true,
                onclick: {
                    let controller = controller.clone();
                    move |_| controller.send(Command::Reveal(Reveal::WorkDir))
                },
                icon: rsx! { crate::icons::Folder { size: 17, color: ACCENT } },
            }

            if !frame.subscriptions.is_empty() {
                ActionCard {
                    title: if refreshing { "Обновляю подписки…" } else { "Обновить подписки" },
                    hint: plural(frame.subscriptions.len() as u64, "подписка", "подписки", "подписок"),
                    enabled: !refreshing,
                    onclick: {
                        let controller = controller.clone();
                        move |_| controller.send(Command::Refresh(None))
                    },
                    icon: rsx! { crate::icons::Rss { size: 17, color: ACCENT } },
                }
            }

            SystemProxy { frame: frame.clone() }
        }
    }
}

/// The machine's proxy settings, as the three choices every client here offers.
///
/// Laid out as a group of three rather than a switch because the third one is
/// not the opposite of the first: "leave it alone" and "turn it off" are
/// different instructions, and a two-state control cannot say both.
#[component]
fn SystemProxy(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let chosen = frame.proxy_mode;

    // What the machine is actually doing, which is not always what was asked
    // for: "set" waits for the tunnel rather than writing a proxy that points
    // at a port nobody is listening on.
    let state = match (chosen, frame.proxy_applied) {
        (ProxyMode::Set, true) => ("активен", ON.0),
        (ProxyMode::Set, false) => ("применится при подключении", "var(--color-neutral-500)"),
        (ProxyMode::Clear, _) => ("выключен", "var(--color-neutral-400)"),
        (ProxyMode::Unchanged, _) => ("как было", "var(--color-neutral-500)"),
    };

    rsx! {
        div {
            style: "grid-column:1 / -1;display:flex;flex-direction:column;gap:8px;\
                    padding:12px;border-radius:12px;\
                    background-color:rgba(239,232,245,.03)",
            div { style: "display:flex;align-items:center;gap:11px",
                crate::icons::Shield { size: 17, color: ACCENT }
                span { style: "font-size:14.5px", "Системный прокси" }
                span {
                    style: "margin-left:auto;font-size:var(--text-small);color:{state.1}",
                    "{state.0}"
                }
            }
            // Stacked in a narrow card, side by side in a wide one.
            div { style: "display:grid;grid-template-columns:repeat(auto-fit,minmax(230px,1fr));gap:3px",
                for mode in [ProxyMode::Unchanged, ProxyMode::Set, ProxyMode::Clear] {
                    div {
                        key: "{mode.key()}",
                        class: if mode == chosen { "act choice on" } else { "act choice" },
                        style: "display:flex;align-items:center;gap:9px;padding:6px 9px;border-radius:4px;\
                                font-size:var(--text-small);\
                                color:{choice_tint(mode == chosen)}",
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::Proxy(mode))
                        },
                        // A filled dot rather than a tick: three options of
                        // which exactly one holds, which is what a radio means.
                        div {
                            style: "width:13px;height:13px;flex:none;border-radius:50%;\
                                    box-shadow:inset 0 0 0 1px {choice_ring(mode == chosen)};\
                                    display:grid;place-items:center",
                            if mode == chosen {
                                div {
                                    style: "width:6px;height:6px;border-radius:50%;\
                                            background-color:var(--color-accent)",
                                }
                            }
                        }
                        "{mode.label()}"
                    }
                }
            }
        }
    }
}

#[component]
fn ActionCard(
    icon: Element,
    title: String,
    #[props(default)] hint: String,
    enabled: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let tone = if enabled {
        "color:var(--color-neutral-200)"
    } else {
        "color:var(--color-neutral-700)"
    };
    rsx! {
        button {
            // The resting tint and the hover are `.act-card` in app.css. Inline,
            // the tint outranked the hover, and the cards gave no sign of life.
            class: if enabled { "act act-card" } else { "act act-card disabled" },
            disabled: !enabled,
            style: "display:flex;align-items:center;gap:11px;padding:12px;border-radius:12px;{tone}",
            onclick: move |e| if enabled { onclick.call(e) },
            {icon}
            div { style: "display:flex;flex-direction:column;gap:2px;min-width:0",
                span { style: "font-size:14.5px", "{title}" }
                if !hint.is_empty() {
                    span { style: "font-size:var(--text-small);color:var(--color-neutral-600)", "{hint}" }
                }
            }
        }
    }
}

#[component]
fn StatRow(label: String, value: String) -> Element {
    rsx! {
        div {
            span { style: "font-size:var(--text-small);color:var(--color-neutral-500)", "{label}" }
            span { style: "font-size:15px;text-align:right",
                Ticking { text: value }
            }
        }
    }
}

/// Text whose digits keep still while the number under them changes.
///
/// Each digit goes in a box of the widest digit's width and is centred in it —
/// which is what a tabular figure is, and what this font cannot do by itself
/// (`FIGURE_EM`). Everything else keeps its natural width, so a comma or a unit
/// reads as it was drawn.
#[component]
fn Ticking(text: String) -> Element {
    rsx! {
        for (i, glyph) in text.chars().enumerate() {
            if glyph.is_ascii_digit() {
                span { key: "{i}", class: "figure", "{glyph}" }
            } else {
                span { key: "{i}", "{glyph}" }
            }
        }
    }
}

/// Border, outer glow and inner bloom for a state.
pub(super) fn tones(state: State) -> (&'static str, &'static str, &'static str) {
    match state {
        State::Running => ON,
        State::Starting => BUSY,
        State::Stopped => IDLE,
        State::Failed => FAILED,
    }
}

/// Horizontal distance between two samples, in the chart's own units.
const CHART_STEP: f64 = 10.0;
/// The chart's height in its own units. The top of the range stands at
/// `CHART_TOP`, short of the edge, so a line along it is not cut off.
const CHART_HEIGHT: f64 = 100.0;
const CHART_TOP: f64 = 90.0;
/// The line while nothing flows: a quiet baseline, because pink says traffic.
const CHART_IDLE: &str = "rgba(239,232,245,.16)";

/// The classes of the chart's gliding layer.
///
/// A CSS animation starts again only when its name changes, so consecutive
/// samples take two identical glides in turn, by the parity of the count. A
/// chart with nothing to draw, or one opened since the last sample, stands
/// where a glide ends, and the next sample moves it on from exactly there.
/// Should the window ever miss a whole tick, the parity comes back unchanged
/// and that one glide is skipped.
fn glide_class(samples: u64, opened: u64, idle: bool) -> &'static str {
    if idle || samples == opened {
        "glide still"
    } else if samples.is_multiple_of(2) {
        "glide a"
    } else {
        "glide b"
    }
}

/// How far the group around the chart's paths stretches one KB/s, so that the
/// range's top stands at `CHART_TOP`.
fn chart_lift(scale: u64) -> f64 {
    CHART_TOP / (scale.max(1) as f64 / 1024.0)
}

/// The chart's line through its samples and the area under it: `CHART_STEP`
/// apart, one KB/s to a unit, the baseline at zero.
fn chart_paths(history: &[u64]) -> (String, String) {
    let points: Vec<(f64, f64)> = history
        .iter()
        .enumerate()
        .map(|(i, &rate)| (i as f64 * CHART_STEP, rate as f64 / 1024.0))
        .collect();
    let Some(&(first_x, first_y)) = points.first() else {
        return (String::new(), String::new());
    };
    let mut line = format!("M{first_x:.2},{first_y:.2}");
    for [(ax, ay), (bx, by), (x, y)] in monotone_segments(&points) {
        line.push_str(&format!("C{ax:.2},{ay:.2} {bx:.2},{by:.2} {x:.2},{y:.2}"));
    }
    let last_x = points.last().map_or(first_x, |point| point.0);
    let area = format!("{line}L{last_x:.2},0L{first_x:.2},0Z");
    (line, area)
}

/// The Bézier segments of a smooth curve through `points`, whose x rises, that
/// never overshoots them: each segment stays between the two samples it joins.
///
/// A spline that merely looks smooth dips below zero beside a burst and draws
/// traffic that never flowed. The slopes are Fritsch and Carlson's, as in d3's
/// monotone curve: flat at a peak or a trough, and never steeper than twice the
/// gentler of the two secants beside a sample.
fn monotone_segments(points: &[(f64, f64)]) -> Vec<[(f64, f64); 3]> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let secant = |i: usize| (points[i + 1].1 - points[i].1) / (points[i + 1].0 - points[i].0);
    let slope = |i: usize| {
        if i == 0 {
            return secant(0);
        }
        if i == n - 1 {
            return secant(n - 2);
        }
        let (before, after) = (secant(i - 1), secant(i));
        if before * after <= 0.0 {
            return 0.0;
        }
        let (h0, h1) = (points[i].0 - points[i - 1].0, points[i + 1].0 - points[i].0);
        let weighted = (before * h1 + after * h0) / (h0 + h1);
        2.0 * before.signum() * before.abs().min(after.abs()).min(weighted.abs() / 2.0)
    };
    (0..n - 1)
        .map(|i| {
            let ((x0, y0), (x1, y1)) = (points[i], points[i + 1]);
            let third = (x1 - x0) / 3.0;
            [
                (x0 + third, y0 + slope(i) * third),
                (x1 - third, y1 - slope(i + 1) * third),
                (x1, y1),
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::APP_CSS;
    use super::*;

    #[test]
    fn dismissing_an_update_only_hides_that_version() {
        use crate::engine::UpdatePhase;
        assert_eq!(notice_title("1.2.3", "1.2.3", &UpdatePhase::Idle), None);
        assert_eq!(
            notice_title("1.2.4", "1.2.3", &UpdatePhase::Idle),
            Some("Доступно обновление")
        );
        assert_eq!(
            notice_title("1.2.4", "", &UpdatePhase::Downloading(1, 2)),
            Some("Загрузка обновления")
        );
    }

    /// The address line says a name once. The card read `host · host:443`
    /// for every server whose TLS name is its own host.
    #[test]
    fn the_address_line_says_a_name_once() {
        assert_eq!(address_line("a.example", "a.example:443"), "a.example:443");
        assert_eq!(address_line("A.Example", "a.example:443"), "a.example:443");
        assert_eq!(address_line("", "203.0.113.10:443"), "203.0.113.10:443");
        // REALITY borrows another site's name: that is worth saying.
        assert_eq!(
            address_line("www.example.net", "203.0.113.10:443"),
            "www.example.net · 203.0.113.10:443"
        );
        assert_eq!(
            address_line("a.example", "[2001:db8::1]:443"),
            "a.example · [2001:db8::1]:443"
        );
    }

    /// The fingerprint joins the line that says how the connection hides,
    /// and a server whose handshake imitates no browser says nothing of one.
    #[test]
    fn the_fingerprint_joins_the_servers_detail() {
        assert_eq!(
            server_detail("VLESS · xhttp · reality", "firefox"),
            "VLESS · xhttp · reality · firefox"
        );
        assert_eq!(server_detail("Hysteria2", "-"), "Hysteria2");
        assert_eq!(server_detail("VLESS", ""), "VLESS");
    }

    /// The line bends between samples and never beyond them: every point of
    /// every segment lies between the two samples it joins, so it neither dips
    /// under zero beside a burst nor rises over a peak.
    #[test]
    fn the_chart_line_never_overshoots_a_sample() {
        let rates = [
            0u64, 0, 512_000, 0, 30_000, 31_000, 4_000_000, 3_900_000, 0, 0, 1,
        ];
        let points: Vec<(f64, f64)> = rates
            .iter()
            .enumerate()
            .map(|(i, &rate)| (i as f64 * CHART_STEP, rate as f64 / 1024.0))
            .collect();
        let segments = monotone_segments(&points);
        assert_eq!(segments.len(), points.len() - 1);
        for (i, [a, b, end]) in segments.iter().enumerate() {
            let start = points[i];
            assert_eq!(*end, points[i + 1]);
            let (low, high) = (start.1.min(end.1), start.1.max(end.1));
            for step in 0..=100 {
                let t = f64::from(step) / 100.0;
                let u = 1.0 - t;
                let y = u * u * u * start.1
                    + 3.0 * u * u * t * a.1
                    + 3.0 * u * t * t * b.1
                    + t * t * t * end.1;
                assert!(
                    y >= low - 1e-9 && y <= high + 1e-9,
                    "segment {i} at {t}: {y} outside {low}..{high}"
                );
            }
        }
        let (line, area) = chart_paths(&rates);
        assert!(line.starts_with("M0.00,0.00C"), "{line}");
        assert!(area.starts_with(&line) && area.ends_with("L100.00,0L0.00,0Z"));
    }

    /// A new sample starts the glide again; the tab's first frame and an idle
    /// chart stand still; and two samples in a row never share an animation,
    /// or the second would not restart it.
    #[test]
    fn each_new_sample_restarts_the_glide() {
        assert_eq!(
            glide_class(7, 7, false),
            "glide still",
            "opened on this sample"
        );
        assert_eq!(glide_class(9, 7, true), "glide still", "nothing to draw");
        assert_ne!(glide_class(8, 7, false), glide_class(9, 7, false));
        assert_ne!(glide_class(9, 7, false), glide_class(10, 7, false));
        assert!(glide_class(8, 7, false).starts_with("glide "));
    }

    /// The layer is one sample wider than the chart on each side, and a glide
    /// is one sample of its own width over one tick. app.css writes all three
    /// as numbers, which must follow `CHART_SAMPLES` and `TICK`: a glide a
    /// little short or long makes the line jump back or forth on every sample.
    #[test]
    fn the_chart_glides_one_sample_per_tick() {
        let n = crate::engine::CHART_SAMPLES as f64;
        let width = format!("width: {:.1}%", 100.0 * (n - 1.0) / (n - 2.0));
        let glide = format!("translateX(-{:.7}%)", 100.0 / (n - 1.0));
        let tick = format!("{}ms steps(", crate::engine::TICK.as_millis());
        assert_eq!(APP_CSS.matches(&width).count(), 1, "{width}");
        assert_eq!(
            APP_CSS.matches(&glide).count(),
            3,
            "{glide}: two glides and where they end"
        );
        assert_eq!(APP_CSS.matches(&tick).count(), 2, "{tick}");
    }
}

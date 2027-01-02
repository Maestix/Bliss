//! DNS preferences use a draft so typing never switches a live resolver.
use super::{ACCENT, SCREEN_HEAD, SCROLL_COLUMN, components::*};
use crate::engine::{Command, Controller, Frame, State};
use bliss_proto::Doh;
use dioxus::prelude::*;

const PROVIDERS: [(&str, &str); 6] = [
    ("cloudflare", "Cloudflare"),
    ("quad9", "Quad9"),
    ("google", "Google"),
    ("adguard", "AdGuard"),
    ("auto", "Авто"),
    ("custom", "Свой"),
];

#[derive(Clone, Copy, PartialEq)]
enum Pane {
    Server,
    Domains,
    Log,
}

// Reuse the resolver's validation order, including when the user has
// switched panes after editing an incomplete endpoint.
fn draft_error(draft: &Doh) -> Option<(Pane, &'static str)> {
    let error = bliss_core::doh::validate(draft).err()?;
    let server = Doh {
        blocked: String::new(),
        local_domains: String::new(),
        ..draft.clone()
    };
    let pane = if bliss_core::doh::validate(&server).is_err() {
        Pane::Server
    } else {
        Pane::Domains
    };
    Some((pane, error))
}

/// Only the applied policy and a successful lookup/probe may turn the badge green.
pub(super) fn indicator(frame: &Frame) -> (&'static str, &'static str) {
    if frame.dns_error.is_some() {
        ("Ошибка DNS", "failed")
    } else if !frame.doh.enabled {
        ("DoH выключен", "idle")
    } else if frame.state != State::Running || frame.blocked {
        ("DNS · ожидание", "idle")
    } else {
        match frame.dns_status.available {
            None => ("DNS · ожидание", "idle"),
            Some(false) => ("Ошибка DNS", "failed"),
            Some(true) if frame.tun.carrying => ("DNS защищён", "active"),
            Some(true) => ("DoH · только Bliss", "active"),
        }
    }
}

#[component]
pub(super) fn DnsScreen(frame: Frame) -> Element {
    let (label, tone) = indicator(&frame);
    let saved = frame.doh;
    let status = frame.dns_status;
    let provider = PROVIDERS
        .iter()
        .find(|(key, _)| *key == saved.provider)
        .map_or("Не выбран", |(_, name)| *name);
    let connected = frame.state == State::Running && !frame.blocked && !status.line.is_empty();
    let controller = use_context::<Controller>();
    let mut config = use_signal(|| saved.clone());
    let mut pane = use_signal(|| Pane::Server);
    let draft = config();
    let changed = draft != saved;
    let ready = !changed && saved.enabled && connected;
    let action = controller.clone();
    let clear = controller.clone();
    let invalid = draft_error(&draft);
    rsx! {
        div { class: "dns-page",
            div { style: SCREEN_HEAD,
                h4 { style: "margin:0;font-size:21px", "Защита DNS" }
            }
            div { class: "dns-scroll", style: SCROLL_COLUMN,
                section { class: "dns-card dns-summary",
                    div { class: "dns-head",
                        div { class: "dns-health {tone}",
                            crate::icons::Shield { size: 22, color: "currentColor" }
                            "{label}"
                        }
                        CheckRow {
                            title: "DNS через HTTPS (DoH)",
                            checked: draft.enabled,
                            enabled: true,
                            onclick: move |_| config.write().enabled = !draft.enabled,
                        }
                    }
                    if let Some(error) = &frame.dns_error {
                        div { class: "dns-error", role: "alert",
                            "Не удалось настроить DNS в TUN. {error}"
                        }
                    }
                    if saved.enabled {
                        div { class: "dns-head",
                            div { class: "dns-status",
                                if connected {
                                    span { "{status.line} · В кеше {status.cached}" }
                                    if !status.results.is_empty() {
                                        span { class: "dns-note", "{status.results}" }
                                    }
                                } else {
                                    span { "Провайдер · {provider}" }
                                    span { class: "dns-note",
                                        "Для проверки подключитесь к серверу"
                                    }
                                }
                            }
                            Button {
                                icon: rsx! {
                                    crate::icons::Refresh { size: 15, color: ACCENT }
                                },
                                label: if status.testing { "Проверяю…" } else { "Проверить DNS" },
                                enabled: ready && !status.testing,
                                onclick: move |_| action.send(Command::ProbeDns),
                            }
                        }
                    } else if !draft.enabled {
                        span { class: "dns-note",
                            "Включите DNS через HTTPS, чтобы шифровать запросы к DNS-серверу, блокировать домены и настроить локальную сеть."
                        }
                    }
                }
                if draft.enabled || changed || invalid.is_some() {
                    section { class: "dns-card",
                        if draft.enabled {
                            div {
                                class: "dns-nav",
                                role: "group",
                                aria_label: "Настройки DNS",
                                for (id, title) in [
                                    (Pane::Server, "Серверы"),
                                    (Pane::Domains, "Домены"),
                                    (Pane::Log, "Журнал"),
                                ]
                                {
                                    button {
                                        key: "{title}",
                                        aria_pressed: "{pane() == id}",
                                        onclick: move |_| pane.set(id),
                                        match id {
                                            Pane::Server => rsx! {
                                                crate::icons::Plug { size: 16, color: "currentColor" }
                                            },
                                            Pane::Domains => rsx! {
                                                crate::icons::Split { size: 16, color: "currentColor" }
                                            },
                                            Pane::Log => rsx! {
                                                crate::icons::Terminal { size: 16, color: "currentColor" }
                                            },
                                        }
                                        "{title}"
                                    }
                                }
                            }
                            match pane() {
                                Pane::Server => rsx! {
                                    ServerPane { config }
                                },
                                Pane::Domains => rsx! {
                                    DomainsPane { config }
                                },
                                Pane::Log => rsx! {
                                    div { class: "dns-stack",
                                        div { class: "dns-head",
                                            CheckRow {
                                                title: "Вести журнал запросов",
                                                hint: "Последние 20 запросов хранятся только в памяти.",
                                                checked: draft.log,
                                                enabled: true,
                                                onclick: move |_| config.write().log = !draft.log,
                                            }
                                            Button {
                                                icon: rsx! {
                                                    crate::icons::Trash { size: 15, color: ACCENT }
                                                },
                                                label: "Очистить кеш и журнал",
                                                enabled: ready,
                                                onclick: move |_| clear.send(Command::ClearDns),
                                            }
                                        }
                                        if draft.log && saved.log {
                                            Journal { rows: status.log.clone() }
                                        }
                                    }
                                },
                            }
                        }
                        if changed || invalid.is_some() {
                            div { class: "dns-footer",
                                if let Some((target, error)) = invalid {
                                    div { class: "dns-error", role: "alert",
                                        if pane() != target {
                                            button {
                                                class: "quiet-act",
                                                onclick: move |_| pane.set(target),
                                                if target == Pane::Server {
                                                    "Сервер"
                                                } else {
                                                    "Домены"
                                                }
                                            }
                                        }
                                        "{error}"
                                    }
                                } else {
                                    span { class: "dns-note",
                                        "Изменения не применены"
                                    }
                                }
                                div { class: "tool-line",
                                    QuietButton {
                                        icon: rsx! {},
                                        label: "Отменить",
                                        onclick: move |_| config.set(saved.clone()),
                                    }
                                    Button {
                                        icon: rsx! {
                                            crate::icons::Check { size: 15, color: ACCENT }
                                        },
                                        label: "Применить",
                                        enabled: changed && invalid.is_none(),
                                        onclick: move |_| controller.send(Command::SetDoh(Box::new(config()))),
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn matches_lookup(entry: &bliss_core::doh::Lookup, query: &str) -> bool {
    entry.domain.contains(query) || entry.kind.to_ascii_lowercase().contains(query)
}

#[component]
fn Journal(rows: Vec<bliss_core::doh::Lookup>) -> Element {
    let mut search = use_signal(String::new);
    let query = search.read().trim().to_ascii_lowercase();
    let zone = jiff::tz::TimeZone::system();
    let filtered: Vec<_> = rows
        .iter()
        .filter(|row| matches_lookup(row, &query))
        .collect();
    rsx! {
        div { class: "dns-field",
            input {
                class: "field",
                r#type: "search",
                placeholder: "Поиск по домену или типу запроса",
                aria_label: "Поиск в журнале DNS",
                value: "{search}",
                autocomplete: "off",
                spellcheck: "false",
                oninput: move |e| search.set(e.value()),
            }
        }
        if filtered.is_empty() {
            span { class: "dns-note",
                if rows.is_empty() {
                    "Запросов пока нет"
                } else {
                    "По этому запросу ничего не найдено"
                }
            }
        } else {
            table { class: "dns-log", aria_label: "Запросы DNS",
                thead {
                    tr {
                        th { scope: "col", "Время" }
                        th { scope: "col", "Домен" }
                        th { scope: "col", "Тип" }
                    }
                }
                tbody {
                    for row in filtered {
                        tr {
                            td {
                                {
                                    jiff::Timestamp::from_second(row.at as i64)
                                        .map(|t| t.to_zoned(zone.clone()).strftime("%H:%M:%S").to_string())
                                        .unwrap_or_default()
                                }
                            }
                            td { "{row.domain}" }
                            td { "{row.kind}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ServerPane(mut config: Signal<Doh>) -> Element {
    let draft = config.read();
    let next = match draft.provider.as_str() {
        "cloudflare" => "Quad9",
        "auto" => "следующий по скорости",
        _ => "Cloudflare",
    };
    rsx! {
        div { class: "dns-stack",
            div {
                class: "dns-providers",
                role: "group",
                aria_label: "Провайдер DoH",
                for (key, title) in PROVIDERS {
                    button {
                        key: "{key}",
                        class: if draft.provider == key { "pick chosen" } else { "pick" },
                        aria_pressed: "{draft.provider == key}",
                        onclick: move |_| config.write().provider = key.into(),
                        "{title}"
                    }
                }
            }
            if draft.provider == "custom" {
                Endpoint { config, local: false }
            } else if draft.provider == "auto" {
                span { class: "dns-note",
                    "При подключении и проверке Bliss выбирает самый быстрый из трёх серверов — Cloudflare, Quad9 и Google."
                }
            } else if draft.provider == "adguard" {
                span { class: "dns-note",
                    "AdGuard блокирует рекламу и трекеры. Резервный Cloudflare их не фильтрует."
                }
            }
            div { class: "dns-pair",
                CheckRow {
                    title: "Через выбранный прокси",
                    checked: draft.proxy,
                    enabled: true,
                    onclick: move |_| {
                        let mut c = config.write();
                        c.proxy = !c.proxy;
                    },
                }
                CheckRow {
                    title: "Резервный DoH · {next}",
                    checked: draft.fallback,
                    enabled: true,
                    onclick: move |_| {
                        let mut c = config.write();
                        c.fallback = !c.fallback;
                    },
                }
            }
            span { class: "dns-note",
                "В режиме TUN Bliss перехватывает DNS на порту 53. Без TUN защищает только запросы, которые получает сам. При ошибке на обычный DNS не переключается."
            }
        }
    }
}

#[component]
fn DomainsPane(mut config: Signal<Doh>) -> Element {
    let draft = config.read();
    rsx! {
        div { class: "dns-stack",
            div { class: "dns-pair",
                DomainList {
                    title: "Блокировать с поддоменами",
                    hint: "ads.example.net, tracker.example.net",
                    value: draft.blocked.clone(),
                    edit: move |v| config.write().blocked = v,
                }
                DomainList {
                    title: "Локальные домены",
                    hint: "lan, home.arpa",
                    value: draft.local_domains.clone(),
                    edit: move |v| config.write().local_domains = v,
                }
            }
            span { class: "dns-note",
                "Разделяйте домены запятыми или переносами строк. Локальные имена не уходят в публичный DNS. Для них укажите отдельный DoH или используйте DNS рабочего VPN."
            }
            if !draft.local_domains.trim().is_empty() {
                Endpoint { config, local: true }
            }
            CheckRow {
                title: "DNS рабочего VPN для его правил",
                hint: if draft.vpn { "Если правило по порту или программе допускает VPN, Bliss отправит запрос на DNS рабочего VPN. Без VPN такие имена могут не открыться." } else { "" },
                checked: draft.vpn,
                enabled: true,
                onclick: move |_| {
                    let mut c = config.write();
                    c.vpn = !c.vpn;
                },
            }
        }
    }
}

#[component]
fn DomainList(
    title: &'static str,
    hint: &'static str,
    value: String,
    edit: EventHandler<String>,
) -> Element {
    rsx! {
        label { class: "dns-field",
            "{title}"
            textarea {
                class: "field",
                rows: "2",
                placeholder: "{hint}",
                value: "{value}",
                autocomplete: "off",
                spellcheck: "false",
                oninput: move |e| edit.call(e.value()),
            }
        }
    }
}

#[component]
fn Endpoint(mut config: Signal<Doh>, local: bool) -> Element {
    let draft = config.read();
    let (url, ip) = if local {
        (&draft.local_url, &draft.local_ip)
    } else {
        (&draft.custom, &draft.ip)
    };
    rsx! {
        div { class: "dns-endpoint",
            label { class: "dns-field",
                if local {
                    "Локальный DoH · напрямую"
                } else {
                    "Адрес DoH"
                }
                input {
                    class: "field",
                    placeholder: "https://dns.example.net/dns-query",
                    value: "{url}",
                    autocomplete: "off",
                    spellcheck: "false",
                    oninput: move |e| {
                        if local {
                            config.write().local_url = e.value()
                        } else {
                            config.write().custom = e.value()
                        }
                    },
                }
            }
            label { class: "dns-field",
                "IPv4 сервера"
                input {
                    class: "field",
                    placeholder: if local { "192.168.1.2" } else { "203.0.113.1" },
                    value: "{ip}",
                    autocomplete: "off",
                    spellcheck: "false",
                    oninput: move |e| {
                        if local {
                            config.write().local_ip = e.value()
                        } else {
                            config.write().ip = e.value()
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_requires_an_active_session_and_distinguishes_partial_coverage() {
        let mut frame = Frame::default();
        frame.doh.enabled = true;
        frame.dns_status.available = Some(true);
        assert_eq!(indicator(&frame).1, "idle");
        frame.state = State::Starting;
        assert_eq!(indicator(&frame).1, "idle");
        frame.state = State::Running;
        assert_eq!(indicator(&frame).0, "DoH · только Bliss");
        frame.tun.carrying = true;
        assert_eq!(indicator(&frame).0, "DNS защищён");
        frame.dns_status.available = None;
        assert_eq!(indicator(&frame).1, "idle");
        frame.dns_status.available = Some(false);
        assert_eq!(indicator(&frame).1, "failed");
        frame.dns_status.available = Some(true);
        frame.dns_error = Some("adapter stopped".into());
        assert_eq!(indicator(&frame).1, "failed");
    }

    #[test]
    fn journal_matches_domains_and_record_types() {
        let row = bliss_core::doh::Lookup {
            at: 0,
            domain: "app.example.net".into(),
            kind: "AAAA".into(),
        };
        assert!(matches_lookup(&row, "example"));
        assert!(matches_lookup(&row, "aaaa"));
        assert!(!matches_lookup(&row, "https"));
    }

    #[test]
    fn validation_points_to_the_pane_that_can_fix_it() {
        let mut draft = Doh {
            enabled: true,
            provider: "custom".into(),
            local_domains: "lan, home.arpa".into(),
            blocked: "ads.example.net\ntracker.example.net".into(),
            ..Doh::default()
        };
        assert!(matches!(draft_error(&draft), Some((Pane::Server, _))));
        draft.custom = "https://dns.example.net/dns-query".into();
        draft.ip = "203.0.113.1".into();
        assert!(matches!(draft_error(&draft), Some((Pane::Domains, _))));
        draft.local_url = "https://dns.home.arpa/dns-query".into();
        draft.local_ip = "192.168.1.2".into();
        assert!(draft_error(&draft).is_none());
        draft.blocked = "https://example.net".into();
        assert!(matches!(draft_error(&draft), Some((Pane::Domains, _))));
        draft.enabled = false;
        assert!(draft_error(&draft).is_none());
    }
}

//! Preferences, updates and geodata.

use dioxus::prelude::*;

use super::{
    ACCENT, Appearance, LOOK, SCREEN_HEAD, SCROLL_COLUMN, components::*, save_look, vpn::VpnCard,
};
use crate::engine::{Command, Controller, Frame, GeoView, bytes};

/// Preferences and maintenance for this installation of Bliss.
#[component]
pub(super) fn Settings(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    // Read again whenever the screen opens: Task Manager can switch the entry
    // off, and another copy of bliss take it over, while this one runs.
    use_hook({
        let controller = controller.clone();
        move || controller.send(Command::ReadStartup)
    });
    let prefs = LOOK();
    let startup = frame.startup.clone();
    let update_card = || {
        rsx! {
            UpdateCard {
                update: frame.update.clone(),
                engine_busy: matches!(frame.engine_setup, crate::engine::EngineSetup::Installing { .. }),
            }
        }
    };
    let (on, minimized, admin) = (startup.on, startup.minimized, startup.admin);
    const NOTE: &str =
        "padding:2px 0 4px 29px;font-size:var(--text-small);line-height:1.45;color:#cbbaf4";

    rsx! {
        div {
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px",
            div { style: "{SCREEN_HEAD}",
                h4 { style: "margin:0;font-size:21px;white-space:nowrap;flex:none", "Настройки" }
            }

            div {
                style: "{SCROLL_COLUMN};\
                        display:flex;flex-direction:column;gap:12px",
                if frame.update.offer.is_some() {
                    {update_card()}
                }
                div {
                    style: "flex:none;display:flex;flex-direction:column;gap:4px;padding:16px;\
                            background-color:var(--color-surface);border-radius:12px;\
                            box-shadow:var(--shadow-sm)",
                    div {class:"section-title",crate::icons::Gear {size:18,color:ACCENT} "Основные"}
                    div {class:"setting-line","Оформление"
                        Options {labels:vec!["Роза","Сирень","Мята"],selected:prefs.palette,choose:move |i|save_look(Appearance{palette:i,..LOOK()})}
                    }
                    div {class:"setting-line",title:"Относительно автоматического масштаба. Зависит от размера окна.","Масштаб"
                        Options {labels:vec!["Авто","90%","110%","120%"],selected:prefs.scale,choose:move |i|save_look(Appearance{scale:i,..LOOK()})}
                    }
                    CheckRow {title:"Компактный режим",checked:prefs.compact,enabled:true,
                        onclick:move |_|save_look(Appearance{compact:!prefs.compact,..LOOK()})}
                    CheckRow {
                        checked: on,
                        enabled: true,
                        title: if cfg!(windows) {
                            "Запускать вместе с Windows"
                        } else {
                            "Запускать при входе в систему"
                        },
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::Startup { admin, on: !on, minimized })
                        },
                    }
                    // Only for an entry that exists: the flag is part of it.
                    CheckRow {
                        checked: on && minimized,
                        enabled: on,
                        title: "Запускать свёрнутым в трей",
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::Startup { admin, on: true, minimized: !minimized })
                        },
                    }
                    if cfg!(windows) {
                        CheckRow {
                            checked: on && admin,
                            enabled: on,
                            title: "Запрашивать права администратора при входе",
                            onclick: {
                                let controller = controller.clone();
                                move |_| controller.send(Command::Startup { on: true, minimized, admin: !admin })
                            },
                        }
                        if on && admin {
                            span { style: NOTE, "Для TUN и Kill Switch. При каждом входе Windows запросит подтверждение. Если отменить, Bliss не запустится." }
                        }
                    }
                    // Linux: an entry in the application menu, which is also
                    // where a Wayland desktop takes the window's icon from.
                    if let Some(listed) = startup.menu {
                        CheckRow {
                            checked: listed,
                            enabled: true,
                            title: "Значок в меню приложений",
                            onclick: {
                                let controller = controller.clone();
                                move |_| controller.send(Command::MenuEntry(!listed))
                            },
                        }
                    }
                    if startup.switched_off {
                        span { style: NOTE,
                            if cfg!(windows) {
                                "Автозапуск выключен в Диспетчере задач. Поставьте галочку, и \
                                 Bliss включит его снова."
                            } else {
                                "Автозапуск выключен в настройках рабочего стола. Поставьте \
                                 галочку, и Bliss включит его снова."
                            }
                        }
                    }
                    if let Some(path) = startup.elsewhere.clone() {
                        div { style: "display:flex;align-items:center;flex-wrap:wrap;gap:8px 12px;\
                                      padding:2px 0 4px 29px",
                            span {
                                style: "min-width:0;font-size:var(--text-small);line-height:1.45;color:#cbbaf4;\
                                        word-break:break-all",
                                "При входе в систему запускается другая копия: {path}"
                            }
                            Button {
                                label: "Запускать эту",
                                enabled: true,
                                onclick: {
                                    let controller = controller.clone();
                                    move |_| controller.send(Command::Startup { admin, on: true, minimized })
                                },
                                icon: rsx! { crate::icons::Check { size: 15, color: ACCENT } },
                            }
                        }
                    }
                    if let Some(problem) = startup.problem.clone() {
                        span {
                            style: "padding:2px 0 4px 29px;font-size:var(--text-small);line-height:1.45;color:#f2a7ad",
                            "{problem}"
                        }
                    }
                }
                if cfg!(windows) {
                    div {
                        style: "flex:none;display:flex;flex-direction:column;gap:4px;padding:16px;background-color:var(--color-surface);border-radius:12px;box-shadow:var(--shadow-sm)",
                        div { class:"section-title", crate::icons::Shield {size:18,color:ACCENT} "Безопасность"
                            span {class:"protection-state",
                                if frame.blocked {"Интернет заблокирован"}
                                else if !frame.kill_switch {"Выключено"}
                                else if frame.protection_error.is_some() {"Ошибка защиты"}
                                else {"В ожидании обрыва"}
                            }
                        }
                        CheckRow {
                            checked: frame.kill_switch,
                            enabled: true,
                            title: "Kill Switch",
                            onclick: {
                                let controller = controller.clone();
                                let on = frame.kill_switch;
                                move |_| controller.send(Command::KillSwitch(!on))
                            },
                        }
                        span { style: "{NOTE}",
                            "Блокировать интернет на всём ПК при обрыве, смене сервера и ручном отключении. Блокировка снимается после проверки соединения, при выключении защиты или выходе из Bliss. Нужны права администратора."
                        }
                        if let Some(problem) = frame.protection_error.clone() {
                            span { style: "{NOTE};color:#f2a7ad", "Защита не работает. {problem}" }

                        }
                    }
                }
                if frame.update.offer.is_none() {
                    {update_card()}
                }
                GeoCard { geo: frame.geo.clone() }
                VpnCard { vpn: frame.vpn.clone() }
                AboutCard {}
            }
        }
    }
}

/// Who made bliss and on what terms. The author's line is the additional term
/// of the licence (GPL-3.0, section 7(b), see NOTICE): versions passed on keep it.
#[component]
fn AboutCard() -> Element {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    rsx! {
        div {
            style: "flex:none;display:flex;flex-direction:column;gap:4px;padding:16px;                    background-color:var(--color-surface);border-radius:12px;                    box-shadow:var(--shadow-sm)",
            div {class:"section-title",crate::icons::Info {size:18,color:ACCENT} "О программе"}
            span { style: "font-size:14.5px", "Bliss {VERSION}" }
            span {
                style: "font-size:var(--text-small);line-height:1.45;color:var(--color-neutral-600)",
                "Автор: Maestix · лицензия GPL-3.0 · github.com/Maestix/bliss"
            }
        }
    }
}

/// bliss's own updates: this version, a newer one on GitHub with what it
/// says about itself, and the button — on Windows it puts the new version
/// in place and restarts into it, on Linux it opens the release's page,
/// since a `.deb` is apt's to replace and a replaced binary loses the
/// capability TUN needs. Checked every six hours by itself.
#[component]
fn UpdateCard(update: crate::engine::UpdateView, engine_busy: bool) -> Element {
    use crate::engine::UpdatePhase;
    let controller = use_context::<Controller>();
    let busy = matches!(
        update.phase,
        UpdatePhase::Checking | UpdatePhase::Downloading(..) | UpdatePhase::Ready(_)
    );
    let (status, failed) = match (&update.phase, &update.offer) {
        (UpdatePhase::Checking, _) => ("Спрашиваю GitHub…".to_owned(), false),
        (UpdatePhase::Downloading(got, total), _) if *total > 0 => (
            format!("Скачиваю… {} из {}", bytes(*got), bytes(*total)),
            false,
        ),
        (UpdatePhase::Downloading(got, _), _) => (format!("Скачиваю… {}", bytes(*got)), false),
        (UpdatePhase::Ready(_), _) => ("Готово, перезапускаюсь…".to_owned(), false),
        (UpdatePhase::Failed(why), _) => (format!("Не вышло: {why}"), true),
        (UpdatePhase::Idle, Some(offer)) => (
            format!("Вышла версия {} · {}", offer.version, bytes(offer.size)),
            false,
        ),
        (UpdatePhase::Idle, None) => match update.checked {
            Some(at) => (
                format!(
                    "Это последняя версия · проверено {}",
                    ago(at, jiff::Timestamp::now().as_second())
                ),
                false,
            ),
            None => ("Ещё не проверялось".to_owned(), false),
        },
    };
    let status_color = if failed {
        "#f2a7ad"
    } else {
        "var(--color-neutral-600)"
    };
    rsx! {
        div {
            style: "flex:none;display:flex;flex-direction:column;gap:4px;padding:16px;\
                    background-color:var(--color-surface);border-radius:12px;\
                    box-shadow:var(--shadow-sm)",
            div {class:"section-title",crate::icons::Refresh {size:18,color:ACCENT} "Обновления"}
            if let Some(offer) = update.offer.as_ref().filter(|o| !o.notes.is_empty()) {
                span {
                    style: "font-size:var(--text-small);line-height:1.45;color:#cbbaf4;white-space:pre-wrap;\
                            max-height:120px;overflow-y:scroll;overflow-x:hidden;padding:0 0 6px",
                    "{offer.notes}"
                }
            }
            span {
                style: "padding:4px 0 4px;font-size:var(--text-small);line-height:1.45;color:{status_color}",
                "{status}"
            }
            div { style: "display:flex;flex-wrap:wrap;gap:8px;padding:0 0 4px",
                if let Some(offer) = update.offer.clone() {
                    if update.installs {
                        Button {
                            label: "Обновить до {offer.version}",
                            enabled: !busy,
                            onclick: {
                                let controller = controller.clone();
                                move |_| controller.send(Command::UpdateInstall)
                            },
                            icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                        }
                    }
                    QuietButton {
                        label: "Страница релиза",
                        icon: rsx! { crate::icons::Globe { size: 14, color: ACCENT } },
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::Reveal(crate::engine::Reveal::UpdatePage))
                        },
                    }
                } else {
                    Button {
                        label: "Проверить",
                        enabled: !busy,
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::UpdateCheck)
                        },
                        icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                    }
                }
            }
            if let Some(engine) = update.engine.clone() {
                div { style: "display:flex;align-items:center;flex-wrap:wrap;gap:8px 12px;padding:8px 0 0",
                    span { style: "font-size:var(--text-small);color:var(--color-neutral-600)",
                        if let Some(newer) = update.engine_offer.clone() {
                            "xray-core {engine} → {newer}"
                        } else {
                            "xray-core {engine}"
                        }
                    }
                    if update.engine_offer.is_some() {
                        Button {
                            label: if engine_busy { "Обновляю движок…" } else { "Обновить движок" },
                            enabled: !engine_busy,
                            onclick: {
                                let controller = controller.clone();
                                move |_| controller.send(Command::EngineUpdate)
                            },
                            icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                        }
                    } else {
                        QuietButton {
                            label: if update.engine_checking { "Проверяю…" } else { "Проверить движок" },
                            onclick: {
                                let controller = controller.clone();
                                move |_| controller.send(Command::EngineCheck)
                            },
                            icon: rsx! { crate::icons::Refresh { size: 14, color: ACCENT } },
                        }
                    }
                }
            }
        }
    }
}

/// The rule sets, `geoip.dat` and `geosite.dat`: which list they come from,
/// what is on the disk, and the button. A category rule (`geosite:youtube`)
/// decides nothing until they are here; the engine's own archive brings a
/// pair, and this is how they are changed or kept fresh. As on the phone.
#[component]
fn GeoCard(geo: GeoView) -> Element {
    let controller = use_context::<Controller>();
    let busy = geo.fetching.is_some();
    let here = geo.ip.is_some() && geo.site.is_some();
    let (status, failed) = geo_status(&geo, jiff::Timestamp::now().as_second());
    let status_color = if failed {
        "#f2a7ad"
    } else {
        "var(--color-neutral-600)"
    };
    rsx! {
        div {
            style: "flex:none;display:flex;flex-direction:column;gap:4px;padding:16px;\
                    background-color:var(--color-surface);border-radius:12px;\
                    box-shadow:var(--shadow-sm)",
            div {class:"section-title",crate::icons::Globe {size:18,color:ACCENT} "Геоданные"}
            for source in crate::rule_sets::SOURCES.iter() {
                {
                    let on = source.key == geo.source;
                    let class = match (on, busy) {
                        (true, _) => "geo-source on",
                        (false, true) => "geo-source disabled",
                        (false, false) => "geo-source",
                    };
                    let key = source.key.to_owned();
                    let controller = controller.clone();
                    rsx! {
                        div {
                            key: "{source.key}",
                            class: "{class}",
                            style: "display:flex;align-items:center;gap:12px;margin:0 -10px;\
                                    padding:9px 10px;border-radius:4px",
                            onclick: move |_| if !busy && !on {
                                controller.send(Command::GeoUpdate(Some(key.clone())))
                            },
                            div { class: "geo-dot",
                                if on {
                                    div { class: "geo-dot-in" }
                                }
                            }
                            div { style: "display:flex;flex-direction:column;gap:2px;min-width:0",
                                span { style: "font-size:14.5px", "{source.name}" }
                                span {
                                    style: "font-size:var(--text-small);line-height:1.45;color:var(--color-neutral-600)",
                                    "{source.about}"
                                }
                            }
                        }
                    }
                }
            }
            span {
                style: "padding:8px 0 4px;font-size:var(--text-small);line-height:1.45;color:{status_color}",
                "{status}"
            }
            div { style: "display:flex;padding:0 0 4px",
                Button {
                    label: if here { "Обновить" } else { "Скачать" },
                    enabled: !busy,
                    onclick: {
                        let controller = controller.clone();
                        move |_| controller.send(Command::GeoUpdate(None))
                    },
                    icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                }
            }
            CheckRow {
                checked: geo.auto,
                enabled: true,
                title: "Обновлять раз в неделю",
                onclick: {
                    let on = geo.auto;
                    move |_| controller.send(Command::GeoAuto(!on))
                },
            }
        }
    }
}

/// The line under the sources: a fetch under way, what went wrong, or what is
/// on the disk and how old it is. The flag is true for a failure, to be drawn
/// in its colour.
fn geo_status(geo: &GeoView, now: i64) -> (String, bool) {
    if let Some(done) = geo.fetching {
        return (format!("Скачиваю… {}", bytes(done)), false);
    }
    if let Some(why) = &geo.problem {
        return (format!("Не вышло: {why}"), true);
    }
    match (geo.ip, geo.site) {
        (Some(ip), Some(site)) => {
            let mut text = format!("На диске: {}", bytes(ip + site));
            match geo.updated {
                Some(at) => text.push_str(&format!(" · обновлены {}", ago(at, now))),
                None => text.push_str(" · из архива движка"),
            }
            (text, false)
        }
        _ => ("Пока не скачаны".to_owned(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_sets_line_says_what_is_going_on() {
        let mut geo = GeoView::default();
        assert_eq!(geo_status(&geo, 0), ("Пока не скачаны".to_owned(), false));
        geo.ip = Some(5 * 1024 * 1024);
        geo.site = Some(5 * 1024 * 1024);
        assert_eq!(
            geo_status(&geo, 0),
            ("На диске: 10,00 МБ · из архива движка".to_owned(), false)
        );
        geo.updated = Some(1_000);
        assert_eq!(
            geo_status(&geo, 1_000 + 3 * 86_400),
            (
                "На диске: 10,00 МБ · обновлены 3 дня назад".to_owned(),
                false
            )
        );
        geo.problem = Some("не удалось соединиться с GitHub".to_owned());
        assert_eq!(
            geo_status(&geo, 0),
            ("Не вышло: не удалось соединиться с GitHub".to_owned(), true)
        );
        // A fetch under way outranks an old failure.
        geo.fetching = Some(1024);
        assert_eq!(geo_status(&geo, 0), ("Скачиваю… 1,00 КБ".to_owned(), false));
    }
}

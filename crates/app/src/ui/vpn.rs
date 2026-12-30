//! Work VPN status and setup.

use dioxus::prelude::*;

use super::{ACCENT, BAD, MUTED, components::*};
use crate::engine::{Command, Controller, Secret};

/// Where the VPN's connection is, in a few words that start small: for the
/// pointer over the main screen's chip and the line under the settings
/// screen's switch.
fn vpn_line(vpn: &crate::engine::VpnView) -> String {
    use crate::engine::VpnState;
    match &vpn.state {
        VpnState::Off => "выключен".to_owned(),
        VpnState::Connecting(step) => format!("подключаюсь — {step}…"),
        VpnState::Up(address) => format!("подключён, адрес в рабочей сети {address}"),
        VpnState::Failed(why) => format!("не подключился: {why}"),
    }
}

/// The first letter as a capital, for a line that starts a sentence.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The VPN's switch on the main screen: a chip in the heading, beside the
/// presets, whose dot says where the connection is. A click turns it on or
/// off; the settings screen has the rest. How each state looks is
/// `.vpn-chip` in app.css, by class (the note at the top of ui.rs).
#[component]
pub(super) fn VpnChip(vpn: crate::engine::VpnView, alone: bool) -> Element {
    use crate::engine::VpnState;
    let controller = use_context::<Controller>();
    let state = match &vpn.state {
        VpnState::Up(_) => "up",
        VpnState::Connecting(_) => "busy",
        VpnState::Failed(_) => "failed",
        VpnState::Off => "off",
    };
    let class = if alone {
        format!("vpn-chip {state} alone")
    } else {
        format!("vpn-chip {state}")
    };
    let name = vpn.name.clone().unwrap_or_default();
    let on = vpn.on;
    let title = format!(
        "Рабочий VPN «{name}»: {}. Нажмите, чтобы {}",
        vpn_line(&vpn),
        if on {
            "отключить"
        } else {
            "подключить"
        }
    );
    rsx! {
        span {
            class: "{class}",
            title: "{title}",
            onclick: move |_| controller.send(Command::Vpn(!on)),
            span { class: "vpn-dot" }
            "VPN"
        }
    }
}

/// The settings screen's card for the VPN beside the tunnel: the profile the
/// work network handed out, its switch, and what it is doing.
#[component]
pub(super) fn VpnCard(vpn: crate::engine::VpnView) -> Element {
    use bliss_openvpn::Availability;
    let controller = use_context::<Controller>();
    // Deleting takes the profile with it, and getting it back means finding
    // the file again: a second click says yes.
    let mut sure = use_signal(|| false);
    let service = match vpn.service {
        Availability::Ready => None,
        Availability::Stopped if cfg!(windows) => Some(
            "Служба OpenVPN остановлена: запустите «OpenVPN Interactive Service» в службах \
             Windows.",
        ),
        // On Linux: OpenVPN is there, and nothing can start it as root.
        Availability::Stopped => Some(
            "Нет pkexec (polkit): без него Bliss не может запустить OpenVPN с правами \
             администратора. Установите пакет polkit.",
        ),
        Availability::Missing if cfg!(windows) => Some(
            "Нужен OpenVPN: установите OpenVPN Community — openvpn.net, раздел Community \
             Downloads. Его служба даёт Bliss подключаться без прав администратора.",
        ),
        Availability::Missing => Some(
            "Нужен OpenVPN: установите пакет openvpn (например, sudo apt install openvpn). \
             При подключении система спросит пароль администратора.",
        ),
    };
    let failed = match &vpn.state {
        crate::engine::VpnState::Failed(why) => Some(why.clone()),
        _ => None,
    };
    let on = vpn.on;

    rsx! {
        div {
            style: "flex:none;display:flex;flex-direction:column;gap:4px;padding:16px;\
                    background-color:var(--color-surface);border-radius:12px;\
                    box-shadow:var(--shadow-sm)",
            span { style: "font:700 16px/1 var(--font-heading);padding:0 0 8px", "Рабочий VPN" }
            if let Some(note) = service {
                span {
                    style: "padding:2px 0 6px;font-size:var(--text-small);line-height:1.45;color:#cbbaf4",
                    "{note}"
                }
            }
            if let Some(name) = vpn.name.clone() {
                CheckRow {
                    checked: on,
                    enabled: true,
                    title: format!("Подключать «{name}»"),
                    hint: if failed.is_some() {
                        "Не подключился.".to_owned()
                    } else {
                        format!("{}.", capitalized(&vpn_line(&vpn)))
                    },
                    onclick: {
                        let controller = controller.clone();
                        move |_| controller.send(Command::Vpn(!on))
                    },
                }
                // Without the service every start fails the same way, and
                // the note above says so already.
                if let Some(why) = failed.filter(|_| vpn.service == Availability::Ready) {
                    span {
                        style: "padding:2px 0 4px 29px;font-size:var(--text-small);line-height:1.45;\
                                color:#f2a7ad;word-break:break-word",
                        "{why}"
                    }
                }
                div { style: "display:flex;flex-wrap:wrap;gap:8px;padding:6px 0 2px",
                    OvpnPicker { label: "Заменить файл" }
                    Button {
                        label: if sure() { "Точно удалить?" } else { "Удалить" },
                        enabled: true,
                        onclick: {
                            let controller = controller.clone();
                            move |_| {
                                if sure() {
                                    sure.set(false);
                                    controller.send(Command::ForgetVpn);
                                } else {
                                    sure.set(true);
                                }
                            }
                        },
                        icon: rsx! { crate::icons::Trash { size: 15, color: if sure() { BAD } else { MUTED } } },
                    }
                }
            } else {
                div {
                    style: "display:flex;align-items:center;flex-wrap:wrap;gap:8px 12px;padding:6px 0 2px",
                    OvpnPicker { label: "Выбрать файл .ovpn" }
                }
            }
        }
    }
}

/// A button that opens Windows' own file dialog for a profile and hands the
/// file to the engine. Dioxus opens the dialog for the hidden input; the
/// label around it is what a person clicks.
#[component]
fn OvpnPicker(label: String) -> Element {
    let controller = use_context::<Controller>();
    rsx! {
        label {
            class: "act",
            style: "display:inline-flex;align-items:center;gap:7px;padding:6px 13px;border-radius:4px;\
                    font-size:14px;white-space:nowrap;flex:none;color:var(--color-neutral-200);\
                    box-shadow:inset 0 0 0 1px rgba(238,130,196,.35)",
            input {
                r#type: "file",
                accept: ".ovpn,.conf",
                style: "display:none",
                onchange: move |e: FormEvent| {
                    let controller = controller.clone();
                    async move {
                        let Some(file) = e.files().into_iter().next() else {
                            return;
                        };
                        // Measured before it is read: a cap checked after the
                        // allocation is not a cap.
                        if file.size() > bliss_openvpn::MAX_PROFILE as u64 {
                            controller.send(Command::Say {
                                text: format!(
                                    "«{}» не похож на профиль OpenVPN: он больше {} КБ",
                                    file.name(),
                                    bliss_openvpn::MAX_PROFILE / 1024
                                ),
                                bad: true,
                            });
                            return;
                        }
                        match file.read_string().await {
                            Ok(text) => controller.send(Command::AddVpn {
                                name: file.name(),
                                profile: Secret(text),
                            }),
                            Err(e) => controller.send(Command::Say {
                                text: format!("файл не прочитался: {e}"),
                                bad: true,
                            }),
                        }
                    }
                },
            }
            crate::icons::Plus { size: 15, color: ACCENT }
            "{label}"
        }
    }
}

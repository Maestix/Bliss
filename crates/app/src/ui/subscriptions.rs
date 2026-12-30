//! Subscription list, usage and subscription editor.

use dioxus::prelude::*;

use super::{ACCENT, BAD, MUTED, SCREEN_HEAD, SCROLL_COLUMN, components::*, forms::ImportForm};
use crate::engine::{Command, Controller, Frame, Link, bytes};
use crate::labels::plural;

/// The subscription editor, while it is open. Esc closes it from the window.
static SUB_DRAFT: GlobalSignal<Option<SubDraft>> = Signal::global(|| None);

/// A subscription in the editor, before it is saved.
///
/// No `Debug`: `url` is an address being typed, with its token in it.
#[derive(Clone, PartialEq)]
struct SubDraft {
    id: String,
    name: String,
    /// A new address; left empty, the old one stays. The old one is never put
    /// here, or anywhere in the window: only its host is shown.
    url: String,
    /// The old one as the card shows it, for the box's placeholder.
    shown_url: String,
    /// Why the last attempt to save was refused.
    problem: Option<String>,
}

pub(super) fn close_editor() {
    *SUB_DRAFT.write() = None;
}

/// The provider lists bliss fetches its servers from.
#[component]
pub(super) fn Subscriptions(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let servers: usize = frame.subscriptions.iter().map(|s| s.servers).sum();
    let all_busy = frame.subscriptions.iter().all(|s| s.fetching);
    // Left open, the editor would be waiting on the next visit.
    use_drop(|| *SUB_DRAFT.write() = None);

    rsx! {
        div {
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px",
            div { style: "{SCREEN_HEAD}",
                h4 { style: "margin:0;font-size:21px;white-space:nowrap;flex:none", "Подписки" }
                span {
                    style: "font-size:var(--text-small);color:var(--color-neutral-500);min-width:0;\
                            overflow:hidden;white-space:nowrap",
                    "{plural(frame.subscriptions.len() as u64, \"подписка\", \"подписки\", \"подписок\")} · \
                     {plural(servers as u64, \"сервер\", \"сервера\", \"серверов\")}"
                }
                div { style: "margin-left:auto;flex:none;align-self:center",
                    Button {
                        label: "Обновить все",
                        enabled: !frame.subscriptions.is_empty() && !all_busy,
                        onclick: move |_| controller.send(Command::Refresh(None)),
                        icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                    }
                }
            }

            // The form scrolls with the cards, in one column, so it is exactly
            // as wide as they are. Above the scrolling list it was wider by the
            // list's scrollbar, and no card's edge lined up with it.
            div {
                style: "{SCROLL_COLUMN};\
                        display:flex;flex-direction:column;gap:12px",
                div {
                    style: "flex:none;display:flex;flex-direction:column;gap:10px;padding:16px;\
                            background-color:var(--color-surface);border-radius:12px;\
                            box-shadow:var(--shadow-sm)",
                    span { style: "font:700 16px/1 var(--font-heading)", "Добавить подписку" }
                    ImportForm { frame: frame.clone(), placeholder: "https://…", wide: true }
                }

                div { style: "flex:none;display:flex;flex-direction:column;gap:9px",
                    if frame.subscriptions.is_empty() {
                        span {
                            style: "padding:10px 2px;font-size:14px;line-height:1.5;\
                                    color:var(--color-neutral-600)",
                            "Подписок пока нет."
                        }
                    }
                    for row in frame.subscriptions.iter() {
                        SubscriptionCard { key: "{row.id}", row: row.clone() }
                    }
                }
            }
        }
        if let Some(draft) = SUB_DRAFT() {
            SubscriptionEditor { draft }
        }
    }
}

#[component]
fn SubscriptionCard(row: crate::engine::SubscriptionRow) -> Element {
    let controller = use_context::<Controller>();
    // "Удалить" clicked once; the second click deletes.
    let mut armed = use_signal(|| false);
    let now = jiff::Timestamp::now().as_second();
    let (status, tone) = if row.fetching {
        ("загружаю список…".to_owned(), "var(--color-accent-2-300)")
    } else if let Some(problem) = &row.problem {
        (problem.clone(), "#f2a7ad")
    } else {
        match row.updated {
            Some(at) => (
                format!("обновлена {}", ago(at, now)),
                "var(--color-neutral-500)",
            ),
            None => ("ещё не загружена".to_owned(), "var(--color-neutral-500)"),
        }
    };
    let usage = row.usage.map(|usage| {
        let used = usage.upload.saturating_add(usage.download);
        let amount = if usage.total > 0 {
            format!("{} из {}", bytes(used), bytes(usage.total))
        } else {
            format!("израсходовано {}", bytes(used))
        };
        let until = usage
            .expire
            .and_then(date)
            .map(|day| format!(" · до {day}"))
            .unwrap_or_default();
        let share = if usage.total > 0 {
            (used as f64 / usage.total as f64).clamp(0.0, 1.0) * 100.0
        } else {
            0.0
        };
        (format!("{amount}{until}"), share, usage.total > 0)
    });
    let refresh = {
        let controller = controller.clone();
        let id = row.id.clone();
        move |_| controller.send(Command::Refresh(Some(id.clone())))
    };
    let edit = {
        let draft = SubDraft {
            id: row.id.clone(),
            name: row.name.clone(),
            url: String::new(),
            shown_url: row.shown_url.clone(),
            problem: None,
        };
        move |_| *SUB_DRAFT.write() = Some(draft.clone())
    };
    let copy = {
        let controller = controller.clone();
        let id = row.id.clone();
        move |_| controller.send(Command::CopySubscription(id.clone()))
    };
    let id = row.id.clone();

    rsx! {
        div {
            // The form's padding above it, so their contents start at one edge.
            // Wraps: under 300px for the words, the buttons go under them
            // (right-aligned, `margin-left:auto`) rather than squeezing the
            // status into a column of three-word lines.
            style: "flex:none;display:flex;flex-wrap:wrap;align-items:flex-start;gap:13px;padding:16px;\
                    background-color:var(--color-surface);border-radius:12px;\
                    box-shadow:var(--shadow-sm)",
            onmouseleave: move |_| armed.set(false),
            div {
                style: "width:36px;height:36px;flex:none;display:grid;place-items:center;\
                        border-radius:12px;background-color:rgba(238,130,196,.10)",
                crate::icons::Rss { size: 18, color: ACCENT }
            }
            div { style: "flex:1 1 300px;min-width:0;display:flex;flex-direction:column;gap:4px",
                span { style: "font-size:15px;font-weight:700", "{elide(&row.name, 44)}" }
                span {
                    style: "font-size:var(--text-small);color:var(--color-neutral-500);\
                            font-family:ui-monospace,Consolas,monospace",
                    "{row.shown_url}"
                }
                span { style: "font-size:var(--text-small);line-height:1.45;word-break:break-word",
                    span { style: "color:var(--color-neutral-400)",
                        "{plural(row.servers as u64, \"сервер\", \"сервера\", \"серверов\")} · "
                    }
                    span { style: "color:{tone}", "{status}" }
                }
                if let Some((text, share, limited)) = usage {
                    div { style: "display:flex;flex-direction:column;gap:5px;max-width:420px;padding-top:3px",
                        if limited {
                            div {
                                style: "height:5px;border-radius:3px;overflow:hidden;\
                                        background-color:rgba(239,232,245,.08)",
                                div {
                                    style: "height:100%;width:{share}%;border-radius:3px;\
                                            background-color:{usage_tone(share)}",
                                }
                            }
                        }
                        span {
                            style: "font-size:var(--text-small);color:var(--color-neutral-500);\
                                    font-variant-numeric:tabular-nums",
                            "{text}"
                        }
                    }
                }
            }
            div { style: "flex:none;margin-left:auto;display:flex;align-items:center;gap:4px",
                // Keep the toolbar's intrinsic size so confirming never wraps the
                // actions onto another line or moves the bin under the pointer.
                div { style: "position:relative",
                    div {
                        style: "display:flex;align-items:center;gap:4px",
                        class: if armed() { "sub-actions-hidden" } else { "" },
                        Button {
                            label: if row.fetching { "Загружаю…" } else { "Обновить" },
                            enabled: !row.fetching,
                            onclick: refresh,
                            icon: rsx! { crate::icons::Refresh { size: 15, color: ACCENT } },
                        }
                        span { style: "width:6px" }
                        IconButton {
                            title: "Изменить название или адрес",
                            enabled: true,
                            onclick: edit,
                            icon: rsx! { crate::icons::Pencil { size: 15, color: MUTED } },
                        }
                        IconButton {
                            title: "Скопировать адрес подписки",
                            enabled: true,
                            onclick: copy,
                            icon: rsx! { crate::icons::Copy { size: 15, color: MUTED } },
                        }
                        IconButton {
                            title: "Поделиться: адрес и QR-код для телефона",
                            enabled: true,
                            onclick: {
                                let controller = controller.clone();
                                let id = row.id.clone();
                                move |_| controller.send(Command::GroupCard(id.clone()))
                            },
                            icon: rsx! { crate::icons::Share { size: 15, color: MUTED } },
                        }
                    }
                    if armed() {
                        div { style: "position:absolute;inset:0;display:flex;align-items:center;justify-content:flex-end;gap:14px;white-space:nowrap",
                            button { class: "quiet-act", style: "background-color:transparent;border:0;font-family:inherit",
                                onclick: move |_| armed.set(false), "Отмена"
                            }
                            span { style: "font-size:var(--text-small);color:{BAD}", "Точно удалить?" }
                        }
                    }
                }
                IconButton {
                    title: if armed() {
                        "Нажмите ещё раз — подписка и её серверы будут удалены"
                    } else {
                        "Удалить подписку вместе с её серверами"
                    },
                    enabled: true,
                    danger: true,
                    onclick: move |_| {
                        if armed() {
                            armed.set(false);
                            controller.send(Command::DeleteSubscription(id.clone()));
                        } else {
                            armed.set(true);
                        }
                    },
                    icon: rsx! { crate::icons::Trash { size: 15, color: if armed() { BAD } else { MUTED } } },
                }
            }
        }
    }
}

/// Changing a subscription's name or its address, over the subscriptions
/// screen. It closes the ways the rule editor does: Save, Cancel, the cross,
/// Esc or a click beside it.
///
/// The address box starts empty. The window shows a subscription's host and
/// nothing after it, where its token is; a new address replaces the old, and
/// the old one can be had whole from «Скопировать адрес».
#[component]
fn SubscriptionEditor(draft: SubDraft) -> Element {
    let controller = use_context::<Controller>();
    let save = {
        let controller = controller.clone();
        move || {
            let Some(current) = SUB_DRAFT() else { return };
            let url = current.url.trim().to_owned();
            if !url.is_empty() && crate::profile_file::subscription_address(&url).is_none() {
                if let Some(open) = SUB_DRAFT.write().as_mut() {
                    open.problem = Some(
                        "это не адрес подписки: нужен один адрес, начинающийся с http:// \
                         или https://"
                            .to_owned(),
                    );
                }
                return;
            }
            controller.send(Command::EditSubscription {
                id: current.id,
                name: current.name,
                url: (!url.is_empty()).then_some(Link(url)),
            });
            *SUB_DRAFT.write() = None;
        }
    };
    // Cloned here rather than inside rsx, for the reason RuleEditor gives.
    let save_on_name = save.clone();
    let save_on_url = save.clone();
    let copy = {
        let id = draft.id.clone();
        move |_| controller.send(Command::CopySubscription(id.clone()))
    };
    let address_hint = format!("{} — вставьте новый, чтобы заменить", draft.shown_url);

    rsx! {
        div {
            class: "veil",
            // Ctrl+V leaves the window alone while this is open: see KEY_LISTENER.
            "data-modal": "true",
            onclick: move |_| *SUB_DRAFT.write() = None,
            div {
                class: "dialog-card",
                role: "dialog",
                aria_modal: "true",
                aria_label: "Подписка",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { style: "flex:none;display:flex;align-items:center;gap:10px",
                    span {
                        style: "font-weight:700;font-size:20px;line-height:1.2;\
                                font-family:var(--font-heading)",
                        "Подписка"
                    }
                    div { style: "margin-left:auto",
                        IconButton {
                            title: "Закрыть — Esc",
                            enabled: true,
                            onclick: move |_| *SUB_DRAFT.write() = None,
                            icon: rsx! { crate::icons::Close { size: 16, color: MUTED } },
                        }
                    }
                }

                div { class: "dialog-body",
                    if let Some(problem) = &draft.problem {
                        span {
                            style: "flex:none;font-size:var(--text-small);line-height:1.45;color:#f2a7ad;\
                                    word-break:break-word",
                            "{problem}"
                        }
                    }

                    div { style: "flex:none;display:flex;flex-direction:column;gap:6px",
                        span { style: LABEL, "Название" }
                        input {
                            class: "field",
                            r#type: "text",
                            value: "{draft.name}",
                            placeholder: "пусто — как назовёт провайдер",
                            autocomplete: "off",
                            spellcheck: "false",
                            style: "padding:8px 10px;border-radius:4px;border:none;\
                                    color:var(--color-text);font-size:14px",
                            onmounted: move |e: MountedEvent| async move {
                                let _ = e.data().set_focus(true).await;
                            },
                            oninput: move |e| {
                                if let Some(open) = SUB_DRAFT.write().as_mut() {
                                    open.name = e.value();
                                }
                            },
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    e.prevent_default();
                                    save_on_name();
                                }
                            },
                        }
                    }

                    div { style: "flex:none;display:flex;flex-direction:column;gap:6px",
                        span { style: LABEL, "Адрес" }
                        input {
                            class: "field",
                            r#type: "text",
                            value: "{draft.url}",
                            placeholder: "{address_hint}",
                            autocomplete: "off",
                            spellcheck: "false",
                            style: "padding:8px 10px;border-radius:4px;border:none;\
                                    color:var(--color-text);font-size:14px;\
                                    font-family:ui-monospace,Consolas,monospace",
                            oninput: move |e| {
                                if let Some(open) = SUB_DRAFT.write().as_mut() {
                                    open.url = e.value();
                                    open.problem = None;
                                }
                            },
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    e.prevent_default();
                                    save_on_url();
                                }
                            },
                        }
                        span {
                            style: "font-size:var(--text-small);line-height:1.5;color:var(--color-neutral-600)",
                            "Адрес скрыт: в нём ваш токен. Пустое поле — оставить прежний."
                        }
                        div { style: "display:flex;padding-top:2px",
                            Button {
                                label: "Скопировать адрес",
                                enabled: true,
                                onclick: copy,
                                icon: rsx! { crate::icons::Copy { size: 15, color: ACCENT } },
                            }
                        }
                    }
                }

                div { style: "flex:none;display:flex;align-items:center;gap:8px;padding-top:2px",
                    span {
                        style: "margin-left:auto;font-size:var(--text-small);color:var(--color-neutral-700);\
                                white-space:nowrap",
                        "Enter — сохранить"
                    }
                    Button {
                        label: "Отмена",
                        enabled: true,
                        onclick: move |_| *SUB_DRAFT.write() = None,
                        icon: rsx! { crate::icons::Close { size: 15, color: MUTED } },
                    }
                    Button {
                        label: "Сохранить",
                        enabled: true,
                        onclick: move |_| save(),
                        icon: rsx! { crate::icons::Check { size: 15, color: ACCENT } },
                    }
                }
            }
        }
    }
}

/// Violet while there is plenty left, the failure colour near the end.
fn usage_tone(percent: f64) -> &'static str {
    if percent >= 90.0 { BAD } else { "#a98ce8" }
}

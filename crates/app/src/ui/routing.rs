//! Routing rules, presets, address checks and rule editor.

use dioxus::prelude::*;

use super::{
    ACCENT, BAD, GOOD, MUTED, PROXY_TONE, SCREEN_HEAD, VPN_TONE, action_phrase, actions,
    choice_class, components::*,
};
use crate::engine::{Command, Controller, Frame};
use crate::labels::{action_key, plural};
use bliss_proto::Action;

/// The rule editor, while it is open. Esc closes it from the window.
static DRAFT: GlobalSignal<Option<Draft>> = Signal::global(|| None);

/// A rule in the editor, before it is saved.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    /// The rule it changes, by position from 0; `None` for a new rule.
    at: Option<usize>,
    name: String,
    action: Action,
    /// One condition to a line, as `rule_text` reads them.
    conditions: String,
    /// Why the last attempt to save was refused.
    problem: Option<String>,
    /// "Удалить" has been clicked once; the second click deletes.
    deleting: bool,
}

pub(super) fn close_editor() {
    *DRAFT.write() = None;
}

/// The rule table, a box for asking it questions, and the editor.
///
/// A rule is added with the button over the list or from a connection's
/// right-click menu, and changed by clicking it. Changes decide the next
/// connection, with the tunnel left up.
#[component]
pub(super) fn Routing(frame: Frame) -> Element {
    let controller = use_context::<Controller>();
    let view = &frame.routing;
    let mut expanded = use_signal(|| false);
    let n = view.limited;
    let warning = if n == 0 {
        "Ограничения маршрутизации".to_string()
    } else {
        let noun = plural(n as u64, "правило", "правила", "правил");
        let verb = if n % 10 == 1 && n % 100 != 11 {
            "работает"
        } else {
            "работают"
        };
        format!("{noun} {verb} с ограничениями")
    };
    let query = use_signal(|| {
        frame
            .check
            .as_ref()
            .map(|r| r.input.clone())
            .unwrap_or_default()
    });
    // The editor belongs to this screen; leaving the screen closes it.
    use_drop(|| *DRAFT.write() = None);

    rsx! {
        div {
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px",

            div { style: "{SCREEN_HEAD}",
                h4 { style: "margin:0;font-size:21px;white-space:nowrap;flex:none", "Маршрутизация" }
                GivesWay {
                    style: "flex:1;font-size:var(--text-small);color:var(--color-neutral-500)",
                    parts: {
                        let mut parts = rule_count(view);
                        parts.push(format!("· остальное {}", view.fallback.label()));
                        parts
                    },
                }
            }

            if !view.rules.is_empty() || !view.presets.is_empty() {
                PresetBar { view: view.clone() }
            }

            // No rules at all: offer the starting set rather than an empty list.
            if view.rules.is_empty() {
                div {
                    style: "flex:none;display:flex;align-items:center;gap:13px;padding:16px;\
                            border-radius:12px;background-color:var(--color-surface);\
                            box-shadow:inset 0 0 0 1px rgba(238,130,196,.24)",
                    div { style: "display:flex;flex-direction:column;gap:3px;min-width:0",
                        span { style: "font-size:14.5px", "Правил пока нет" }
                        span {
                            style: "font-size:var(--text-small);line-height:1.45;color:var(--color-neutral-500)",
                            "Стартовый набор: реклама блокируется, локальная сеть — напрямую."
                        }
                    }
                    div { style: "margin-left:auto;flex:none",
                        Button {
                            label: "Добавить набор",
                            enabled: true,
                            onclick: {
                                let controller = controller.clone();
                                move |_| controller.send(Command::SeedRules)
                            },
                            icon: rsx! { crate::icons::Plus { size: 15, color: ACCENT } },
                        }
                    }
                }
            }

            if !view.warnings.is_empty() {
                div {
                    style: "flex:none;display:flex;flex-direction:column;gap:5px;padding:12px;\
                            border-radius:12px;\
                            background-color:rgba(203,186,244,.07);\
                            box-shadow:inset 0 0 0 1px rgba(203,186,244,.18)",
                    button { class:"warning-fold", onclick:move |_| expanded.toggle(),
                        "⚠  {warning}"
                        if expanded() { "  ▴" } else { "  ▾" }
                    }
                    if expanded() {
                    for (n, warning) in view.warnings.iter().enumerate() {
                        span {
                            key: "{n}",
                            style: "font-size:var(--text-small);line-height:1.45;color:#cbbaf4;\
                                    word-break:break-word",
                            "{warning}"
                        }
                    }
                }
                }
            }

            Checker {
                query,
                result: frame.check.clone().filter(|r|r.input == query().trim()),
                suggested: suggested_action(view.fallback),
                onask: {
                    let controller = controller.clone();
                    move |text: String| controller.send(Command::Check(text))
                },
            }

            div { style: "flex:1;min-height:0;display:flex;align-items:stretch",
                RuleList { matched: frame.check.as_ref().filter(|r| r.input == query().trim() && !crate::rule_text::looks_like_condition(&query())).and_then(|c| c.index), view: view.clone(), vpn: frame.vpn.name.is_some() }
            }
        }
        if let Some(draft) = DRAFT() {
            RuleEditor { draft, vpn: frame.vpn.name.is_some() }
        }
    }
}

/// One preset's pill, on the routing screen and the main one. A click puts
/// every switch where the preset has it — for the one in force whose switches
/// have moved since, back where they were.
#[component]
fn PresetChip(name: String, current: bool, drifted: bool) -> Element {
    let controller = use_context::<Controller>();
    let class = match (current, drifted) {
        (false, _) => "preset-chip",
        (true, false) => "preset-chip on",
        (true, true) => "preset-chip on drifted",
    };
    let title = match (current, drifted) {
        (false, _) => format!("Включить пресет «{name}»: правила встанут, как в нём"),
        (true, false) => format!("Пресет «{name}» в силе"),
        (true, true) => format!("Правила сдвинулись с «{name}» — нажмите, чтобы вернуть как было"),
    };
    let label = name.clone();
    rsx! {
        span {
            class,
            title,
            onclick: move |_| controller.send(Command::ApplyPreset(name.clone())),
            "{label}"
        }
    }
}

/// What the name box is for: a new preset, or the one in force renamed.
#[derive(Clone, Debug, PartialEq)]
enum Naming {
    New,
    Rename(String),
}

/// The presets on the routing screen: a pill each, the tools of the one in
/// force beside them, and a box to name a new one.
///
/// A preset is where every switch stood, and where everything else went, when
/// it was saved. The one in force wears a violet dot once a switch has moved
/// since; the tick takes the new positions into it.
#[component]
fn PresetBar(view: crate::engine::RoutingView) -> Element {
    let controller = use_context::<Controller>();
    let mut naming = use_signal(|| None::<Naming>);
    let mut text = use_signal(String::new);
    // The preset whose delete was clicked once; the second click deletes it.
    let mut armed = use_signal(|| None::<String>);

    let mut submit = {
        let controller = controller.clone();
        move || {
            let name = text();
            match naming() {
                Some(Naming::New) => controller.send(Command::SavePreset(name)),
                Some(Naming::Rename(from)) => {
                    controller.send(Command::RenamePreset { from, to: name })
                }
                None => {}
            }
            naming.set(None);
        }
    };
    // Cloned before rsx!, which builds the handlers in an order of its own
    // (rule 13 in AGENTS.md).
    let mut submit_on_key = submit.clone();
    let (save, delete) = (controller.clone(), controller.clone());
    let current = view.current_preset.clone().filter(|_| naming().is_none());
    let pills: Vec<(String, bool)> = view
        .presets
        .iter()
        .map(|name| {
            (
                name.clone(),
                view.current_preset.as_deref() == Some(name.as_str()),
            )
        })
        .collect();

    rsx! {
        div {
            style: "flex:none;display:flex;align-items:center;flex-wrap:wrap;gap:6px",
            span {
                style: "margin-right:4px;font-size:var(--text-small);letter-spacing:.09em;text-transform:uppercase;\
                        color:var(--color-neutral-500)",
                "Пресеты"
            }
            for (name, current) in pills {
                PresetChip { key: "{name}", name: name.clone(), current, drifted: view.drifted }
            }
            if let Some(name) = current {
                div { style: "display:flex;align-items:center;gap:2px",
                    IconButton {
                        title: if view.drifted {
                            format!("Сохранить новые положения в «{name}»")
                        } else {
                            format!("«{name}» сохранён как есть")
                        },
                        enabled: view.drifted,
                        onclick: {
                            let name = name.clone();
                            move |_| save.send(Command::SavePreset(name.clone()))
                        },
                        icon: rsx! {
                            crate::icons::Check { size: 16, color: if view.drifted { ACCENT } else { MUTED } }
                        },
                    }
                    IconButton {
                        title: format!("Переименовать «{name}»"),
                        enabled: true,
                        onclick: {
                            let name = name.clone();
                            move |_| {
                                text.set(name.clone());
                                naming.set(Some(Naming::Rename(name.clone())));
                            }
                        },
                        icon: rsx! { crate::icons::Pencil { size: 15, color: MUTED } },
                    }
                    IconButton {
                        title: if armed().as_deref() == Some(name.as_str()) {
                            format!("Нажмите ещё раз, чтобы удалить «{name}»")
                        } else {
                            format!("Удалить пресет «{name}» — правила останутся как есть")
                        },
                        enabled: true,
                        danger: true,
                        onclick: {
                            let name = name.clone();
                            move |_| {
                                if armed().as_deref() == Some(name.as_str()) {
                                    armed.set(None);
                                    delete.send(Command::DeletePreset(name.clone()));
                                } else {
                                    armed.set(Some(name.clone()));
                                }
                            }
                        },
                        icon: rsx! {
                            crate::icons::Trash {
                                size: 15,
                                color: if armed().as_deref() == Some(name.as_str()) { BAD } else { MUTED },
                            }
                        },
                    }
                }
            }
            if naming().is_none() {
                // A new preset is a chip among the presets: what it makes goes
                // there. It was a framed button at the bar's far end, under the
                // screen's own, their right edges out of line.
                span {
                    class: "preset-chip new",
                    title: "Сохранить положения всех переключателей как новый пресет",
                    onclick: move |_| {
                        text.set(String::new());
                        naming.set(Some(Naming::New));
                    },
                    "+ пресет"
                }
            } else {
                div { style: "display:flex;align-items:center;gap:4px",
                    input {
                        class: "field",
                        r#type: "text",
                        value: "{text}",
                        maxlength: "{crate::profile_file::MAX_PRESET_NAME}",
                        placeholder: if matches!(naming(), Some(Naming::New)) {
                            "Название, например «Игры»"
                        } else {
                            "Новое название"
                        },
                        autocomplete: "off",
                        spellcheck: "false",
                        style: "width:200px;padding:6px 9px;border-radius:4px;border:none;\
                                color:var(--color-text);font-size:var(--text-small)",
                        onmounted: move |e: MountedEvent| async move {
                            let _ = e.data().set_focus(true).await;
                        },
                        oninput: move |e| text.set(e.value()),
                        onkeydown: move |e: KeyboardEvent| match e.key() {
                            Key::Enter => {
                                e.prevent_default();
                                if !text().trim().is_empty() {
                                    submit_on_key();
                                }
                            }
                            Key::Escape => naming.set(None),
                            _ => {}
                        },
                    }
                    IconButton {
                        title: "Сохранить",
                        enabled: !text().trim().is_empty(),
                        onclick: move |_| submit(),
                        icon: rsx! { crate::icons::Check { size: 16, color: ACCENT } },
                    }
                    IconButton {
                        title: "Отмена",
                        enabled: true,
                        onclick: move |_| naming.set(None),
                        icon: rsx! { crate::icons::Close { size: 14, color: MUTED } },
                    }
                }
            }
        }
    }
}

/// The presets on the main screen, beside its heading: one line, and those
/// that do not fit are hidden rather than wrapped into a second (rule 19).
#[component]
pub(super) fn PresetPills(view: crate::engine::RoutingView) -> Element {
    let pills: Vec<(String, bool)> = view
        .presets
        .iter()
        .map(|name| {
            (
                name.clone(),
                view.current_preset.as_deref() == Some(name.as_str()),
            )
        })
        .collect();
    rsx! {
        div {
            style: "margin-left:auto;align-self:center;flex:0 1 auto;min-width:0;height:26px;\
                    overflow:hidden;display:flex;flex-wrap:wrap;justify-content:flex-end;\
                    align-items:center;gap:6px",
            span { style: "font-size:var(--text-small);color:var(--color-neutral-600);white-space:nowrap",
                "пресет"
            }
            for (name, current) in pills {
                PresetChip { key: "{name}", name: name.clone(), current, drifted: view.drifted }
            }
        }
    }
}

/// `5 правил`, or `5 правил,` `2 выключены` when some are off: two parts, so
/// a narrow heading can drop the second (`GivesWay`).
fn rule_count(view: &crate::engine::RoutingView) -> Vec<String> {
    let total = plural(view.rules.len() as u64, "правило", "правила", "правил");
    match view.rules.iter().filter(|rule| !rule.enabled).count() {
        0 => vec![total],
        off => vec![
            format!("{total},"),
            plural(off as u64, "выключено", "выключены", "выключено"),
        ],
    }
}

/// A rule's switch: the TUN switch's look, small, and pink while the rule
/// decides. The click stops here — the row under it opens the editor.
#[component]
fn RuleSwitch(at: usize, on: bool) -> Element {
    let controller = use_context::<Controller>();
    rsx! {
        button {
            class: if on { "rule-switch on" } else { "rule-switch" },
            role: "switch",
            aria_label: "Правило {at + 1}",
            aria_checked: "{on}",
            title: if on { "Правило работает — выключить" } else { "Правило выключено — включить" },
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                controller.send(Command::SwitchRule { at, on: !on });
            },
            div { class: "rule-knob" }
        }
    }
}

#[component]
fn RuleList(view: crate::engine::RoutingView, vpn: bool, matched: Option<usize>) -> Element {
    let mut dragging = use_signal(|| None::<usize>);
    use_effect(use_reactive!(|(matched)| {
        if let Some(i) = matched {
            let _ = document::eval(&format!(
                "document.getElementById('rule-{i}')?.scrollIntoView({{block:'nearest'}})"
            ));
        }
    }));
    let controller = use_context::<Controller>();
    // The rule whose delete was clicked once; the second click deletes it.
    let mut armed = use_signal(|| None::<usize>);
    let count = view.rules.len();
    let fallback = view.fallback;

    rsx! {
        div {
            style: "flex:1;min-width:0;display:flex;flex-direction:column;gap:9px;padding:16px;\
                    background-color:var(--color-surface);border-radius:12px;\
                    box-shadow:var(--shadow-sm)",
            // The card's own button, on its heading's line: the heading of the
            // screen held it, over the preset bar's own button, and the two
            // stood one over the other with their right edges 116px apart.
            div { style: "display:flex;align-items:center;gap:10px",
                span { style: "flex:none;font:700 16px/1 var(--font-heading)", "Правила" }
                GivesWay {
                    style: "flex:1;font-size:var(--text-small);color:var(--color-neutral-600)",
                    parts: vec!["сверху вниз, срабатывает первое".to_owned()],
                }
                Button {
                    label: "Добавить правило",
                    enabled: true,
                    onclick: move |_| new_rule(suggested_action(fallback), ""),
                    icon: rsx! { crate::icons::Plus { size: 15, color: ACCENT } },
                }
            }

            div {
                style: "flex:1;min-height:0;overflow-y:scroll;overflow-x:hidden;\
                        display:flex;flex-direction:column;gap:5px",
                class: if dragging().is_some() {"drag-rules"} else {"rule-list"},
                onmouseup:move |_| dragging.set(None),
                onmousemove:move |e:MouseEvent| {
                    use dioxus::prelude::dioxus_elements::input_data::MouseButton;
                    if dragging().is_some() && !e.held_buttons().contains(MouseButton::Primary) {dragging.set(None);}
                },
                if view.rules.is_empty() {
                    span {
                        style: "padding:14px 2px;font-size:14px;line-height:1.5;\
                                color:var(--color-neutral-600)",
                        "Правил нет — всё решает «Всё остальное»."
                    }
                }
                for (at, rule) in view.rules.iter().enumerate() {
                    div {
                        key: "{at}",
                        // Off by class, not by inline style (rule 1): the text and
                        // the action fade, the switch does not.
                        id: "rule-{at}",
                        class: if dragging()==Some(at) { "rule-row moving" } else if matched==Some(at) { "rule-row matched" } else if rule.enabled { "rule-row" } else { "rule-row off" },
                        onmouseup: {
                            let controller=controller.clone();
                            move |e:MouseEvent| {
                                let from=dragging();
                                dragging.set(None);
                                if let Some(from)=from && from!=at {
                                    e.stop_propagation();
                                    armed.set(None);
                                    controller.send(Command::MoveRule {from,to:at});
                                }
                            }
                        },
                        // Wraps: the action and the tools go under the text
                        // when they do not fit beside the number and 240px of
                        // text. Beside it at any width, the text column
                        // narrowed to nothing in a narrow window, and its words
                        // broke a letter to a line.
                        style: "display:flex;flex-wrap:wrap;align-items:flex-start;gap:6px 11px;\
                                padding:9px 10px;border-radius:4px",
                        onclick: {
                            let source = view.source.get(at).cloned();
                            move |_| {
                                if let Some(rule) = &source {
                                    edit_rule(at, rule);
                                }
                            }
                        },
                        onmouseleave: move |_| {
                            if armed() == Some(at) {
                                armed.set(None);
                            }
                        },
                        // The number and the text wrap as one: as two items,
                        // the number took a line of its own in a narrow window.
                        div {
                            class: "rule-body",
                            style: "flex:1 1 270px;min-width:0;display:flex;align-items:flex-start;gap:11px",
                            span { class:"rule-handle", title:"Перетащить правило",
                                onmousedown:move |e:MouseEvent| {
                                    use dioxus::prelude::dioxus_elements::input_data::MouseButton;
                                    if e.trigger_button()==Some(MouseButton::Primary) {
                                        e.prevent_default();
                                        e.stop_propagation();
                                        dragging.set(Some(at));
                                    }
                                },
                                onclick:move |e:MouseEvent|e.stop_propagation(),
                                "⠿"
                            }
                            // The number is the rule: first match wins, so the
                            // order is not decoration.
                            span {
                                style: "flex:none;width:18px;padding-top:1px;font-size:var(--text-small);\
                                        text-align:right;color:var(--color-neutral-700);\
                                        font-variant-numeric:tabular-nums",
                                "{rule.position}"
                            }
                            div { style: "flex:1;display:flex;flex-direction:column;gap:3px;min-width:0",
                                span { style: "font-size:14px", "{elide(&rule.name, 46)}" }
                                for (n, line) in rule.conditions.iter().enumerate() {
                                    span {
                                        key: "{n}",
                                        style: "font-size:var(--text-small);line-height:1.4;\
                                                color:var(--color-neutral-600);word-break:break-word",
                                        "{elide(line, 64)}"
                                    }
                                }
                            }
                        }
                        div { style: "flex:none;margin-left:auto;display:flex;align-items:center;gap:8px",
                            RuleSwitch { at, on: rule.enabled }
                            div { class: "rule-action", ActionPill { action: rule.action } }
                            div { class: "rule-tools",
                                IconButton {
                                    title: "Выше: решает раньше",
                                    enabled: at > 0,
                                    onclick: {
                                        let controller = controller.clone();
                                        move |_| {
                                            controller.send(Command::MoveRule {
                                                from: at,
                                                to: at.saturating_sub(1),
                                            })
                                        }
                                    },
                                    icon: rsx! { crate::icons::ChevronUp { size: 16, color: MUTED } },
                                }
                                IconButton {
                                    title: "Ниже",
                                    enabled: at + 1 < count,
                                    onclick: {
                                        let controller = controller.clone();
                                        move |_| controller.send(Command::MoveRule { from: at, to: at + 1 })
                                    },
                                    icon: rsx! { crate::icons::ChevronDown { size: 16, color: MUTED } },
                                }
                                IconButton {
                                    title: "Изменить",
                                    enabled: true,
                                    onclick: {
                                        let source = view.source.get(at).cloned();
                                        move |_| {
                                            if let Some(rule) = &source {
                                                edit_rule(at, rule);
                                            }
                                        }
                                    },
                                    icon: rsx! { crate::icons::Pencil { size: 15, color: MUTED } },
                                }
                                IconButton {
                                    title: if armed() == Some(at) { "Нажмите ещё раз, чтобы удалить" } else { "Удалить" },
                                    enabled: true,
                                    danger: true,
                                    onclick: {
                                        let controller = controller.clone();
                                        move |_| {
                                            if armed() == Some(at) {
                                                armed.set(None);
                                                controller.send(Command::DeleteRule(at));
                                            } else {
                                                armed.set(Some(at));
                                            }
                                        }
                                    },
                                    icon: rsx! {
                                        crate::icons::Trash {
                                            size: 15,
                                            color: if armed() == Some(at) { BAD } else { MUTED },
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
            }

            div {
                // Wraps: in the default window the label and three choices do
                // not share one line, and squeezed, the label broke in two.
                style: "display:flex;align-items:center;flex-wrap:wrap;gap:6px;padding-top:9px;\
                        border-top-width:1px;border-top-style:solid;border-top-color:var(--color-divider)",
                span {
                    style: "margin-right:auto;font-size:var(--text-small);white-space:nowrap;\
                            color:var(--color-neutral-500)",
                    "Всё остальное"
                }
                for action in actions(vpn, view.fallback) {
                    button {
                        key: "{action_key(action)}",
                        aria_pressed: "{action == view.fallback}",
                        class: choice_class("pill-choice", action == view.fallback, action),
                        onclick: {
                            let controller = controller.clone();
                            move |_| controller.send(Command::Fallback(action))
                        },
                        "{action.label()}"
                    }
                }
            }
        }
    }
}

/// "What happens to this?" — the same question `bliss route` answers, in the
/// window, and without connecting to anything.
///
/// One line over the rule list, the box the connections screen searches with
/// and the answer beside it. It was a card 288px wide and the screen's height,
/// which took a third of the screen from the rules for a box and two lines.
#[component]
fn Checker(
    query: Signal<String>,
    result: Option<crate::engine::CheckResult>,
    /// The action a rule started from here begins with.
    suggested: Action,
    onask: EventHandler<String>,
) -> Element {
    // `geoip:ru` is a condition for a rule, not an address to check — and it
    // is exactly what someone looking for a rule editor typed into this box.
    let condition = crate::rule_text::looks_like_condition(&query());
    let note = result
        .as_ref()
        .and_then(|answer| answer.note.clone())
        .filter(|_| !condition);
    rsx! {
        div { style: "flex:none;display:flex;flex-direction:column;gap:6px",
            div { style: "display:flex;align-items:center;gap:12px;min-height:34px",
                div {
                    class: "search",
                    style: "flex:0 1 340px;min-width:220px",
                    title: "Имя сайта, адрес или host:port. Никуда не подключается — \
                            только прогоняет по правилам",
                    crate::icons::Search { size: 15, color: MUTED }
                    input {
                        class: "field bare",
                        r#type: "text",
                        value: "{query}",
                        placeholder: "Проверить адрес: youtube.com",
                        autocomplete: "off",
                        spellcheck: "false",
                        style: "flex:1;min-width:0;padding:7px 0;border:none;\
                                color:var(--color-text);font-size:14px",
                        // The text lives here rather than in the frame: a
                        // controlled input fed from a value that is republished
                        // twice a second fights whoever is typing into it.
                        oninput: move |e| {
                            let text = e.value();
                            query.set(text.clone());
                            onask.call(text);
                        },
                        onkeydown: move |e: KeyboardEvent| {
                            if e.key() == Key::Enter && condition {
                                new_rule(suggested, &query());
                            }
                        },
                    }
                    if !query().is_empty() {
                        IconButton {
                            title: "Очистить",
                            enabled: true,
                            onclick: move |_| {
                                query.set(String::new());
                                onask.call(String::new());
                            },
                            icon: rsx! { crate::icons::Close { size: 14, color: MUTED } },
                        }
                    }
                }
                div { style: "flex:1;min-width:0;display:flex;align-items:center;gap:10px;\
                              overflow:hidden;white-space:nowrap",
                    if condition {
                        span { style: "font-size:var(--text-small);color:var(--color-neutral-400);min-width:0;overflow:hidden",
                            "это условие для правила, а не адрес"
                        }
                        div { style: "flex:none",
                            Button {
                                label: "Создать правило",
                                enabled: true,
                                onclick: move |_| new_rule(suggested, &query()),
                                icon: rsx! { crate::icons::Plus { size: 15, color: ACCENT } },
                            }
                        }
                    } else if let Some(answer) = result.filter(|_| !query().trim().is_empty()) {
                        ActionPill { action: answer.action }
                        span { style: "flex:none;font-size:var(--text-small);color:var(--color-neutral-400)",
                            "{elide(&answer.rule, 28)}"
                        }
                        span {
                            style: "min-width:0;overflow:hidden;font-size:var(--text-small);color:var(--color-neutral-600);\
                                    font-family:ui-monospace,Consolas,monospace",
                            "{elide(&answer.target, 40)}"
                        }
                    } else {
                        GivesWay {
                            style: "flex:1;font-size:var(--text-small);color:var(--color-neutral-600)",
                            parts: Vec::new(),
                        }
                    }
                }
            }
            // A site that walked past a rule with a country: why it did.
            if let Some(note) = note {
                span {
                    style: "font-size:var(--text-small);line-height:1.45;color:#cbbaf4;padding:0 2px",
                    "{note}"
                }
            }
        }
    }
}

/// The action, as a coloured word. Three actions, three colours, used
/// everywhere the answer appears so the colour alone carries it.
#[component]
fn ActionPill(action: bliss_proto::Action) -> Element {
    let (text, border) = match action {
        bliss_proto::Action::Proxy => ("rgba(238,130,196,.14)", PROXY_TONE),
        bliss_proto::Action::Direct => ("rgba(114,207,158,.14)", GOOD),
        bliss_proto::Action::Block => ("rgba(229,107,111,.14)", BAD),
        bliss_proto::Action::Vpn => ("rgba(126,179,238,.14)", VPN_TONE),
    };
    rsx! {
        // One width for all three words: the pills stand in a column down the
        // rule list, and every rule's tools wrap under it at the same width.
        span {
            style: "display:inline-block;min-width:126px;text-align:center;padding:3px 9px;\
                    border-radius:11px;font-size:var(--text-small);white-space:nowrap;\
                    background-color:{text};color:{border}",
            "{action.label()}"
        }
    }
}

// --- the rule editor ------------------------------------------------------------

/// The action a new rule starts with: anything but what already happens to
/// everything else, since a rule that repeats the fallback changes nothing.
fn suggested_action(fallback: Action) -> Action {
    match fallback {
        Action::Proxy => Action::Direct,
        Action::Direct | Action::Block | Action::Vpn => Action::Proxy,
    }
}

fn new_rule(action: Action, conditions: &str) {
    *DRAFT.write() = Some(Draft {
        at: None,
        name: String::new(),
        action,
        conditions: conditions.trim().to_owned(),
        problem: None,
        deleting: false,
    });
}

fn edit_rule(at: usize, rule: &bliss_proto::Rule) {
    *DRAFT.write() = Some(Draft {
        at: Some(at),
        name: rule.name.clone().unwrap_or_default(),
        action: rule.action,
        conditions: crate::rule_text::to_text(rule),
        problem: None,
        deleting: false,
    });
}

/// The shapes a condition takes, shown under the box they are typed into.
const CONDITION_HINTS: [(&str, &str); 8] = [
    ("youtube.com", "сайт и всё, что под ним"),
    ("full:a.example", "ровно это имя"),
    ("keyword:video", "слово где угодно в имени"),
    ("geosite:category-ru", "набор сайтов из geosite.dat"),
    ("geoip:ru", "адреса страны"),
    ("10.0.0.0/8", "адрес или подсеть"),
    ("port:443", "порт или диапазон 6881-6889"),
    (
        if cfg!(windows) {
            "process:telegram.exe"
        } else {
            "process:telegram-desktop"
        },
        "программа",
    ),
];

/// Adding or changing one rule, over the routing screen.
///
/// It closes by Save, Cancel, the cross, Esc or a click beside it — every way
/// out anyone might try. The screen before it offered an "add" that led
/// nowhere a rule could be written, and no obvious way back.
#[component]
fn RuleEditor(draft: Draft, vpn: bool) -> Element {
    let controller = use_context::<Controller>();
    let geoip = draft.conditions.to_ascii_lowercase().contains("geoip:");
    let heading = match draft.at {
        Some(at) => format!("Правило №{}", at + 1),
        None => "Новое правило".to_owned(),
    };
    let delete = {
        let controller = controller.clone();
        move || {
            let Some(current) = DRAFT() else { return };
            let Some(at) = current.at else { return };
            if current.deleting {
                controller.send(Command::DeleteRule(at));
                *DRAFT.write() = None;
            } else if let Some(open) = DRAFT.write().as_mut() {
                open.deleting = true;
            }
        }
    };
    let save = move || {
        let Some(current) = DRAFT() else { return };
        match crate::rule_text::parse(&current.name, current.action, &current.conditions) {
            Ok(rule) => {
                controller.send(Command::SaveRule {
                    at: current.at,
                    rule,
                });
                *DRAFT.write() = None;
            }
            Err(why) => {
                if let Some(open) = DRAFT.write().as_mut() {
                    open.problem = Some(why);
                }
            }
        }
    };
    // Cloned here rather than inside rsx: it builds handlers in its own order,
    // and a clone taken there can come after the button has moved the original.
    let save_on_key = save.clone();

    rsx! {
        div {
            class: "veil",
            // Ctrl+V leaves the window alone while this is open: see KEY_LISTENER.
            "data-modal": "true",
            onclick: move |_| *DRAFT.write() = None,
            div {
                class: "dialog-card",
                role: "dialog",
                aria_modal: "true",
                aria_label: "{heading}",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { style: "flex:none;display:flex;align-items:center;gap:10px",
                    span {
                        style: "font-weight:700;font-size:20px;line-height:1.2;\
                                font-family:var(--font-heading)",
                        "{heading}"
                    }
                    div { style: "margin-left:auto",
                        IconButton {
                            title: "Закрыть — Esc",
                            enabled: true,
                            onclick: move |_| *DRAFT.write() = None,
                            icon: rsx! { crate::icons::Close { size: 16, color: MUTED } },
                        }
                    }
                }

                // Only this part scrolls, so the heading and the buttons stay in
                // view however far the notes below push the height.
                div { class: "dialog-body",
                    // Why a save was refused, first: after a Ctrl+Enter the
                    // reason must be where the eye already is, not scrolled away.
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
                            placeholder: "можно не заполнять — назовётся по условиям",
                            autocomplete: "off",
                            spellcheck: "false",
                            style: "padding:8px 10px;border-radius:4px;border:none;\
                                    color:var(--color-text);font-size:14px",
                            oninput: move |e| {
                                if let Some(open) = DRAFT.write().as_mut() {
                                    open.name = e.value();
                                }
                            },
                        }
                    }

                    div { style: "flex:none;display:flex;flex-direction:column;gap:6px",
                        span { style: LABEL, "Что делать" }
                        // Wraps: with the VPN's choice there are four, and the
                        // dialog is narrower than four in the default window.
                        div { style: "display:flex;flex-wrap:wrap;gap:8px",
                            for action in actions(vpn, draft.action) {
                                button {
                                    key: "{action_key(action)}",
                                    aria_pressed: "{action == draft.action}",
                                    class: choice_class("seg-choice", action == draft.action, action),
                                    onclick: move |_| {
                                        if let Some(open) = DRAFT.write().as_mut() {
                                            open.action = action;
                                        }
                                    },
                                    span { class: "menu-dot {action_key(action)}" }
                                    "{action_phrase(action)}"
                                }
                            }
                        }
                    }

                    div { style: "flex:none;display:flex;flex-direction:column;gap:6px",
                        span { style: LABEL, "Условия — по одному в строке, хватит любого" }
                        textarea {
                            class: "field",
                            value: "{draft.conditions}",
                            rows: "5",
                            spellcheck: "false",
                            placeholder: "geoip:ru\ngeosite:category-ru\nyoutube.com",
                            style: "min-height:112px;resize:vertical;padding:9px 10px;\
                                    border-radius:4px;border:none;color:var(--color-text);\
                                    font-size:14px;line-height:1.55;\
                                    font-family:ui-monospace,Consolas,monospace",
                            onmounted: move |e: MountedEvent| async move {
                                let _ = e.data().set_focus(true).await;
                            },
                            oninput: move |e| {
                                if let Some(open) = DRAFT.write().as_mut() {
                                    open.conditions = e.value();
                                    open.problem = None;
                                }
                            },
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter && e.modifiers().ctrl() {
                                    e.prevent_default();
                                    save_on_key();
                                }
                            },
                        }
                    }

                    if geoip {
                        span {
                            style: "flex:none;font-size:var(--text-small);line-height:1.5;color:#cbbaf4;\
                                    padding:9px 11px;border-radius:4px;\
                                    background-color:rgba(203,186,244,.07);\
                                    box-shadow:inset 0 0 0 1px rgba(203,186,244,.18)",
                            "geoip сравнивает адреса, а не имена сайтов. Браузер через прокси \
                             называет сайт по имени, так что это правило поймает только \
                             программы, которые подключаются сразу по адресу. Сайты страны \
                             ловит geosite — например, geosite:category-ru."
                        }
                    }

                    div {
                        style: "flex:none;display:grid;grid-template-columns:auto 1fr;gap:2px 14px;\
                                font-size:var(--text-small);line-height:1.5",
                        for (example, meaning) in CONDITION_HINTS {
                            div { key: "{example}", style: "display:contents",
                                span {
                                    style: "font-family:ui-monospace,Consolas,monospace;\
                                            color:var(--color-neutral-300)",
                                    "{example}"
                                }
                                span { style: "color:var(--color-neutral-600)", "{meaning}" }
                            }
                        }
                    }
                }

                div { style: "flex:none;display:flex;align-items:center;gap:8px;padding-top:2px",
                    if draft.at.is_some() {
                        Button {
                            label: if draft.deleting { "Точно удалить?" } else { "Удалить" },
                            enabled: true,
                            onclick: move |_| delete(),
                            icon: rsx! { crate::icons::Trash { size: 15, color: BAD } },
                        }
                    }
                    span {
                        style: "margin-left:auto;font-size:var(--text-small);color:var(--color-neutral-700);\
                                white-space:nowrap",
                        "Ctrl+Enter — сохранить"
                    }
                    Button {
                        label: "Отмена",
                        enabled: true,
                        onclick: move |_| *DRAFT.write() = None,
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

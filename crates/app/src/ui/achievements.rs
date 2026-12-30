//! Achievement filters and cards.

use dioxus::prelude::*;

use super::{SCREEN_HEAD, SCROLL_COLUMN, components::*};

/// Every achievement as a card: its picture, what it is for, and how far
/// along — the opened ones first, in colour, with the day they opened.
#[component]
pub(super) fn Achievements(items: std::sync::Arc<Vec<crate::achievements::Item>>) -> Element {
    let opened = items.iter().filter(|a| a.got.is_some()).count();
    let total = items.len();
    let mut tab = use_signal(|| 0usize);
    rsx! {
        div {
            style: "flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;\
                    padding:18px 20px 18px 12px",
            div { style: "{SCREEN_HEAD}",
                h4 { style: "margin:0;font-size:21px;white-space:nowrap;flex:none", "Ачивки" }
                span { style: "font-size:var(--text-small);color:var(--color-neutral-500);white-space:nowrap",
                    "{opened} из {total}"
                }
            }
            div { style: "{SCROLL_COLUMN}",
                div {style:"padding-bottom:10px", Options {labels:vec!["Все","Полученные","Не полученные"], selected:tab(),choose:move |i| tab.set(i)} }
                if (tab()==1 && opened==0) || (tab()==2 && opened==total) {
                    div {class:"empty-hint", if opened==0 {"Пока нет полученных ачивок"} else {"Все ачивки получены!"}}
                }
                div { class: "ach-grid",
                    for item in items.iter().filter(|a|tab()==0 || (tab()==1)==a.got.is_some()) {
                        AchievementCard { key: "{item.id}", item: item.clone() }
                    }
                }
            }
        }
    }
}

#[component]
fn AchievementCard(item: crate::achievements::Item) -> Element {
    let class = if item.got.is_some() {
        "ach"
    } else {
        "ach locked"
    };
    let when = item.got.and_then(date);
    let width = format!("{}%", f64::from(item.permille) / 10.0);
    rsx! {
        div { class: "{class}",
            div { class: "ach-pic ach-pic-{item.picture}" }
            div { class: "ach-words",
                span { class: "ach-title", "{item.title}" }
                span { class: "ach-text", "{item.text}" }
                if let Some(when) = when {
                    span { class: "ach-when", "{when}" }
                } else if !item.progress.is_empty() {
                    div { class: "ach-bar",
                        div { style: "height:100%;width:{width}" }
                    }
                    span { class: "ach-when", "{item.progress}" }
                }
            }
        }
    }
}

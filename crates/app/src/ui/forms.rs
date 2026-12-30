//! Import controls, manual server editor and server details.

use dioxus::prelude::*;

use super::{ACCENT, MUTED, components::*};
use crate::engine::{Command, Controller, Frame, Link};

/// Paste a link, a list of them or a subscription's address; get servers.
///
/// The typed text lives in a local signal rather than in the frame, which is
/// republished twice a second and would fight whoever is typing. The engine's
/// answer comes back in `frame.added`; its `attempt` tells a fresh answer from
/// the one already on screen when this form appeared, so switching tabs does
/// not replay an old "added".
#[component]
pub(super) fn ImportForm(
    frame: Frame,
    placeholder: &'static str,
    /// Across its card rather than at most 680px wide: over cards with buttons
    /// of their own, so its buttons end where theirs do.
    #[props(default)]
    wide: bool,
    /// Offers the server form beside the field, for a server with no link.
    #[props(default)]
    manual: bool,
) -> Element {
    let controller = use_context::<Controller>();
    let qr_controller = controller.clone();
    let mut link = use_signal(String::new);
    let seen = use_hook(|| frame.added.as_ref().map(|added| added.attempt));
    let fresh = frame
        .added
        .clone()
        .filter(|added| Some(added.attempt) != seen);

    // Empty the field when a fresh success arrives, once. In an effect: writing
    // a signal while rendering would only render again for nothing.
    let succeeded = fresh
        .as_ref()
        .filter(|added| added.outcome.is_ok())
        .map(|added| added.attempt);
    use_effect(use_reactive((&succeeded,), move |(succeeded,)| {
        if succeeded.is_some() {
            link.set(String::new());
        }
    }));

    let submit = move |text: String| {
        if !text.trim().is_empty() {
            controller.send(Command::Import {
                text: Link(text),
                from_form: true,
            });
        }
    };
    let typed = !link().trim().is_empty();
    let width = if wide { "none" } else { "680px" };
    // Why the last picture gave no link; the engine's answer says the rest.
    let mut from_picture = use_signal(|| None::<String>);
    let read_picture = {
        let submit = submit.clone();
        let controller = qr_controller;
        move |e: FormEvent| {
            let files = e.files();
            let submit = submit.clone();
            let controller = controller.clone();
            spawn(async move {
                let Some(file) = files.first() else { return };
                let read = match file.read_bytes().await {
                    Ok(bytes) => crate::qr::read(&bytes),
                    Err(_) => Err("картинка не открылась".to_owned()),
                };
                match read {
                    Ok(text) => {
                        from_picture.set(None);
                        link.set(text.clone());
                        controller.send(Command::Achieve(crate::achievements::Event::ServerByQr));
                        submit(text);
                    }
                    Err(why) => from_picture.set(Some(why)),
                }
            });
        }
    };

    rsx! {
        div { style: "display:flex;flex-direction:column;gap:7px;max-width:{width}",
            // The field and the one button that acts on it; the other ways
            // to bring a server in are a quiet line under them.
            div { style: "display:flex;align-items:center;gap:8px",
                input {
                    class: "field",
                    r#type: "text",
                    value: "{link}",
                    aria_label: "{placeholder}",
                    placeholder: "{placeholder}",
                    autocomplete: "off",
                    spellcheck: "false",
                    style: "flex:1 1 220px;min-width:220px;padding:8px 10px;border-radius:4px;border:none;\
                            color:var(--color-text);font-size:14px;\
                            font-family:ui-monospace,Consolas,monospace",
                    oninput: move |e| link.set(e.value()),
                    onkeydown: {
                        let submit = submit.clone();
                        move |e: KeyboardEvent| {
                            if e.key() == Key::Enter {
                                submit(link());
                            }
                        }
                    },
                }
                Button {
                    label: "Добавить",
                    enabled: typed,
                    onclick: {
                        let submit = submit.clone();
                        move |_| submit(link())
                    },
                    icon: rsx! { crate::icons::Plus { size: 15, color: ACCENT } },
                }
            }
            div { style: "display:flex;align-items:center;flex-wrap:wrap;gap:4px;margin-left:-6px",
                span { style: "padding:0 2px 0 6px;font-size:var(--text-small);color:var(--color-neutral-600)", "или" }
                // Straight from the clipboard, in one click: the link is long,
                // and selecting a field to paste into is one more thing to aim at.
                QuietButton {
                    label: "вставить из буфера",
                    title: "Ctrl+V в любом месте окна делает то же",
                    // A clone like the others: rsx builds this handler before
                    // theirs, so moving the original here left them nothing.
                    onclick: {
                        let submit = submit.clone();
                        move |_| {
                            let submit = submit.clone();
                            spawn(async move {
                                if let Some(text) = crate::clipboard::paste().await {
                                    let text = text.trim().to_owned();
                                    link.set(text.clone());
                                    submit(text);
                                }
                            });
                        }
                    },
                    icon: rsx! { crate::icons::Copy { size: 14, color: ACCENT } },
                }
                // A link that came as a QR code: a screenshot or a photo of it.
                // A label, so the click opens the file input inside it.
                label {
                    class: "quiet-act",
                    title: "Картинка с QR-кодом сервера или подписки: скриншот или фото",
                    input {
                        r#type: "file",
                        accept: "image/*",
                        class: "qr-file",
                        onchange: read_picture,
                    }
                    crate::icons::Qr { size: 14, color: ACCENT }
                    "QR-код с картинки"
                }
                if manual {
                    QuietButton {
                        label: "заполнить вручную",
                        title: "Сервер без ссылки: адрес, протокол и ключи по полям",
                        onclick: move |_| open_form(None, bliss_proto::ServerForm::new_server()),
                        icon: rsx! { crate::icons::Pencil { size: 14, color: ACCENT } },
                    }
                }
            }
            if let Some(why) = from_picture() {
                span {
                    style: "font-size:var(--text-small);line-height:1.45;color:#f2a7ad;word-break:break-word",
                    "{why}"
                }
            }
            match fresh.map(|added| added.outcome) {
                Some(Ok(done)) => rsx! {
                    span { style: "font-size:var(--text-small);color:#72cf9e", "{elide(&done, 90)}" }
                },
                Some(Err(why)) => rsx! {
                    span {
                        style: "font-size:var(--text-small);line-height:1.45;color:#f2a7ad;word-break:break-word",
                        "{why}"
                    }
                },
                None => rsx! {},
            }
        }
    }
}

// --- a server by hand, and a server's or a subscription's card -----------------

/// The server form, while it is open: what is typed, where it goes, and the
/// answer to the last save.
#[derive(Clone, Debug, PartialEq)]
struct FormDraft {
    /// The server it changes, by place and tag; `None` for a new one.
    at: Option<(usize, String)>,
    form: bliss_proto::ServerForm,
    /// «Дополнительно» is open.
    more: bool,
    /// The save on its way, by its number in `Frame.saved`.
    waiting: Option<u64>,
    problem: Option<String>,
}

static FORM: GlobalSignal<Option<FormDraft>> = Signal::global(|| None);

pub(super) fn close_editor() {
    *FORM.write() = None;
}

/// Numbers the form's saves, so its answer is told from an older one.
static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Open the form: empty for a new server, or filled from one to change.
fn open_form(at: Option<(usize, String)>, form: bliss_proto::ServerForm) {
    *FORM.write() = Some(FormDraft {
        at,
        form,
        more: false,
        waiting: None,
        problem: None,
    });
}

// A control reads and writes the same member. Keep the mapping in one place
// so an unknown field is a compile error and reading one never copies the form.
macro_rules! server_fields {
    ($($variant:ident => $member:ident),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Field { $($variant),+ }

        impl Field {
            fn value(self, form: &bliss_proto::ServerForm) -> &str {
                match self {
                    Self::Security if form.security.is_empty() => "none",
                    Self::Transport if form.transport.is_empty() => "tcp",
                    $(Self::$variant => &form.$member),+
                }
            }

            fn update(self, form: &mut bliss_proto::ServerForm, value: String) {
                if self == Self::Protocol && form.protocol != value {
                    suit_protocol(form, &value);
                }
                match self {
                    $(Self::$variant => form.$member = value),+
                }
            }
        }
    };
}

server_fields! {
    Protocol => protocol,
    Name => name,
    Address => address,
    Port => port,
    Id => id,
    Flow => flow,
    Encryption => encryption,
    Cipher => cipher,
    Method => method,
    User => user,
    Password => password,
    Security => security,
    Sni => sni,
    Fingerprint => fingerprint,
    Alpn => alpn,
    Pinned => pinned,
    VerifyNames => verify_names,
    Ech => ech,
    PublicKey => public_key,
    ShortId => short_id,
    SpiderX => spider_x,
    Mldsa65 => mldsa65,
    Transport => transport,
    Host => host,
    Path => path,
    Mode => mode,
    Extra => extra,
    ServiceName => service_name,
    Authority => authority,
    Header => header,
    Seed => seed,
    Mtu => mtu,
    Obfs => obfs,
    Hop => hop,
    PrivateKey => private_key,
    PeerKey => peer_key,
    PreSharedKey => pre_shared_key,
    LocalAddresses => local_addresses,
    Reserved => reserved,
    Finalmask => finalmask,
}

#[derive(Clone, PartialEq)]
struct BoundField {
    field: Field,
    value: String,
}

fn set_field(field: Field, value: String) {
    if let Some(open) = FORM.write().as_mut() {
        field.update(&mut open.form, value);
        open.problem = None;
    }
}

/// What a protocol is usually set up with, put in when it is picked: Trojan
/// is a TLS server, REALITY is VLESS's, Shadowsocks needs a method.
fn suit_protocol(form: &mut bliss_proto::ServerForm, protocol: &str) {
    match protocol {
        "vless" => {
            if form.security.is_empty() || form.security == "none" {
                form.security = "reality".to_owned();
            }
        }
        "vmess" => {
            form.flow.clear();
            if form.security == "reality" {
                form.security = "tls".to_owned();
            }
            if form.cipher.is_empty() {
                form.cipher = "auto".to_owned();
            }
        }
        "trojan" => {
            form.flow.clear();
            form.security = "tls".to_owned();
        }
        "ss" => {
            form.flow.clear();
            form.security = "none".to_owned();
            if form.method.is_empty() {
                form.method = "2022-blake3-aes-128-gcm".to_owned();
            }
        }
        _ => {}
    }
}

const FINGERPRINTS: [(&str, &str); 7] = [
    ("chrome", "Chrome"),
    ("firefox", "Firefox"),
    ("safari", "Safari"),
    ("ios", "iOS"),
    ("android", "Android"),
    ("edge", "Edge"),
    ("random", "случайный"),
];

/// A text field of the form.
#[component]
fn FormInput(
    label: &'static str,
    input: BoundField,
    #[props(default)] placeholder: &'static str,
    #[props(default)] mono: bool,
) -> Element {
    let BoundField { field, value } = input;
    let font = if mono {
        "font-family:ui-monospace,Consolas,monospace;font-size:var(--text-small)"
    } else {
        "font-size:14px"
    };
    rsx! {
        div { style: "flex:1;min-width:0;display:flex;flex-direction:column;gap:5px",
            span { style: LABEL, "{label}" }
            input {
                class: "field",
                r#type: "text",
                value: "{value}",
                aria_label: "{label}",
                placeholder: "{placeholder}",
                autocomplete: "off",
                spellcheck: "false",
                style: "padding:7px 10px;border-radius:4px;border:none;color:var(--color-text);{font}",
                oninput: move |e| set_field(field, e.value()),
            }
        }
    }
}

/// One of a few values, as pills.
#[component]
fn FormPills(
    label: &'static str,
    input: BoundField,
    choices: Vec<(&'static str, &'static str)>,
) -> Element {
    let BoundField { field, value } = input;
    rsx! {
        div { style: "flex:none;display:flex;flex-direction:column;gap:6px",
            span { style: LABEL, "{label}" }
            div { style: "display:flex;flex-wrap:wrap;gap:6px",
                for (choice, shown) in choices {
                    button {
                        key: "{choice}",
                        aria_pressed: "{value == choice}",
                        class: if value == choice { "pill-choice on pick" } else { "pill-choice" },
                        onclick: move |_| set_field(field, choice.to_owned()),
                        "{shown}"
                    }
                }
            }
        }
    }
}

/// A server by hand, or one being changed: the fields its protocol has, the
/// security and the transport, and the rarer ones under «Дополнительно».
#[component]
pub(super) fn ServerFormDialog(saved: Option<crate::engine::Added>) -> Element {
    let controller = use_context::<Controller>();
    // The answer to this form's save: closed on success, the reason shown
    // otherwise. In an effect: a render must not write a signal.
    use_effect(use_reactive((&saved,), move |(saved,)| {
        let Some(saved) = saved else { return };
        let ours = FORM.peek().as_ref().and_then(|d| d.waiting) == Some(saved.attempt);
        if !ours {
            return;
        }
        match saved.outcome {
            Ok(_) => close_editor(),
            Err(why) => {
                if let Some(open) = FORM.write().as_mut() {
                    open.problem = Some(why);
                    open.waiting = None;
                }
            }
        }
    }));
    // Only the dialog subscribes to typing. Borrow the draft for rendering
    // and take an owned copy only when sending a save to the engine.
    let draft = FORM.read();
    let Some(draft) = draft.as_ref() else {
        return rsx! {};
    };
    let save = move |_| {
        let Some(current) = FORM() else { return };
        let attempt = SAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if let Some(open) = FORM.write().as_mut() {
            open.waiting = Some(attempt);
        }
        controller.send(Command::SaveServer {
            at: current.at,
            form: Box::new(current.form),
            attempt,
        });
    };
    let form = &draft.form;
    let bind = |field: Field| BoundField {
        field,
        value: field.value(form).to_owned(),
    };
    let protocol = form.protocol.as_str();
    let streamed = matches!(protocol, "vless" | "vmess" | "trojan" | "ss");
    let security = Field::Security.value(form);
    let transport = Field::Transport.value(form);
    let more = draft.more;
    let heading = if draft.at.is_some() {
        "Сервер"
    } else {
        "Новый сервер"
    };
    let protocols: Vec<(&str, &str)> = bliss_proto::PROTOCOLS.to_vec();
    let methods: Vec<(&str, &str)> = bliss_proto::SS_METHODS.iter().map(|m| (*m, *m)).collect();

    rsx! {
        div {
            class: "veil",
            "data-modal": "true",
            onclick: move |_| close_editor(),
            div {
                class: "dialog-card",
                role: "dialog",
                aria_modal: "true",
                aria_label: "{heading}",
                tabindex: "-1",
                onmounted: move |e: MountedEvent| async move {
                    let _ = e.data().set_focus(true).await;
                },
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
                            onclick: move |_| close_editor(),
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
                    FormPills { label: "Протокол", input: bind(Field::Protocol), choices: protocols }
                    FormInput { label: "Название", input: bind(Field::Name), placeholder: "можно не заполнять — назовётся по адресу" }
                    div { style: "flex:none;display:flex;gap:10px",
                        div { style: "flex:3;min-width:0;display:flex",
                            FormInput { label: "Адрес", input: bind(Field::Address), placeholder: "имя или IP сервера", mono: true }
                        }
                        div { style: "flex:1;min-width:0;display:flex",
                            FormInput { label: "Порт", input: bind(Field::Port), placeholder: "443", mono: true }
                        }
                    }

                    {match protocol {
                        "vless" => rsx! {
                            FormInput { label: "UUID", input: bind(Field::Id), placeholder: "11111111-2222-…", mono: true }
                            FormPills { label: "Flow", input: bind(Field::Flow),
                                choices: vec![("", "нет"), ("xtls-rprx-vision", "vision"), ("xtls-rprx-vision-udp443", "vision-udp443")] }
                        },
                        "vmess" => rsx! {
                            FormInput { label: "UUID", input: bind(Field::Id), placeholder: "11111111-2222-…", mono: true }
                            FormPills { label: "Шифр", input: bind(Field::Cipher),
                                choices: vec![("auto", "auto"), ("aes-128-gcm", "aes-128-gcm"), ("chacha20-poly1305", "chacha20-poly1305"), ("none", "none"), ("zero", "zero")] }
                        },
                        "trojan" => rsx! {
                            FormInput { label: "Пароль", input: bind(Field::Password), mono: true }
                        },
                        "ss" => rsx! {
                            FormPills { label: "Шифр", input: bind(Field::Method), choices: methods }
                            FormInput { label: "Пароль", input: bind(Field::Password), mono: true }
                        },
                        "socks" => rsx! {
                            div { style: "flex:none;display:flex;gap:10px",
                                FormInput { label: "Пользователь", input: bind(Field::User), placeholder: "без входа — пусто", mono: true }
                                FormInput { label: "Пароль", input: bind(Field::Password), mono: true }
                            }
                        },
                        "hysteria2" => rsx! {
                            FormInput { label: "Пароль (auth)", input: bind(Field::Password), mono: true }
                            FormInput { label: "SNI", input: bind(Field::Sni), placeholder: "по умолчанию — адрес", mono: true }
                            div { style: "flex:none;display:flex;gap:10px",
                                FormInput { label: "Пароль Salamander", input: bind(Field::Obfs), placeholder: "без обфускации — пусто", mono: true }
                                FormInput { label: "Прыжки по портам", input: bind(Field::Hop), placeholder: "20000-30000", mono: true }
                            }
                        },
                        "wireguard" => rsx! {
                            FormInput { label: "Закрытый ключ", input: bind(Field::PrivateKey), placeholder: "base64", mono: true }
                            FormInput { label: "Открытый ключ сервера", input: bind(Field::PeerKey), placeholder: "base64", mono: true }
                            FormInput { label: "Адреса в туннеле", input: bind(Field::LocalAddresses), placeholder: "10.0.0.2/32, fd00::2/128", mono: true }
                        },
                        _ => rsx! {},
                    }}

                    if streamed {
                        FormPills { label: "Защита", input: bind(Field::Security),
                            choices: vec![("none", "нет"), ("tls", "TLS"), ("reality", "REALITY")] }
                        if security == "tls" {
                            FormInput { label: "SNI", input: bind(Field::Sni), placeholder: "по умолчанию — адрес", mono: true }
                            FormPills { label: "Отпечаток", input: bind(Field::Fingerprint), choices: FINGERPRINTS.to_vec() }
                        }
                        if security == "reality" {
                            FormInput { label: "SNI — сайт для маскировки", input: bind(Field::Sni), placeholder: "www.example.com", mono: true }
                            FormInput { label: "Открытый ключ (pbk)", input: bind(Field::PublicKey), mono: true }
                            FormInput { label: "Short ID", input: bind(Field::ShortId), placeholder: "можно пусто", mono: true }
                            FormPills { label: "Отпечаток", input: bind(Field::Fingerprint), choices: FINGERPRINTS.to_vec() }
                        }
                        FormPills { label: "Транспорт", input: bind(Field::Transport),
                            choices: vec![("tcp", "TCP"), ("ws", "WebSocket"), ("httpupgrade", "HTTPUpgrade"), ("xhttp", "XHTTP"), ("grpc", "gRPC"), ("kcp", "mKCP")] }
                        {match transport {
                            "ws" | "httpupgrade" | "xhttp" => rsx! {
                                div { style: "flex:none;display:flex;gap:10px",
                                    FormInput { label: "Host", input: bind(Field::Host), mono: true }
                                    FormInput { label: "Путь", input: bind(Field::Path), placeholder: "/", mono: true }
                                }
                                if transport == "xhttp" {
                                    FormPills { label: "Режим", input: bind(Field::Mode),
                                        choices: vec![("auto", "auto"), ("packet-up", "packet-up"), ("stream-up", "stream-up"), ("stream-one", "stream-one")] }
                                }
                            },
                            "grpc" => rsx! {
                                FormInput { label: "serviceName", input: bind(Field::ServiceName), mono: true }
                            },
                            "kcp" => rsx! {
                                FormPills { label: "Маскировка", input: bind(Field::Header),
                                    choices: vec![("none", "нет"), ("srtp", "srtp"), ("utp", "utp"), ("wechat-video", "wechat-video"), ("dtls", "dtls"), ("wireguard", "wireguard")] }
                                FormInput { label: "Seed", input: bind(Field::Seed), mono: true }
                            },
                            _ => rsx! {},
                        }}
                    }

                    button {
                        class: "check-row",
                        aria_expanded: "{more}",
                        style: "flex:none;display:flex;align-items:center;gap:8px;margin:0 -10px;\
                                padding:7px 10px;border-radius:4px;font-size:var(--text-small);\
                                color:var(--color-neutral-400)",
                        onclick: move |_| {
                            if let Some(open) = FORM.write().as_mut() {
                                open.more = !open.more;
                            }
                        },
                        if more {
                            crate::icons::ChevronUp { size: 14, color: MUTED }
                        } else {
                            crate::icons::ChevronDown { size: 14, color: MUTED }
                        }
                        "Дополнительно"
                    }
                    if more {
                        {match protocol {
                            "vless" => rsx! {
                                FormInput { label: "Шифрование (VLESS Encryption)", input: bind(Field::Encryption), placeholder: "none", mono: true }
                            },
                            "wireguard" => rsx! {
                                FormInput { label: "Общий ключ (PSK)", input: bind(Field::PreSharedKey), mono: true }
                                div { style: "flex:none;display:flex;gap:10px",
                                    FormInput { label: "Reserved", input: bind(Field::Reserved), placeholder: "0,0,0", mono: true }
                                    FormInput { label: "MTU", input: bind(Field::Mtu), placeholder: "1420", mono: true }
                                }
                            },
                            "hysteria2" => rsx! {
                                FormInput { label: "ALPN", input: bind(Field::Alpn), mono: true }
                                FormInput { label: "Закреплённый сертификат (SHA-256)", input: bind(Field::Pinned), mono: true }
                            },
                            _ => rsx! {},
                        }}
                        if streamed && security == "tls" {
                            FormInput { label: "ALPN", input: bind(Field::Alpn), placeholder: "h2,http/1.1", mono: true }
                            FormInput { label: "Закреплённый сертификат (SHA-256)", input: bind(Field::Pinned), mono: true }
                            FormInput { label: "Имена сертификата (vcn)", input: bind(Field::VerifyNames), mono: true }
                            FormInput { label: "ECH", input: bind(Field::Ech), mono: true }
                        }
                        if streamed && security == "reality" {
                            FormInput { label: "SpiderX", input: bind(Field::SpiderX), mono: true }
                            FormInput { label: "ML-DSA-65 (pqv)", input: bind(Field::Mldsa65), mono: true }
                        }
                        if streamed && transport == "xhttp" {
                            FormInput { label: "extra (JSON)", input: bind(Field::Extra), mono: true }
                        }
                        if streamed && transport == "grpc" {
                            FormInput { label: "authority", input: bind(Field::Authority), mono: true }
                        }
                        if streamed && transport == "kcp" {
                            FormInput { label: "MTU", input: bind(Field::Mtu), mono: true }
                        }
                        if streamed && transport == "tcp" {
                            FormPills { label: "Маскировка TCP", input: bind(Field::Header),
                                choices: vec![("none", "нет"), ("http", "HTTP")] }
                            if form.header == "http" {
                                div { style: "flex:none;display:flex;gap:10px",
                                    FormInput { label: "Host", input: bind(Field::Host), mono: true }
                                    FormInput { label: "Путь", input: bind(Field::Path), placeholder: "/", mono: true }
                                }
                            }
                        }
                        FormInput { label: "finalmask (fm, JSON)", input: bind(Field::Finalmask), mono: true }
                    }
                }
                div { style: "flex:none;display:flex;align-items:center;gap:8px;padding-top:2px",
                    div { style: "margin-left:auto" }
                    Button {
                        label: "Отмена",
                        enabled: true,
                        onclick: move |_| close_editor(),
                        icon: rsx! { crate::icons::Close { size: 15, color: MUTED } },
                    }
                    Button {
                        label: if draft.waiting.is_some() { "Сохраняю…" } else { "Сохранить" },
                        enabled: draft.waiting.is_none(),
                        onclick: save,
                        icon: rsx! { crate::icons::Check { size: 15, color: ACCENT } },
                    }
                }
            }
        }
    }
}

/// A server's or a subscription's card: every field, the secrets hidden until
/// asked for, and the link to copy or show as a QR code for the phone.
#[component]
pub(super) fn CardDialog(card: crate::engine::Card) -> Element {
    let controller = use_context::<Controller>();
    let mut shown = use_signal(std::collections::BTreeSet::<usize>::new);
    let mut qr = use_signal(|| false);
    let mut note = use_signal(String::new);
    let close = {
        let controller = controller.clone();
        move |_| controller.send(Command::CloseCard)
    };
    let link = card.link.clone();
    let code = if qr() {
        crate::qr::of(&card.link)
    } else {
        None
    };
    // The code with a quiet zone of four modules round it.
    let span_of = code.as_ref().map_or(0, |c| c.side + 8);
    let what = if card.server.is_some() {
        "ссылку"
    } else {
        "адрес"
    };
    let server = card.server.clone();

    rsx! {
        div {
            class: "veil",
            "data-modal": "true",
            onclick: close.clone(),
            div {
                class: "dialog-card",
                role: "dialog",
                aria_modal: "true",
                aria_label: "{card.title}",
                tabindex: "-1",
                onmounted: move |e: MountedEvent| async move {
                    let _ = e.data().set_focus(true).await;
                },
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { style: "flex:none;display:flex;align-items:center;gap:10px;min-width:0",
                    span {
                        style: "min-width:0;overflow:hidden;white-space:nowrap;font-weight:700;\
                                font-size:20px;line-height:1.2;font-family:var(--font-heading)",
                        title: "{card.title}",
                        "{elide(&card.title, 40)}"
                    }
                    div { style: "margin-left:auto;flex:none",
                        IconButton {
                            title: "Закрыть — Esc",
                            enabled: true,
                            onclick: close.clone(),
                            icon: rsx! { crate::icons::Close { size: 16, color: MUTED } },
                        }
                    }
                }
                div { class: "dialog-body",
                    if let Some(code) = code {
                        div { style: "flex:none;display:flex;flex-direction:column;align-items:center;gap:8px",
                            // Dark modules on white with a quiet zone of four, as
                            // a camera expects: a code drawn in the theme's colours
                            // would not scan.
                            svg {
                                width: "240", height: "240",
                                view_box: "-4 -4 {span_of} {span_of}",
                                style: "border-radius:12px",
                                rect { x: "-4", y: "-4", width: "{span_of}", height: "{span_of}", fill: "#ffffff" }
                                path { d: "{code.path}", fill: "#140f1d" }
                            }
                            span { style: "font-size:var(--text-small);color:var(--color-neutral-600)",
                                "Наведите камеру телефона: Bliss → «Добавить» → «QR-код»"
                            }
                        }
                    }
                    div {
                        style: "flex:none;display:grid;grid-template-columns:auto minmax(0,1fr);\
                                gap:7px 16px;font-size:var(--text-small);line-height:1.45",
                        for (i, row) in card.rows.iter().cloned().enumerate() {
                            div { key: "{i}", style: "display:contents",
                                span { style: "color:var(--color-neutral-500);white-space:nowrap", "{row.label}" }
                                if row.secret && !shown().contains(&i) {
                                    span {
                                        class: "reveal",
                                        title: "Показать",
                                        onclick: move |_| { shown.write().insert(i); },
                                        "•••••••• показать"
                                    }
                                } else {
                                    span {
                                        style: "min-width:0;word-break:break-all;-webkit-user-select:text;\
                                                user-select:text;font-family:ui-monospace,Consolas,monospace;\
                                                font-size:var(--text-small);color:var(--color-neutral-200)",
                                        "{row.value}"
                                    }
                                }
                            }
                        }
                    }
                    if !note().is_empty() {
                        span { style: "flex:none;font-size:var(--text-small);color:var(--color-neutral-500)", "{note}" }
                    }
                }
                div { style: "flex:none;display:flex;align-items:center;flex-wrap:wrap;gap:8px;padding-top:2px",
                    if let Some(server) = server {
                        if server.manual {
                            Button {
                                label: "Изменить",
                                enabled: true,
                                onclick: {
                                    let controller = controller.clone();
                                    let server = server.clone();
                                    move |_| {
                                        open_form(Some((server.index, server.tag.clone())), server.form.clone());
                                        controller.send(Command::CloseCard);
                                    }
                                },
                                icon: rsx! { crate::icons::Pencil { size: 15, color: MUTED } },
                            }
                        } else {
                            Button {
                                label: "Копия для правки",
                                enabled: true,
                                onclick: {
                                    let controller = controller.clone();
                                    let server = server.clone();
                                    move |_| {
                                        open_form(None, server.form.clone());
                                        controller.send(Command::CloseCard);
                                    }
                                },
                                icon: rsx! { crate::icons::Pencil { size: 15, color: MUTED } },
                            }
                        }
                    }
                    div { style: "margin-left:auto" }
                    Button {
                        label: if qr() { "Скрыть QR-код" } else { "QR-код" },
                        enabled: true,
                        onclick: move |_| qr.set(!qr()),
                        icon: rsx! { crate::icons::Qr { size: 15, color: MUTED } },
                    }
                    Button {
                        label: "Скопировать {what}",
                        enabled: true,
                        onclick: move |_| {
                            note.set(if crate::clipboard::copy(&link) {
                                format!("{} в буфере обмена — отправьте его, кому нужно", if what == "ссылку" { "Ссылка" } else { "Адрес" })
                            } else {
                                "буфер обмена занят другой программой".to_owned()
                            });
                        },
                        icon: rsx! { crate::icons::Copy { size: 15, color: ACCENT } },
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Field;
    use bliss_proto::ServerForm;

    #[test]
    fn empty_choices_show_defaults_without_writing_them() {
        let mut form = ServerForm::default();
        assert_eq!(Field::Transport.value(&form), "tcp");
        assert_eq!(Field::Security.value(&form), "none");
        assert!(form.security.is_empty() && form.transport.is_empty());
        Field::Transport.update(&mut form, "ws".into());
        assert_eq!(Field::Transport.value(&form), "ws");
        assert_eq!(form.transport, "ws");
    }

    #[test]
    fn only_a_protocol_change_applies_protocol_defaults() {
        let mut form = ServerForm {
            protocol: "vless".into(),
            security: "none".into(),
            ..ServerForm::default()
        };
        Field::Name.update(&mut form, "Example".into());
        Field::Protocol.update(&mut form, "vless".into());
        assert_eq!(form.security, "none");
        Field::Protocol.update(&mut form, "trojan".into());
        assert_eq!(form.security, "tls");
        assert_eq!(form.protocol, "trojan");
        assert_eq!(Field::Name.value(&form), "Example");
    }
}

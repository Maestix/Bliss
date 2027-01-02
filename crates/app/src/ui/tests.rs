use super::*;
use super::{servers::SERVER_COLUMNS, traffic::CONNECTION_COLUMNS};

// The inline-style checks cover the window and every screen.
const SOURCE: &str = concat!(
    include_str!("../ui.rs"),
    "\n",
    include_str!("achievements.rs"),
    "\n",
    include_str!("components.rs"),
    "\n",
    include_str!("connection.rs"),
    "\n",
    include_str!("dns.rs"),
    "\n",
    include_str!("forms.rs"),
    "\n",
    include_str!("routing.rs"),
    "\n",
    include_str!("servers.rs"),
    "\n",
    include_str!("settings.rs"),
    "\n",
    include_str!("subscriptions.rs"),
    "\n",
    include_str!("traffic.rs"),
    "\n",
    include_str!("vpn.rs"),
);

#[test]
fn a_running_engine_does_not_mask_a_failed_adapter() {
    let mut frame = Frame::default();
    frame.state = State::Running;
    frame.tun.on = true;
    frame.tun.problem = Some("adapter stopped".into());
    assert_eq!(frame.connection_label(), "Ошибка TUN");
    assert!(tray_tooltip(&frame).contains("Ошибка TUN"));
    frame.tun.carrying = true;
    frame.blocked = true;
    assert_eq!(frame.connection_label(), "Блокировка");
    frame.blocked = false;
    assert_eq!(frame.connection_label(), "Подключено");
    frame.state = State::Stopped;
    frame.tun.carrying = false;
    assert!(frame.tun_issue().is_none());
}

/// The frames Windows chooses between, and the ones `icon_side` asks for.
/// Most converters write one 256 px frame, and then every window icon is
/// that frame shrunk.
#[test]
fn the_icon_has_a_frame_for_every_window_icon_size() {
    const ICO: &[u8] = include_bytes!("../../assets/bliss.ico");
    assert_eq!(ICO[..4], [0, 0, 1, 0], "not an icon file");
    let count = usize::from(u16::from_le_bytes([ICO[4], ICO[5]]));
    // Each directory entry is 16 bytes and starts with the width; 0 is 256.
    let sides: Vec<u32> = (0..count)
        .map(|i| match ICO[6 + 16 * i] {
            0 => 256,
            side => u32::from(side),
        })
        .collect();
    let mut expected = MARK_FRAMES.to_vec();
    expected.extend([128, 256]);
    assert_eq!(sides, expected);

    // Every scale Windows offers up to 300% lands exactly on a frame, so the
    // shell never resizes one. Any other scale — a custom 275%, or 400% —
    // rounds down to a window-icon frame, never up to one of Explorer's.
    const OFFERED: [u32; 8] = [100, 125, 150, 175, 200, 225, 250, 300];
    for percent in (100..=500).step_by(25) {
        let scale = f64::from(percent) / 100.0;
        for at_100 in [16.0, 32.0] {
            let side = icon_side(at_100, scale);
            assert!(
                MARK_FRAMES.contains(&side),
                "{at_100} px at {percent}%: {side}"
            );
            if OFFERED.contains(&percent) {
                assert_eq!(
                    f64::from(side),
                    (at_100 * scale).round(),
                    "{at_100} px at {percent}%"
                );
            }
        }
    }
}

/// WebView2 cannot be created in a minimized window, and dioxus-desktop
/// unwraps the error: minimized as it was built, in `with_on_window`, the
/// window died at every `--minimized` start before it appeared. `App`
/// minimizes it once the page exists.
#[test]
fn the_window_is_not_minimized_before_its_page_exists() {
    let source = SOURCE;
    let start = source.find("pub fn launch(").expect("launch is in ui.rs");
    let end = start + source[start..].find("\n}\n").expect("launch ends");
    let code: String = source[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        !code.contains("set_minimized"),
        "launch minimizes the window before WebView2 is created in it"
    );
}

/// Hidden with its fade, the menu flashed at the program's place — the
/// fade follows the window there. The fade goes off before the window is
/// hidden and comes back only once it stands where the program does.
#[test]
fn the_menu_leaves_without_a_fade() {
    let source = SOURCE;
    let start = source
        .find("fn out_of_menu(")
        .expect("out_of_menu is in ui.rs");
    let end = start + source[start..].find("\n}\n").expect("it ends");
    let code: String = source[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let at = |text: &str| {
        code.find(text)
            .unwrap_or_else(|| panic!("{text} in out_of_menu"))
    };
    assert!(at("animated(window, false)") < at("set_visible(false)"));
    assert!(at("set_outer_position") < at("animated(window, true)"));
}

/// A frame nobody can see is not drawn, and whatever shows the window
/// again from the tray brings the page up to date first — shown before
/// that, it would stand there with the numbers of whenever it was hidden.
#[test]
fn frames_are_drawn_only_where_they_are_seen() {
    let source = SOURCE;
    let body = |start: &str| {
        let from = source
            .find(start)
            .unwrap_or_else(|| panic!("{start} in ui.rs"));
        let rest = &source[from..];
        &rest[..rest.find("\n}\n").expect("it ends")]
    };
    let app = body("fn App() -> Element {");
    let asks = app
        .find("if seen(&window)")
        .expect("the loop asks who can see");
    let draws = app
        .find("frame.set(controller.frame())")
        .expect("the loop draws");
    assert!(
        asks < draws,
        "drawn before asking whether anyone can see it"
    );

    let tray = body("fn Tray(frame");
    for show in ["out_of_the_tray(&clicked)", "into_menu(&clicked"] {
        for (at, _) in tray.match_indices(show) {
            let before = &tray[..at];
            let caught = before
                .rfind("catch_up(")
                .unwrap_or_else(|| panic!("{show} with nothing caught up"));
            let between = &before[caught..];
            assert!(
                !between.contains("} else") && !between.contains("=>"),
                "{show} in a branch that did not catch up"
            );
        }
    }
}

/// A window brought out of the tray is shown cloaked and uncloaked once
/// the page has painted: shown at once, the tray's menu stood for its
/// first 10 to 70ms as the program cut to its shape.
#[test]
fn a_window_is_seen_only_once_it_is_painted() {
    let source = SOURCE;
    let body = |start: &str| {
        let from = source
            .find(start)
            .unwrap_or_else(|| panic!("{start} in ui.rs"));
        let rest = &source[from..];
        &rest[..rest.find("\n}\n").expect("it ends")]
    };
    let tray = body("fn Tray(frame");
    for who in ["showing", "bringing"] {
        let cloak = tray
            .find(&format!("cloaked(&{who}, true)"))
            .unwrap_or_else(|| panic!("{who} is cloaked"));
        let show = tray
            .find(&format!("{who}.set_visible(true)"))
            .unwrap_or_else(|| panic!("{who} is shown"));
        let painted = tray[show..]
            .find("when_painted(")
            .unwrap_or_else(|| panic!("{who} waits for the paint"));
        let uncloak = tray[show + painted..]
            .find("cloaked(&")
            .unwrap_or_else(|| panic!("{who} is uncloaked"));
        assert!(cloak < show, "{who} shown before it is cloaked");
        assert!(
            tray[show + painted + uncloak..].starts_with("cloaked(&window, false)")
                || tray[show + painted + uncloak..].starts_with("cloaked(&showing, false)"),
            "{who} uncloaked by something else"
        );
    }
    // And nothing else shows a hidden window straight away.
    let out = body("fn out_of_the_tray(");
    assert!(
        !out.contains("set_visible(true)"),
        "out_of_the_tray shows it at once"
    );
    assert!(
        PAINTED.contains("setTimeout"),
        "a page that does not paint must not keep it away"
    );
}

/// The VPN's choice is offered once there is a VPN — and wherever it is
/// the choice already, so a rule that sends there says so after the VPN
/// has been removed.
#[test]
fn the_vpn_is_offered_when_there_is_one() {
    assert!(!actions(false, Action::Proxy).contains(&Action::Vpn));
    assert!(actions(true, Action::Proxy).contains(&Action::Vpn));
    assert!(actions(false, Action::Vpn).contains(&Action::Vpn));
    // The CSS has a colour for every choice there can be.
    for action in actions(true, Action::Proxy) {
        let key = action_key(action);
        for class in [".menu-dot.", ".seg-choice.on.", ".pill-choice.on."] {
            assert!(APP_CSS.contains(&format!("{class}{key}")), "{class}{key}");
        }
    }
}

/// The menu grows by its presets rather than taking their room from the
/// server list, four lines at most, and the list's height in app.css is
/// those four lines.
#[test]
fn the_menu_grows_with_its_presets() {
    assert_eq!(menu_height(0), MENU_SIZE.1);
    assert!(menu_height(1) > MENU_SIZE.1);
    assert!(menu_height(3) > menu_height(1));
    assert_eq!(
        menu_height(PRESET_LINES),
        menu_height(24),
        "past four it scrolls"
    );
    let block = APP_CSS
        .split(".tray-presets {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect(".tray-presets is in app.css");
    let tall = format!("max-height: {}px", PRESET_LINE as usize * PRESET_LINES - 2);
    assert!(block.contains(&tall), "{tall} in {block}");
}

/// The tray's menu is the window in a small shape, and tao lets a
/// borderless window be dragged by its edges while it is resizable, and
/// Win+Up maximizes it while it is maximizable: the menu stretched. The
/// menu takes both away, and has to give both back, or the program could
/// never be resized again after the first menu.
#[test]
fn the_menu_keeps_its_shape() {
    fn body(name: &str) -> String {
        let source = SOURCE;
        let start = source
            .find(&format!("fn {name}("))
            .expect("the function is in ui.rs");
        let end = start + source[start..].find("\n}\n").expect("it ends");
        source[start..end]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect()
    }
    let (into, out) = (body("into_menu"), body("out_of_menu"));
    for call in ["set_resizable", "set_maximizable"] {
        assert!(
            into.contains(&format!("{call}(false)")),
            "the menu keeps {call}"
        );
        assert!(
            out.contains(&format!("{call}(true)")),
            "the program loses {call}"
        );
    }
}

/// WebView2 ignores every `::-webkit-scrollbar` rule on an element that
/// sets either standard scrollbar property, and draws its own bar, whose
/// arrows stay when there is nothing to scroll. Set on `*`, they put two
/// arrows and no bar beside every pane that fit, the settings card first.
/// So neither is set anywhere: not in the stylesheets, not inline. The
/// names are assembled here, or this test would find them in itself.
#[test]
fn the_standard_scrollbar_properties_stay_unset() {
    fn without_comments(css: &str) -> String {
        let mut out = String::new();
        let mut rest = css;
        while let Some(start) = rest.find("/*") {
            out.push_str(&rest[..start]);
            rest = match rest[start + 2..].find("*/") {
                Some(end) => &rest[start + 2 + end + 2..],
                None => "",
            };
        }
        out.push_str(rest);
        out
    }
    let code: String = SOURCE
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let sources = [
        ("app.css", without_comments(APP_CSS)),
        ("theme.css", without_comments(THEME)),
        ("ui.rs", code),
    ];
    for part in ["width", "color"] {
        let property = format!("scrollbar-{part}");
        for (name, text) in &sources {
            assert!(!text.contains(&property), "{name} sets {property}");
        }
    }
    assert!(
        sources[0].1.contains("::-webkit-scrollbar-thumb"),
        "app.css draws the thumb"
    );
}

/// The bunny in the tray's menu, composited onto the card colour the same
/// way as the cat, and held to it the same way: a mismatch would show as a
/// rectangle in the corner of the menu.
#[test]
fn the_tray_bunny_matches_the_card_surface() {
    const SURFACE: [u8; 3] = [0x1e, 0x16, 0x29];
    assert!(
        THEME.contains("--color-surface: #1e1629;"),
        "the card surface changed colour: remake tray-bunny.jpg on the new value,              then change SURFACE here"
    );

    let mut decoder = jpeg_decoder::Decoder::new(TRAY_BUNNY);
    let pixels = decoder.decode().expect("tray-bunny.jpg decodes");
    let info = decoder.info().expect("decoded, so described");
    assert_eq!(info.pixel_format, jpeg_decoder::PixelFormat::RGB24);
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    let at = |x: usize, y: usize| &pixels[(y * width + x) * 3..(y * width + x) * 3 + 3];
    let edges = (0..height)
        .flat_map(|y| [at(0, y), at(width - 1, y)])
        .chain((0..width).flat_map(|x| [at(x, 0), at(x, height - 1)]));
    for pixel in edges {
        for (got, want) in pixel.iter().zip(SURFACE) {
            assert!(
                got.abs_diff(want) <= 3,
                "edge pixel {pixel:?} is not the card's {SURFACE:?}"
            );
        }
    }

    assert_eq!(
        APP_CSS.matches(TRAY_BUNNY_URL).count(),
        1,
        "app.css names the bunny once"
    );
    assert!(
        !STYLES.contains(TRAY_BUNNY_URL),
        "the bunny was not inlined"
    );
    assert!(
        SOURCE.contains("class: \"tray-card\""),
        "the menu lost its card"
    );
}

/// build.rs has to get bliss.rc into the executable; without it the window
/// quietly falls back to the Dioxus logo and Explorer to the generic
/// application icon. `LoadImageW` resizes whatever frame it finds, so this
/// can only tell that resource 1 is there — which frames it holds is the
/// test above.
#[cfg(windows)]
#[test]
fn the_icon_is_compiled_in() {
    assert!(
        app_icon(None).is_some(),
        "no icon resource 1 in this executable: build.rs did not compile bliss.rc"
    );
}

/// The scene's sky was shifted to the card's colour when the file was made,
/// and app.css names the file so that `STYLES` can inline it.
#[test]
fn the_scene_matches_the_card_surface() {
    const SURFACE: [u8; 3] = [0x1e, 0x16, 0x29];
    assert!(
        THEME.contains("--color-surface: #1e1629;"),
        "the card surface changed colour: remake status-card.jpg with its edges \
         at the new value, then change SURFACE here"
    );

    // The picture itself: its left and top edges have to be that colour, or
    // they show as a rectangle on the card.
    let mut decoder = jpeg_decoder::Decoder::new(SCENE);
    let pixels = decoder.decode().expect("status-card.jpg decodes");
    let info = decoder.info().expect("decoded, so described");
    assert_eq!(info.pixel_format, jpeg_decoder::PixelFormat::RGB24);
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    let at = |x: usize, y: usize| &pixels[(y * width + x) * 3..(y * width + x) * 3 + 3];
    for pixel in (0..height)
        .map(|y| at(0, y))
        .chain((0..width).map(|x| at(x, 0)))
    {
        for (got, want) in pixel.iter().zip(SURFACE) {
            assert!(
                got.abs_diff(want) <= 3,
                "edge pixel {pixel:?} is not the card's {SURFACE:?}"
            );
        }
    }

    assert_eq!(
        APP_CSS.matches(SCENE_URL).count(),
        1,
        "app.css names the scene once"
    );
    assert!(!STYLES.contains(SCENE_URL), "the scene was not inlined");
    // base64 of a JPEG's first three bytes, FF D8 FF.
    assert!(STYLES.contains("url(data:image/jpeg;base64,/9j/"));
    assert!(
        SOURCE.contains("class: \"status-card\""),
        "the status card lost its class"
    );
}

/// The cat at the foot of the rail. Its transparent ground was composited
/// onto the card colour when the file was made, so all four of its edges
/// have to be that colour, or it shows on the rail as a square.
#[test]
fn the_rail_cat_matches_the_card_surface() {
    const SURFACE: [u8; 3] = [0x1e, 0x16, 0x29];
    assert!(
        THEME.contains("--color-surface: #1e1629;"),
        "the card surface changed colour: remake rail-cat.jpg on the new value, \
         then change SURFACE here"
    );

    let mut decoder = jpeg_decoder::Decoder::new(RAIL_CAT);
    let pixels = decoder.decode().expect("rail-cat.jpg decodes");
    let info = decoder.info().expect("decoded, so described");
    assert_eq!(info.pixel_format, jpeg_decoder::PixelFormat::RGB24);
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    let at = |x: usize, y: usize| &pixels[(y * width + x) * 3..(y * width + x) * 3 + 3];
    let edges = (0..height)
        .flat_map(|y| [at(0, y), at(width - 1, y)])
        .chain((0..width).flat_map(|x| [at(x, 0), at(x, height - 1)]));
    for pixel in edges {
        for (got, want) in pixel.iter().zip(SURFACE) {
            assert!(
                got.abs_diff(want) <= 3,
                "edge pixel {pixel:?} is not the card's {SURFACE:?}"
            );
        }
    }

    assert_eq!(
        APP_CSS.matches(RAIL_CAT_URL).count(),
        1,
        "app.css names the cat once"
    );
    assert!(!STYLES.contains(RAIL_CAT_URL), "the cat was not inlined");
    assert!(
        SOURCE.contains("class: \"rail-cat\""),
        "the rail lost its cat"
    );
}

/// The font is inlined like the scene, and its licence stays beside it: the
/// SIL Open Font License asks that the licence travel with the font.
#[test]
fn the_font_is_inlined_and_licensed() {
    assert_eq!(
        THEME.matches(FONT_URL).count(),
        1,
        "theme.css names the font once"
    );
    assert!(!THEME_STYLES.contains(FONT_URL), "the font was not inlined");
    // base64 of a woff2 file's signature, "wOF2".
    assert!(THEME_STYLES.contains("url(data:font/woff2;base64,d09GMg"));
    assert!(THEME.contains("--font-body: \"Comfortaa\""));
    const LICENCE: &str = include_str!("../../assets/OFL-Comfortaa.txt");
    assert!(LICENCE.contains("SIL Open Font License"));
    // And the flags, the same way, for the flag letters alone.
    assert_eq!(
        THEME.matches(FLAGS_URL).count(),
        1,
        "theme.css names the flags once"
    );
    assert!(
        !THEME_STYLES.contains(FLAGS_URL),
        "the flags were not inlined"
    );
    assert!(THEME.contains("unicode-range: U+1F1E6-1F1FF;"));
    // With weights of its own the flags' face is a set apart, and
    // Chromium never loaded it: the user saw «NL» still. One set.
    let weights: Vec<&str> = THEME
        .split("@font-face")
        .skip(1)
        .filter(|face| face.contains("font-family: \"Comfortaa\""))
        .filter_map(|face| face.split("font-weight:").nth(1)?.split(';').next())
        .map(str::trim)
        .collect();
    assert_eq!(
        weights,
        ["300 700", "300 700"],
        "the flags' weights are Comfortaa's"
    );
    assert_eq!(&FLAGS[..4], b"wOF2");
    const FLAG_LICENCE: &str = include_str!("../../assets/OFL-NotoColorEmoji.txt");
    assert!(
        FLAG_LICENCE.contains("SIL Open Font License") && FLAG_LICENCE.contains("Noto Color Emoji")
    );
}

/// A table's text columns are `minmax(0, …fr)`, never a bare `fr`. A bare
/// track is at least as wide as its longest unbreakable word, and every
/// row is a grid of its own: a long host name moved its own row's columns
/// and no other's, and a narrow window lost the table's order.
#[test]
fn table_columns_do_not_grow_with_their_text() {
    for columns in [CONNECTION_COLUMNS, SERVER_COLUMNS] {
        let tracks = columns
            .strip_prefix("grid-template-columns:")
            .and_then(|rest| rest.split(';').next())
            .expect("a grid-template-columns declaration");
        for track in tracks.split(' ') {
            assert!(
                !track.contains("fr") || track.starts_with("minmax(0,"),
                "{track:?} in {columns:?} grows with its longest word"
            );
        }
    }
}

/// A line answering a click in the program is the program's: the tray's
/// menu, the same window in a small shape, does not show it.
#[test]
fn the_trays_menu_shows_no_line_meant_for_the_program() {
    let toast = crate::engine::Toast {
        id: 1,
        text: "TUN не поднялся: адаптеру нужны права администратора".to_owned(),
        bad: true,
    };
    assert_eq!(toast_shown(Some(toast.clone()), true), None);
    assert_eq!(toast_shown(Some(toast.clone()), false), Some(toast));
    // And the App draws the line through it, not past it.
    let app = SOURCE
        .split("fn App()")
        .nth(1)
        .and_then(|rest| rest.split("\nfn ").next())
        .expect("App in ui.rs");
    assert!(
        app.contains("ToastLine { toast: toast_shown("),
        "App draws the line unfiltered"
    );
}

/// The mark at the head of the rail ships inside the binary, in the
/// stylesheet, as the other pictures do.
#[test]
fn the_rail_mark_is_inlined() {
    assert_eq!(
        APP_CSS.matches(MARK_URL).count(),
        1,
        "app.css names the mark once"
    );
    assert!(!STYLES.contains(MARK_URL), "the mark was not inlined");
    // base64 of a PNG's signature, 89 50 4E 47.
    assert!(STYLES.contains("url(data:image/png;base64,iVBORw"));
}

/// The inline radii are literals because the token form does not survive
/// being rewritten (see the note at the top of ui.rs), which means the
/// numbers are written down twice. This is the thing that keeps the second
/// copy honest: change a token and this fails rather than the window
/// quietly drifting away from the design system.
#[test]
fn radius_literals_match_the_design_tokens() {
    for (token, literal) in [
        ("--radius-sm", "4px"),
        ("--radius-md", "12px"),
        // The rule editor's corners, in app.css.
        ("--radius-lg", "14px"),
    ] {
        let declaration = format!("{token}: {literal};");
        assert!(
            THEME.contains(&declaration),
            "theme.css no longer says {declaration:?} — the inline radii in this file \
             still use {literal} and have to be updated with it"
        );
    }

    // And the forms that do not survive must not creep back in, anywhere in
    // this file. The first version of this check stopped at this test
    // module, which left the log pane after it unguarded, and matched exact
    // no-space spellings, so `border-radius: var(` passed. Now whitespace is
    // stripped before matching, the value after each shorthand is inspected
    // up to the next `;` or quote, and the marker is assembled at runtime so
    // this test's own source never matches it.
    // Comment lines are skipped: prose about the rule — this comment
    // included — is not a style and must not trip it.
    let code: String = SOURCE
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    let variable = ["var", "("].concat();
    for shorthand in [
        "border-radius:",
        "background:",
        "border:",
        "border-top:",
        "border-right:",
        "border-bottom:",
        "border-left:",
    ] {
        for (at, _) in code.match_indices(shorthand) {
            let rest = &code[at + shorthand.len()..];
            let value = &rest[..rest.find([';', '"']).unwrap_or(rest.len())];
            assert!(
                !value.contains(&variable),
                "`{shorthand}{value}` puts a variable in a shorthand, which the renderer \
                 destroys when the style is rewritten"
            );
        }
    }
}

/// The rail's look must come from its class alone.
///
/// This bug was reported three times and declared fixed twice. The second
/// "fix" never reached the file — a script aborted before writing and the
/// change was then verified against a replica instead of against this code.
/// So the check is on the source of `NavItem` itself: its inline style may
/// not interpolate anything, because anything interpolated can vary by
/// state, and a state-dependent inline property is restored by the renderer
/// forever.
#[test]
fn the_rail_item_style_does_not_vary_by_state() {
    let body = SOURCE
        .split_once("fn NavItem(")
        .expect("NavItem exists")
        .1
        .split_once("/// Icons follow the label's colour")
        .expect("NavItem is followed by nav_tint")
        .0;
    let style = body
        .split_once("style: \"")
        .expect("NavItem has an inline style")
        .1
        .split_once("\",")
        .expect("the style string ends")
        .0;

    assert!(
        !style.contains('{'),
        "NavItem's inline style interpolates a value: {style:?}"
    );
    for state_look in ["box-shadow", "background", "color:"] {
        assert!(
            !style.contains(state_look),
            "{state_look} belongs in .nav-item.active, not inline: {style:?}"
        );
    }
}

/// Up to the default window nothing is scaled; past it the page grows, in
/// steps, and never so much that a maximised window looks like a poster.
#[test]
fn the_page_grows_with_the_window_only_past_the_default_size() {
    assert_eq!(zoom_for(1040.0, 660.0), 1.0);
    assert_eq!(zoom_for(880.0, 560.0), 1.0);
    assert_eq!(zoom_for(4000.0, 660.0), 1.0, "the smaller ratio decides");
    assert_eq!(zoom_for(0.0, 0.0), 1.0);
    // Maximised on the 2560 by 1440 monitor this was reported from.
    let maximised = zoom_for(2560.0, 1392.0);
    assert!((1.3..=1.6).contains(&maximised), "{maximised}");

    let mut last = 1.0;
    for step in 0..200 {
        let step = f64::from(step);
        let zoom = zoom_for(1040.0 + 20.0 * step, 660.0 + 13.0 * step);
        assert!(zoom >= last, "never smaller in a larger window");
        assert!(
            ((zoom * 20.0).round() - zoom * 20.0).abs() < 1e-9,
            "in steps of 5%: {zoom}"
        );
        last = zoom;
    }
    assert!(last <= 1.6, "{last}");
}

/// Clickable things take their pointer from app.css, and an inline cursor
/// outranks any class: a `cursor:default` left inline on the action cards
/// is why hovering them changed nothing. The window's own chrome — the
/// drag strip, the head of the rail, the three buttons — takes its arrow
/// from app.css too, since the title bar went, so nothing sets one inline.
#[test]
fn no_cursor_is_set_inline() {
    let marker = ["cursor", ":"].concat();
    let inline: Vec<&str> = SOURCE
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| line.contains(&marker))
        .collect();
    assert!(inline.is_empty(), "{inline:#?}");
}

/// A digit's box is as wide as the widest digit this font draws, and the
/// numbers that change under the eye go through `Ticking`.
///
/// Comfortaa has no `tnum`, so every `font-variant-numeric:tabular-nums`
/// in this file is decoration; the box is what actually holds the line
/// still. Narrow the box and the clock starts walking again.
#[test]
fn the_numbers_that_tick_stand_still() {
    assert!(
        APP_CSS.contains(&format!(
            ".figure {{ display: inline-block; width: {FIGURE_EM}em"
        )),
        "the box in app.css no longer matches the widest digit measured in ui.rs"
    );

    // The clock and the metrics are the two that change twice a second.
    let card = SOURCE
        .split_once("fn StatusCards(")
        .expect("StatusCards exists")
        .1
        .split_once("fn AddServerCard(")
        .expect("AddServerCard follows it")
        .0;
    assert!(
        card.contains("Ticking { text: frame.uptime.clone() }"),
        "the clock is back to plain text and will walk its line again"
    );
    let row = SOURCE
        .split_once("fn StatRow(")
        .expect("StatRow exists")
        .1
        .split_once("fn Ticking(")
        .expect("Ticking follows it")
        .0;
    assert!(row.contains("Ticking { text: value }"), "{row}");
}

/// The switch under the ring keeps its look in classes. An inline
/// property present in one state and absent in another is restored by
/// Dioxus and then stays forever — the bug that made the rail's highlight
/// stick to every item ever clicked, reported three times.
#[test]
fn the_tun_switch_style_does_not_vary_by_state() {
    let body = SOURCE
        .split_once("fn TunSwitch(")
        .expect("TunSwitch exists")
        .1
        .split_once("/// What the connection screen shows before there is a server")
        .expect("TunSwitch is followed by AddServerCard")
        .0;
    let style = body
        .split_once("style: \"")
        .expect("TunSwitch has an inline style")
        .1
        .split_once("\",")
        .expect("the style string ends")
        .0;

    assert!(
        !style.contains('{'),
        "the switch's inline style interpolates a value: {style:?}"
    );
    for state_look in ["transform", "box-shadow", "background", "color:"] {
        assert!(
            !style.contains(state_look),
            "{state_look} belongs in .tun-switch.on, not inline: {style:?}"
        );
    }
}

/// The knob lands exactly on the other half. Its travel is not a number
/// anyone can see is right: it is the pill's width less its padding,
/// halved, and a pill made wider without moving it would leave the knob
/// short of the icon it is supposed to sit under.
#[test]
fn the_switch_knob_travels_exactly_one_half() {
    let number = |after: &str, within: &str| -> f64 {
        let tail = APP_CSS
            .split_once(within)
            .unwrap_or_else(|| panic!("app.css has {within}"))
            .1;
        let value = tail
            .split_once(after)
            .unwrap_or_else(|| panic!("{within} sets {after}"))
            .1;
        value
            .trim_start()
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()
            .expect("a number")
            .parse()
            .expect("a number")
    };

    let width = number("width:", ".tun-switch {");
    let padding = number("padding:", ".tun-switch {");
    let knob = number("width:", ".tun-knob {");
    let travel = number("translateX(", ".tun-switch.on .tun-knob {");

    assert_eq!(knob, (width - 2.0 * padding) / 2.0, "the knob is one half");
    assert_eq!(travel, knob, "and it moves by exactly its own width");
}

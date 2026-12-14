// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! QA gallery for isonomic-ui.
//!
//! Shows one story of the component gallery (`crates/gallery`) in a bare
//! window: no sidebar, no title bar, only the story. The story registry is the
//! gallery's own, so every story it lists can be tested here without editing
//! anything in this crate. Light/dark and the window size are set from the
//! command line or by the QA runner over stdin.
//!
//! Command line:
//!   qa-gallery [--story <name>] [--theme light|dark] [--width <px>] [--height <px>] [--list]
//!
//! `--story` takes a story's name as the gallery lists it (case does not
//! matter). `--story parity/<name>` shows a parity fixture instead: one of our
//! components with exactly the sample data of the reference it is checked
//! against (see `parity/`). `--story __empty__` shows an empty window, which the runner times
//! redraws against. `--list` prints every story name in gallery order, one per
//! line as `story<TAB>name<TAB>file`, where file is the story's file under the
//! gallery's `src/stories/` (empty when unknown), and exits.
//!
//! Stdin commands (one per line), used by the QA runner:
//!   theme light|dark      switch theme
//!   size <w> <h>          resize the window
//!   a11y <path>           write the last accessibility tree as JSON to <path>
//!   focus <path>          write the focused element's debug name to <path>
//!   ping <path>           write "ok" to <path> after the next frame
//!   tabstart              move focus to the first tab stop, as an app's initial focus would
//!   blur                  drop focus, so the next tabstart starts from the top
//!   frames <path> <n>     redraw n frames back to back and write each frame's time (ms) as JSON
//!   move <x> <y>          move the pointer to window point (x, y), in logical pixels
//!   down <x> <y> [n]      press the left button there; n is the click count (default 1)
//!   up <x> <y> [n]        release the left button there
//!   click <x> <y> [n]     press and release there
//!   drag <x> <y>          move there with the left button held
//!   scroll <x> <y> <dx> <dy>  scroll by (dx, dy) pixels at (x, y)
//!   key <keystroke>       press and release one keystroke, as `tab`, `shift-tab`, `cmd-a`, `enter`
//!   type <text>           type the rest of the line, one character at a time
//!   window <path>         write the window's screen bounds, content size and scale factor as JSON
//!   quit                  exit
//!
//! The input commands go through the window's own event dispatch, so the same
//! script drives the story the same way on every platform, without the
//! operating system's accessibility or input permissions.
//!
//! Built with the `automation` feature, the window also answers the
//! automation port when `ISONOMIC_UI_AUTOMATION_SOCKET` names a socket: the
//! same actions addressed by element instead of by window point.

use std::{
    io::BufRead as _,
    sync::mpsc::{Receiver, channel},
    time::{Duration, Instant},
};

mod parity;

use isonomic_ui::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    OperatingSystem, ParentElement as _, PlatformInput, Render, ScrollDelta, ScrollEvent,
    Styled as _, Window, WindowBounds, WindowOptions,
    assets::AllAssets,
    component::{ActiveTheme as _, Theme, ThemeMode},
    div, point, px, size,
};
use isonomic_ui_gallery::Gallery;

/// The story name that shows an empty window.
const EMPTY: &str = "__empty__";

#[derive(Clone, Debug)]
struct Args {
    story: Option<String>,
    dark: bool,
    width: f32,
    height: f32,
    list: bool,
}

fn parse_args() -> Option<Args> {
    let mut args = Args {
        story: None,
        dark: false,
        width: 960.,
        height: 900.,
        list: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--story" => args.story = it.next(),
            "--theme" => args.dark = it.next().as_deref() == Some("dark"),
            "--width" => args.width = it.next().and_then(|v| v.parse().ok()).unwrap_or(960.),
            "--height" => args.height = it.next().and_then(|v| v.parse().ok()).unwrap_or(900.),
            "--list" => args.list = true,
            "--help" | "-h" => {
                println!(
                    "qa-gallery [--story <name>] [--theme light|dark] [--width <px>] [--height <px>] [--list]"
                );
                return None;
            }
            other => eprintln!("qa-gallery: ignoring unknown argument {other}"),
        }
    }
    Some(args)
}

/// The window's content: the gallery showing one story, or nothing.
struct Stage {
    gallery: Option<Entity<Gallery>>,
    fixture: Option<AnyView>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .children(self.gallery.clone())
            .children(self.fixture.clone().map(|view| {
                // The reference page pads its stage by 24 px.
                div().size_full().p(px(24.)).child(view)
            }))
    }
}

fn set_dark(dark: bool, window: &mut Window, cx: &mut App) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, Some(window), cx);
    window.refresh();
}

enum Command {
    Theme(bool),
    Size(f32, f32),
    A11y(String),
    Focus(String),
    Ping(String),
    Frames(String, usize),
    TabStart,
    Blur,
    Move(f32, f32),
    Down(f32, f32, usize),
    Up(f32, f32, usize),
    Click(f32, f32, usize),
    Drag(f32, f32),
    Scroll(f32, f32, f32, f32),
    Key(String),
    Type(String),
    WindowInfo(String),
    Quit,
}

fn point_args<'a>(parts: &mut impl Iterator<Item = &'a str>) -> Option<(f32, f32)> {
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn parse_command(line: &str) -> Option<Command> {
    let mut parts = line.split_whitespace();
    match parts.next()? {
        "theme" => Some(Command::Theme(parts.next() == Some("dark"))),
        "size" => {
            let w = parts.next()?.parse().ok()?;
            let h = parts.next()?.parse().ok()?;
            Some(Command::Size(w, h))
        }
        "a11y" => Some(Command::A11y(parts.next()?.to_string())),
        "focus" => Some(Command::Focus(parts.next()?.to_string())),
        "ping" => Some(Command::Ping(parts.next()?.to_string())),
        "frames" => {
            let path = parts.next()?.to_string();
            let n = parts.next().and_then(|n| n.parse().ok()).unwrap_or(120);
            Some(Command::Frames(path, n))
        }
        "tabstart" => Some(Command::TabStart),
        "blur" => Some(Command::Blur),
        "move" => point_args(&mut parts).map(|(x, y)| Command::Move(x, y)),
        "down" | "up" | "click" => {
            let verb = line.split_whitespace().next()?;
            let (x, y) = point_args(&mut parts)?;
            let n = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
            Some(match verb {
                "down" => Command::Down(x, y, n),
                "up" => Command::Up(x, y, n),
                _ => Command::Click(x, y, n),
            })
        }
        "drag" => point_args(&mut parts).map(|(x, y)| Command::Drag(x, y)),
        "scroll" => {
            let (x, y) = point_args(&mut parts)?;
            let (dx, dy) = point_args(&mut parts)?;
            Some(Command::Scroll(x, y, dx, dy))
        }
        "key" => Some(Command::Key(parts.next()?.to_string())),
        "type" => Some(Command::Type(
            line.trim_start()
                .strip_prefix("type")?
                .strip_prefix(' ')?
                .to_string(),
        )),
        "window" => Some(Command::WindowInfo(parts.next()?.to_string())),
        "quit" => Some(Command::Quit),
        _ => None,
    }
}

/// Redraw `left` more frames back to back, timing each one, then write the times.
fn record_frames(
    window: &mut Window,
    left: usize,
    last: Instant,
    mut times: Vec<f64>,
    path: String,
) {
    window.refresh();
    window.on_next_frame(move |window, _| {
        let now = Instant::now();
        times.push(now.duration_since(last).as_secs_f64() * 1000.);
        if left <= 1 {
            let json = format!(
                "[{}]",
                times
                    .iter()
                    .map(|t| format!("{t:.3}"))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            let _ = std::fs::write(&path, json);
        } else {
            record_frames(window, left - 1, now, times, path);
        }
    });
}

fn mouse(window: &mut Window, cx: &mut App, event: PlatformInput) {
    window.dispatch_event(event, cx);
    window.refresh();
}

fn button(down: bool, x: f32, y: f32, clicks: usize, window: &mut Window, cx: &mut App) {
    let position = point(px(x), px(y));
    let event = if down {
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count: clicks,
            ..Default::default()
        })
    } else {
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: clicks,
            ..Default::default()
        })
    };
    mouse(window, cx, event);
}

fn press(keystroke: Keystroke, window: &mut Window, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::KeyDown(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        }),
        cx,
    );
    window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
    window.refresh();
}

fn host_os() -> OperatingSystem {
    if cfg!(target_os = "macos") {
        OperatingSystem::Mac
    } else if cfg!(target_os = "windows") {
        OperatingSystem::Windows
    } else {
        OperatingSystem::Linux
    }
}

fn window_info(window: &Window) -> String {
    let b = window.bounds();
    let v = window.viewport_size();
    format!(
        "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"content_w\":{},\"content_h\":{},\"scale\":{}}}",
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
        f32::from(v.width),
        f32::from(v.height),
        window.scale_factor()
    )
}

fn spawn_stdin() -> Receiver<Command> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines().map_while(Result::ok) {
            match parse_command(&line) {
                Some(cmd) => {
                    if tx.send(cmd).is_err() {
                        break;
                    }
                }
                None => eprintln!("qa-gallery: unknown command {line:?}"),
            }
        }
    });
    rx
}

fn main() {
    let Some(args) = parse_args() else {
        return;
    };
    if std::env::var_os("RUST_LOG").is_none() {
        // Safety: set before any other thread starts.
        unsafe { std::env::set_var("RUST_LOG", "warn") };
    }

    let app = isonomic_ui::application().with_assets(AllAssets);
    // A QA run neither reads nor changes the settings of the user's own Playground.
    isonomic_ui_gallery::keep_no_settings();
    app.run(move |cx: &mut App| {
        isonomic_ui_gallery::init(cx);
        let bounds = Bounds::centered(None, size(px(args.width), px(args.height)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let empty = args.story.as_deref() == Some(EMPTY);
        // The gallery opens on its first story when the name is not one of its own.
        let story = args.story.clone().unwrap_or_default();
        let (window, stage) = isonomic_ui::open_window(options, cx, |window, cx| {
            set_dark(args.dark, window, cx);
            let fixture = story
                .strip_prefix(parity::PREFIX)
                .and_then(|name| parity::open(name, window, cx));
            if story.starts_with(parity::PREFIX) && fixture.is_none() {
                eprintln!("qa-gallery: no parity fixture named {story}");
                std::process::exit(3);
            }
            let gallery =
                (!empty && fixture.is_none()).then(|| Gallery::embedded_view(&story, window, cx));
            cx.new(|_| Stage { gallery, fixture })
        })
        .expect("open window");

        if let Some(gallery) = stage.read(cx).gallery.clone() {
            if args.list {
                use std::io::Write as _;
                let mut out = std::io::stdout().lock();
                for (name, file) in gallery.read(cx).story_files(cx) {
                    // The marker tells names apart from log lines on the same
                    // stream; the file, when known, tells stories apart.
                    let _ = writeln!(out, "story\t{name}\t{}", file.unwrap_or_default());
                }
                for name in parity::NAMES {
                    let _ = writeln!(out, "story\t{}{name}", parity::PREFIX);
                }
                let _ = out.flush();
                std::process::exit(0);
            }
            // `--list` leaves the duplicate-set pages out, since the runs
            // already cover their members; `--story` still opens one.
            let pages = gallery.read(cx).page_names(cx);
            if args.story.is_some() && !pages.iter().any(|name| name.eq_ignore_ascii_case(&story)) {
                eprintln!("qa-gallery: no story named {story}");
                std::process::exit(3);
            }
        }
        cx.activate(true);

        #[cfg(feature = "automation")]
        if let Some(options) = isonomic_ui::automation::AutomationOptions::from_env() {
            match isonomic_ui::automation::Automation::start(window, options, cx) {
                // The port answers for as long as the process runs.
                Ok(port) => std::mem::forget(port),
                Err(error) => {
                    eprintln!("qa-gallery: the automation port did not start: {error}");
                    std::process::exit(3);
                }
            }
        }

        let rx = spawn_stdin();
        let dark = args.dark;
        cx.spawn(async move |cx| {
            // The gallery restores its last theme in the background when it
            // starts; apply the requested one again once that has landed.
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = window.update(cx, |_, window, cx| set_dark(dark, window, cx));
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
                while let Ok(cmd) = rx.try_recv() {
                    let quit = matches!(cmd, Command::Quit);
                    let _ = window.update(cx, |_, window, cx| match cmd {
                        Command::Theme(dark) => set_dark(dark, window, cx),
                        Command::Size(w, h) => window.resize(size(px(w), px(h))),
                        Command::A11y(path) => {
                            let json = window
                                .debug_a11y_tree_json()
                                .unwrap_or_else(|| "null".into());
                            let _ = std::fs::write(path, json);
                        }
                        Command::Focus(path) => {
                            let focused = window
                                .focused(cx)
                                .map(|f| format!("{f:?}"))
                                .unwrap_or_else(|| "none".into());
                            let _ = std::fs::write(path, focused);
                        }
                        Command::Ping(path) => {
                            window.refresh();
                            window.on_next_frame(move |_, _| {
                                let _ = std::fs::write(&path, "ok");
                            });
                        }
                        Command::Frames(path, n) => {
                            record_frames(window, n.max(1), Instant::now(), Vec::new(), path)
                        }
                        Command::TabStart => window.focus_next(cx),
                        Command::Blur => window.blur(cx),
                        Command::Move(x, y) => mouse(
                            window,
                            cx,
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: point(px(x), px(y)),
                                ..Default::default()
                            }),
                        ),
                        Command::Down(x, y, n) => button(true, x, y, n, window, cx),
                        Command::Up(x, y, n) => button(false, x, y, n, window, cx),
                        Command::Click(x, y, n) => {
                            mouse(
                                window,
                                cx,
                                PlatformInput::MouseMove(MouseMoveEvent {
                                    position: point(px(x), px(y)),
                                    ..Default::default()
                                }),
                            );
                            button(true, x, y, n, window, cx);
                            button(false, x, y, n, window, cx);
                        }
                        Command::Drag(x, y) => mouse(
                            window,
                            cx,
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: point(px(x), px(y)),
                                pressed_button: Some(MouseButton::Left),
                                ..Default::default()
                            }),
                        ),
                        Command::Scroll(x, y, dx, dy) => mouse(
                            window,
                            cx,
                            PlatformInput::Scroll(ScrollEvent {
                                position: point(px(x), px(y)),
                                delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                                ..Default::default()
                            }),
                        ),
                        Command::Key(source) => {
                            match Keystroke::parse_with_os(&source, host_os()) {
                                Ok(keystroke) => press(keystroke, window, cx),
                                Err(err) => {
                                    eprintln!("qa-gallery: bad keystroke {source:?}: {err}")
                                }
                            }
                        }
                        Command::Type(text) => {
                            for ch in text.chars() {
                                let key = ch.to_string();
                                let keystroke = Keystroke {
                                    modifiers: Modifiers {
                                        shift: ch.is_uppercase(),
                                        ..Default::default()
                                    },
                                    key: if ch == ' ' {
                                        "space".into()
                                    } else {
                                        key.to_lowercase()
                                    },
                                    key_char: Some(key),
                                };
                                press(keystroke, window, cx);
                            }
                        }
                        Command::WindowInfo(path) => {
                            let _ = std::fs::write(path, window_info(window));
                        }
                        Command::Quit => cx.quit(),
                    });
                    if quit {
                        return;
                    }
                }
            }
        })
        .detach();
    });
}

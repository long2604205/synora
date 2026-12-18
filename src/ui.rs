const BASE: u32 = 0x26282c;
const PANEL: u32 = 0x191a1c;
const LINE: u32 = 0x303135;
const OVER: u32 = 0x34363b;
const FG: u32 = 0xd1d3d9;
const SUB: u32 = 0x9da2ad;
const BLUE: u32 = 0x80adff;
const TEAL: u32 = 0x68c8bf;
const GREEN: u32 = 0x77ce99;
const GOLD: u32 = 0xe9b86a;
const VIOLET: u32 = 0xb5a0f9;
const RED: u32 = 0xf38b87;
const SEL: u32 = 0x2a4371;
const MENUS: [&str; 6] = ["File", "View", "Session", "Terminal", "Window", "Help"];
fn group(label: &'static str) -> Div {
    row()
        .h(px(26.))
        .flex_shrink_0()
        .px(px(9.))
        .gap(px(8.))
        .child(txt(label, 11., SUB).font_weight(FontWeight::MEDIUM))
        .child(div().h(px(1.)).bg(paint(LINE)).flex_1())
}
fn brand(n: f32) -> Div {
    row().size(px(n)).justify_center().child(
        canvas(
            |_, _, _| crate::preview::picture(
                include_bytes!("../assets/synora.png"),
                false,
                false,
            )
            .ok(),
            |bounds, picture, window, _| {
                if let Some(picture) = picture {
                    let _ = window.paint_image(
                        bounds,
                        Corners::default(),
                        picture.pixels,
                        0,
                        false,
                    );
                }
            },
        )
        .size(px(n))
        .flex_shrink_0(),
    )
}
fn row() -> Div {
    div().flex().flex_row().items_center()
}
fn col() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
fn fill_space() -> Div {
    div().flex_1().min_w_0()
}
fn island() -> Div {
    col().bg(paint(PANEL)).rounded(px(9.)).overflow_hidden()
}
fn bar() -> Div {
    row().h(px(34.)).flex_shrink_0().gap(px(5.)).px(px(10.))
}
fn sep() -> Div {
    div()
        .w(px(1.))
        .h(px(16.))
        .mx(px(5.))
        .bg(paint(0x42444b))
        .flex_shrink_0()
}
fn txt(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(scaled(size)))
        .text_color(paint(color))
        .whitespace_nowrap()
        .truncate()
        .child(s.into())
}
fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    format!(
        "{}…{}",
        s.chars().take(4).collect::<String>(),
        s.chars()
            .rev()
            .take(n - 5)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>()
    )
}
fn dot(c: u32) -> Div {
    div()
        .size(px(7.))
        .rounded_full()
        .flex_shrink_0()
        .bg(paint(c))
}
fn action(id: impl Into<SharedString>, op: Op, cx: &C) -> Stateful<Div> {
    let weak = cx.weak_entity();
    row()
        .id(id.into())
        .cursor_pointer()
        .rounded(px(5.))
        .gap(px(6.))
        .flex_shrink_0()
        .hover(|s| s.bg(paint(OVER)))
        .active(|s| s.bg(paint(0x444851)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            let _ = weak.update(cx, |s, cx| s.act(op.clone(), w, cx));
        })
}
fn btn(
    id: impl Into<SharedString>,
    icon: &'static str,
    c: u32,
    tip: &'static str,
    op: Op,
    cx: &C,
) -> Stateful<Div> {
    action(id, op, cx)
        .size(px(24.))
        .justify_center()
        .child(ic(icon, c, 15.))
        .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
}
fn command(id: &'static str, label: &'static str, op: Op, primary: bool, cx: &C) -> Stateful<Div> {
    action(id, op, cx)
        .px(px(15.))
        .min_w(px(77.))
        .h(px(29.))
        .border_1()
        .border_color(paint(if primary { 0x487ad6 } else { 0x50535a }))
        .justify_center()
        .text_size(px(scaled(13.)))
        .font_weight(FontWeight::MEDIUM)
        .bg(paint(if primary { 0x356ac6 } else { 0x303237 }))
        .text_color(paint(if primary { 0xffffff } else { FG }))
        .child(label)
}
fn kind(k: Kind) -> (&'static str, u32) {
    match k {
        Kind::Ssh => ("server", TEAL),
        Kind::Wsl => ("wsl", GOLD),
        Kind::Local => ("windows", BLUE),
    }
}
fn file_ic(n: &str) -> (&'static str, u32) {
    match n
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "ico" | "svg" => {
            ("picture", VIOLET)
        }
        "wav" | "m4a" | "mp3" | "ogg" | "flac" | "mp4" | "mov" | "webm" | "avi" | "mkv" => {
            ("play", TEAL)
        }
        "zip" | "jar" | "war" | "gz" | "rar" | "tar" | "7z" => ("archive", GOLD),
        "pdf" | "pptx" => ("file", RED),
        "docx" | "doc" => ("file", BLUE),
        "xls" | "xlsx" | "csv" => ("file", GREEN),
        "rs" | "html" | "xml" | "toml" => ("code", 0xe8946a),
        "js" | "json" | "yml" | "yaml" => ("code", GOLD),
        "ts" | "tsx" | "py" | "go" | "md" => ("code", BLUE),
        "css" | "php" | "sql" => ("code", VIOLET),
        "sh" | "bash" | "ps1" => ("terminal", GREEN),
        "vue" | "jsx" => ("code", TEAL),
        _ => ("file", 0xa1b4cc),
    }
}
fn metric(icon: &'static str, c: u32, label: String) -> Div {
    row()
        .flex_shrink_0()
        .gap(px(5.))
        .child(ic(icon, c, 14.))
        .child(txt(label, 11.5, 0xc3c7d0))
}
fn badge(k: Kind) -> Div {
    let (i, c) = kind(k);
    row()
        .size(px(19.))
        .flex_shrink_0()
        .rounded(px(6.))
        .justify_center()
        .bg(rgba((c << 8) | 29))
        .child(ic(i, c, 14.))
}
impl Desk {
    fn title(&self, w: &W, cx: &C) -> Div {
        use gpui::synora_frame::{CONTROL, HEIGHT, LOGO, MENU};
        let drag = row().flex_1().h_full().on_mouse_down(
            MouseButton::Left,
            cx.listener(|s, e: &MouseDownEvent, w, cx| {
                s.menu = None;
                cx.notify();
                if !cfg!(windows) {
                    if e.click_count == 2 {
                        w.zoom_window()
                    } else {
                        w.start_window_move()
                    }
                }
            }),
        );
        let mut top = row().h(px(HEIGHT)).w_full().flex_shrink_0().child(
            row()
                .w(px(LOGO))
                .justify_center()
                .flex_shrink_0()
                .child(brand(17.)),
        );
        for (i, label) in MENUS.iter().enumerate() {
            top = top.child(
                action(format!("menu{i}"), Op::Menu(i), cx)
                    .w(px(MENU[i]))
                    .h(px(24.))
                    .justify_center()
                    .when(self.menu == Some(i), |s| s.bg(paint(0x40434a)))
                    .on_mouse_move(cx.listener(move |s, _, _, cx| {
                        if s.menu.is_some_and(|m| m < 6 && m != i) {
                            s.menu = Some(i);
                            s.menu_item = None;
                            cx.notify()
                        }
                    }))
                    .child(txt(*label, 12., 0xc3c5cb)),
            );
        }
        top = top.child(drag);
        let max = if w.is_maximized() {
            "window-restore"
        } else {
            "window-maximize"
        };
        for (i, (ico, op)) in [
            ("window-minimize", Op::Minimize),
            (max, Op::Maximize),
            ("window-close", Op::Quit),
        ]
        .into_iter()
        .enumerate()
        {
            top = top.child(
                row()
                    .id(("caption", i))
                    .w(px(CONTROL))
                    .h_full()
                    .flex_shrink_0()
                    .justify_center()
                    .hover(move |s| s.bg(paint(if i == 2 { 0xc42b34 } else { 0x40434a })))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        cx.stop_propagation();
                        s.act(op.clone(), w, cx)
                    }))
                    .child(ic(ico, 0xddDFE4, 14.)),
            );
        }
        top
    }
    fn toolbar(&self, cx: &C) -> Div {
        let current = self.tabs.get(self.active);
        let mut tools = row().h(px(35.)).px(px(10.)).gap(px(5.)).flex_shrink_0();
        if let Some(t) = current {
            tools = tools
                .child(
                    action("current", Op::Menu(6), cx)
                        .on_mouse_down(MouseButton::Right, {
                            let p = t.p.clone();
                            cx.listener(move |s, e, _, cx| s.session_popup(e, Some(p.clone()), cx))
                        })
                        .h(px(26.))
                        .px(px(5.))
                        .max_w(px(230.))
                        .child(badge(t.p.kind))
                        .child(txt(t.p.name.clone(), 12.5, FG))
                        .child(ic("chevron-down", BLUE, 12.)),
                )
                .child(sep())
                .child(ic(
                    if t.p.kind == Kind::Ssh {
                        "lock"
                    } else {
                        "monitor"
                    },
                    if t.online { TEAL } else { SUB },
                    14.,
                ))
                .child(txt(shorten(&t.p.detail(), 46), 12., 0xc3c5cb).max_w(px(305.)))
                .child(btn(
                    "focus-term",
                    "terminal",
                    TEAL,
                    "Show terminal",
                    Op::Terminal,
                    cx,
                ))
                .child(btn(
                    "stop",
                    "stop",
                    RED,
                    "Close session",
                    Op::Close(self.active),
                    cx,
                ));
        } else {
            tools = tools.child(
                action("workspace", Op::Sessions, cx)
                    .h(px(26.))
                    .px(px(4.))
                    .child(brand(18.))
                    .child(txt("Synora", 12.5, FG).font_weight(FontWeight::MEDIUM)),
            );
        }
        tools
            .child(sep())
            .child(
                action("add-ssh", Op::Profile, cx)
                    .h(px(25.))
                    .px(px(5.))
                    .child(ic("plus", GREEN, 15.))
                    .child(txt("New SSH session", 12., FG)),
            )
            .child(fill_space())
            .child(btn(
                "pref",
                "settings",
                SUB,
                "Settings   Ctrl+Alt+S",
                Op::Settings,
                cx,
            ))
            .child(btn(
                "shortcuts",
                "help",
                GOLD,
                "Keyboard shortcuts   F1",
                Op::Shortcuts,
                cx,
            ))
    }
    fn rail(&self, cx: &C) -> Div {
        let item = |name, icon, c, tip, o, on| {
            btn(name, icon, c, tip, o, cx)
                .size(px(25.))
                .when(on, |s| s.bg(paint(0x41454c)))
        };
        col()
            .w(px(34.))
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .py(px(3.))
            .child(item(
                "sessions",
                "server",
                TEAL,
                "Sessions",
                Op::ToggleTop,
                self.side && self.top,
            ))
            .child(item(
                "files",
                "folder",
                0x9cc2f2,
                "Files",
                Op::ToggleFiles,
                self.side && self.files,
            ))
            .child(fill_space())
            .child(item(
                "layout",
                "panel",
                SUB,
                "Toggle sidebar   Ctrl+Shift+E",
                Op::ToggleSide,
                false,
            ))
    }
    fn session_row(&self, p: Profile, index: Option<usize>, cx: &C) -> Stateful<Div> {
        let selected = self.chosen.as_ref() == Some(&p);
        let active = self.tabs.iter().find(|t| t.p == p && !t.ended);
        let single = p.kind != Kind::Ssh;
        let (icon, color) = kind(p.kind);
        let action_profile = p.clone();
        let key = format!("{:?}-{}-{:?}", p.kind, p.name, index);
        let mut item = row()
            .id(SharedString::from(key))
            .on_mouse_down(MouseButton::Right, {
                let target = p.clone();
                cx.listener(move |s, e, _, cx| s.session_popup(e, Some(target.clone()), cx))
            })
            .w_full()
            .h(px(if single { 29. } else { 42. }))
            .px(px(8.))
            .gap(px(8.))
            .rounded(px(5.))
            .flex_shrink_0()
            .when(selected, |s| s.bg(paint(SEL)))
            .when(!selected, |s| s.hover(|s| s.bg(paint(0x2e3035))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.act(Op::Pick(action_profile.clone(), e.click_count), w, cx)
                }),
            )
            .child(ic(icon, color, 17.))
            .child(
                col()
                    .flex_1()
                    .justify_center()
                    .child(txt(p.name.clone(), 12.5, FG))
                    .when(!single, |s| {
                        s.child(txt(p.detail(), 11., if selected { 0xb5c9ed } else { SUB }))
                    }),
            );
        if let Some(t) = active {
            item = item.child(dot(if t.online { GREEN } else { GOLD }))
        }
        if let Some(i) = index {
            item = item.child(
                btn(
                    format!("edit{i}"),
                    "edit",
                    SUB,
                    "Edit SSH session",
                    Op::Edit(i),
                    cx,
                )
                .size(px(21.)),
            )
        }
        item
    }
    fn sessions(&self, cx: &C) -> Div {
        let mut list = col()
            .id("profiles")
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, e, _, cx| s.session_popup(e, None, cx)),
            )
            .overflow_y_scroll()
            .px(px(5.))
            .pb(px(5.))
            .flex_1()
            .child(self.session_row(Profile::new(Kind::Local), None, cx));
        if self.scanning || !self.distros.is_empty() {
            list = list.child(group(if self.scanning {
                "Detecting distributions…"
            } else {
                "WSL distributions"
            }));
            for name in &self.distros {
                list = list.child(self.session_row(Profile::wsl(name), None, cx));
            }
        }
        let ssh = self
            .config
            .profiles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.kind == Kind::Ssh)
            .collect::<Vec<_>>();
        list = list.child(group("SSH"));
        if ssh.is_empty() {
            list = list.child(
                action("save-ssh", Op::Profile, cx)
                    .h(px(28.))
                    .px(px(9.))
                    .child(ic("plus", BLUE, 14.))
                    .child(txt("Add SSH session…", 12., BLUE)),
            );
        }
        for (i, p) in ssh {
            list = list.child(self.session_row(p.clone(), Some(i), cx));
        }
        island()
            .when(self.files, |s| s.h(relative(self.sessions_ratio)))
            .when(!self.files, |s| s.flex_1())
            .child(
                bar()
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|s, e, _, cx| s.session_popup(e, None, cx)),
                    )
                    .child(txt("Sessions", 12.5, FG).font_weight(FontWeight::MEDIUM))
                    .child(fill_space())
                    .child(btn("add", "plus", SUB, "New SSH session", Op::Profile, cx))
                    .child(btn(
                        "scan",
                        "refresh",
                        if self.scanning { TEAL } else { SUB },
                        "Refresh WSL distributions   F5",
                        Op::Scan,
                        cx,
                    ))
                    .child(btn(
                        "hide-sessions",
                        "minus",
                        SUB,
                        "Hide sessions",
                        Op::ToggleTop,
                        cx,
                    )),
            )
            .child(list)
    }
    fn welcome(&self, cx: &C) -> Div {
        let hint = |id: &'static str, title: &'static str, keys: &'static str, op: Op| {
            action(id, op, cx)
                .w(px(308.))
                .h(px(31.))
                .px(px(10.))
                .child(txt(title, 13., 0xaaaeb6))
                .child(fill_space())
                .child(txt(keys, 12., 0x82868f))
        };
        island()
            .relative()
            .child(self.wall(2))
            .flex_1()
            .justify_center()
            .items_center()
            .pb(px(48.))
            .child(
                col()
                    .items_center()
                    .gap(px(3.))
                    .child(
                        row()
                            .gap(px(10.))
                            .mb(px(15.))
                            .child(ic("terminal", 0x606671, 31.))
                            .child(
                                txt("Synora", 23., 0x797f89)
                                    .line_height(px(32.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                    )
                    .child(hint(
                        "empty-open",
                        "Open a session",
                        "Double-click a row",
                        Op::Sessions,
                    ))
                    .child(hint(
                        "empty-add",
                        "New SSH session",
                        "Ctrl + Shift + N",
                        Op::Profile,
                    ))
                    .child(hint(
                        "empty-wsl",
                        "Refresh WSL distributions",
                        "F5",
                        Op::Scan,
                    ))
                    .child(hint(
                        "empty-tools",
                        "Toggle sidebar",
                        "Ctrl + Shift + E",
                        Op::ToggleSide,
                    )),
            )
    }
    fn tree(&self, cx: &C) -> Div {
        if self.tabs.is_empty() {
            return island()
                .flex_1()
                .child(
                    bar()
                        .child(txt("Files", 12.5, FG).font_weight(FontWeight::MEDIUM))
                        .child(fill_space())
                        .child(btn(
                            "hide-files",
                            "minus",
                            SUB,
                            "Hide files",
                            Op::ToggleFiles,
                            cx,
                        )),
                )
                .child(
                    col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(px(9.))
                        .pb(px(24.))
                        .child(ic("folder", 0x555a64, 26.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(paint(0x838790))
                                .child("No active session"),
                        ),
                );
        }
        let t = self.tab();
        let nodes = t.flat(self.config.hidden);
        let count = nodes.len();
        let selected = t.selected.clone();
        let list = uniform_list(
            SharedString::from(format!("tree{}-{}", t.id, t.root)),
            count,
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|idx| {
                        let (depth, n, open) = &nodes[idx];
                        let (i, c) = if n.dir {
                            (if *open { "folder-open" } else { "folder" }, 0xadb8cc)
                        } else {
                            file_ic(&n.name)
                        };
                        let target = n.clone();
                        action(format!("node{idx}"), Op::Choose(n.clone()), cx)
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |s, e, _, cx| {
                                    s.file_popup(e, Some(target.clone()), cx)
                                }),
                            )
                            .h(px(23.))
                            .w_full()
                            .pl(px(7. + *depth as f32 * 15.))
                            .pr(px(6.))
                            .gap(px(5.))
                            .when(selected == n.path, |s| s.bg(paint(SEL)))
                            .child(if n.dir {
                                ic(
                                    if *open {
                                        "chevron-down"
                                    } else {
                                        "chevron-right"
                                    },
                                    SUB,
                                    11.,
                                )
                                .into_any_element()
                            } else {
                                div().w(px(11.)).into_any_element()
                            })
                            .child(ic(i, c, 15.))
                            .child(txt(
                                n.name.clone(),
                                12.6,
                                if n.name.starts_with('.') {
                                    0xa1a6b1
                                } else {
                                    FG
                                },
                            ))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .flex_1()
        .min_h_0();
        let expand = match &t.walk {
            Some(walk) if walk.paused => btn(
                "continue",
                "continue",
                GREEN,
                "Continue expanding",
                Op::ResumeWalk,
                cx,
            ),
            Some(_) => btn(
                "stop-expand",
                "stop",
                RED,
                "Stop loading folders",
                Op::StopWalk,
                cx,
            ),
            None => btn("expand", "expand", SUB, "Expand all", Op::Expand(None), cx),
        };
        let h = bar()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, e, _, cx| s.file_popup(e, None, cx)),
            )
            .gap(px(1.))
            .child(
                txt(
                    if t.local() {
                        "Files"
                    } else if t.p.kind == Kind::Ssh {
                        "SFTP"
                    } else {
                        "WSL files"
                    },
                    13.,
                    FG,
                )
                .font_weight(FontWeight::MEDIUM),
            )
            .child(fill_space())
            .child(btn(
                "new-file",
                "newfile",
                SUB,
                "New file",
                Op::New(false),
                cx,
            ))
            .child(btn(
                "new-dir",
                "newdir",
                SUB,
                "New folder",
                Op::New(true),
                cx,
            ))
            .child(btn(
                "treeRefresh",
                "refresh",
                SUB,
                "Refresh files",
                Op::Refresh,
                cx,
            ))
            .child(expand)
            .child(btn(
                "collapse",
                "collapse",
                SUB,
                "Collapse all",
                Op::Collapse,
                cx,
            ))
            .child(btn(
                "hide-files",
                "minus",
                SUB,
                "Hide files",
                Op::ToggleFiles,
                cx,
            ));
        let path = row()
            .h(px(31.))
            .px(px(6.))
            .gap(px(1.))
            .mb(px(4.))
            .flex_shrink_0()
            .child(btn("home", "home", SUB, "Root folder", Op::Home, cx))
            .child(btn("up", "arrow-up", SUB, "Parent folder", Op::Up, cx))
            .child(
                action("folder-path", Op::Path, cx)
                    .flex_1()
                    .min_w_0()
                    .px(px(7.))
                    .h(px(24.))
                    .bg(paint(0x25272b))
                    .child(txt(
                        if t.root.is_empty() {
                            "Open folder…".into()
                        } else {
                            shorten(
                                &t.p.display_path(&t.root),
                                ((self.side_w - 108.) / 6.).max(20.) as usize,
                            )
                        },
                        11.7,
                        0xbfc5d1,
                    )),
            )
            .child(btn(
                "copy-path",
                "copy",
                SUB,
                "Copy selected path",
                Op::CopyPath,
                cx,
            ));
        island()
            .flex_1()
            .child(h)
            .child(path)
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .px(px(4.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|s, e, _, cx| s.file_popup(e, None, cx)),
                    )
                    .child(list)
                    .when(count == 0, |s| {
                        s.child(
                            txt(
                                if !t.online {
                                    if t.ended { "Offline" } else { "Connecting…" }
                                } else if t.entries.contains_key(&t.root) {
                                    "Empty folder"
                                } else {
                                    "Waiting for files…"
                                },
                                12.,
                                SUB,
                            )
                            .absolute()
                            .top(px(6.))
                            .left(px(12.)),
                        )
                    }),
            )
            .child(
                row()
                    .h(px(31.))
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(paint(LINE))
                    .px(px(7.))
                    .gap(px(4.))
                    .child(btn(
                        "show-hidden",
                        "eye",
                        if self.config.hidden { BLUE } else { SUB },
                        "Toggle hidden files",
                        Op::Hidden,
                        cx,
                    ))
                    .child(txt(format!("{count} items"), 11.5, SUB))
                    .child(fill_space())
                    .child(btn(
                        "upload",
                        "upload",
                        TEAL,
                        "Upload into selected folder",
                        Op::Upload,
                        cx,
                    ))
                    .child(btn(
                        "download",
                        "download",
                        BLUE,
                        "Download selected file",
                        Op::Download,
                        cx,
                    )),
            )
    }
    fn console(&self, w: &W, cx: &C) -> Div {
        let t = self.tab();
        let term = t.term.clone();
        let fs = self.config.font_size as f32;
        let focused = self.focus.is_focused(w) && self.modal.is_none();
        let canvas = canvas(
            |_, _, _| (),
            move |b, _, w, cx| term.borrow_mut().paint(b, fs, focused, w, cx),
        )
        .size_full();
        col()
            .flex_1()
            .overflow_hidden()
            .bg(paint(PANEL))
            .relative()
            .child(self.wall(1))
            .py(px(10.))
            .px(px(14.))
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    s.focus.focus(w);
                    s.tab().term.borrow_mut().start(e.position);
                    cx.notify()
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, _, w, cx| {
                    s.focus.focus(w);
                    s.act(Op::Paste, w, cx)
                }),
            )
            .on_scroll_wheel(cx.listener(|s, e: &ScrollWheelEvent, _, cx| {
                let delta = f32::from(e.delta.pixel_delta(px(38.)).y);
                s.tab()
                    .term
                    .borrow_mut()
                    .scroll((delta / 12.).round() as i32);
                cx.notify()
            }))
            .child(canvas)
    }
    fn workspace(&self, w: &W, cx: &C) -> Div {
        if self.tabs.is_empty() {
            return self.welcome(cx);
        }
        let t = self.tab();
        let mut strip = row()
            .id("term-tabs")
            .min_w_0()
            .overflow_x_scroll()
            .flex_1()
            .gap(px(3.));
        for (i, tab) in self.tabs.iter().enumerate() {
            let active = i == self.active && t.doc.is_none();
            strip = strip.child(
                action(format!("tab{i}"), Op::Select(i), cx)
                    .on_mouse_down(MouseButton::Right, {
                        let target = tab.p.clone();
                        cx.listener(move |s, e, _, cx| s.session_popup(e, Some(target.clone()), cx))
                    })
                    .h(px(26.))
                    .pl(px(8.))
                    .pr(px(3.))
                    .gap(px(7.))
                    .when(active, |s| s.bg(paint(0x2a3f60)))
                    .when(i == self.active && !active, |s| s.bg(paint(0x303238)))
                    .child(ic(
                        "terminal",
                        if tab.ended { RED } else { kind(tab.p.kind).1 },
                        15.,
                    ))
                    .child(
                        txt(
                            tab.p.name.clone(),
                            12.5,
                            if i == self.active { FG } else { SUB },
                        )
                        .max_w(px(170.)),
                    )
                    .child(
                        btn(
                            format!("closetab{i}"),
                            "close",
                            SUB,
                            "Close session",
                            Op::Close(i),
                            cx,
                        )
                        .size(px(18.)),
                    ),
            );
        }
        if !t.docs.is_empty() {
            strip = strip.child(sep())
        }
        for (i, d) in t.docs.iter().enumerate() {
            let name = leaf(&d.path);
            let (icon, color) = file_ic(name);
            strip = strip.child(
                action(format!("doc{i}"), Op::Doc(i), cx)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |s, e, _, cx| s.doc_popup(e, i, cx)),
                    )
                    .h(px(26.))
                    .pl(px(8.))
                    .pr(px(4.))
                    .when(t.doc == Some(i), |s| s.bg(paint(0x30486e)))
                    .child(ic(icon, color, 15.))
                    .child(txt(name.to_owned(), 12.5, FG).max_w(px(170.)))
                    .when(d.dirty, |s| s.child(dot(GOLD)))
                    .child(
                        btn(
                            format!("closedoc{i}"),
                            "close",
                            SUB,
                            "Close editor",
                            Op::CloseDoc(i),
                            cx,
                        )
                        .size(px(18.)),
                    ),
            );
        }
        let head = row()
            .h(px(37.))
            .flex_shrink_0()
            .px(px(6.))
            .gap(px(4.))
            .border_b_1()
            .border_color(paint(LINE))
            .child(strip)
            .when(t.doc.is_some_and(|i| t.docs[i].editable()), |s| {
                s.child(btn("save", "save", BLUE, "Save   Ctrl+S", Op::Save, cx))
            })
            .when(t.doc.is_none(), |s| {
                s.child(btn(
                    "smaller",
                    "minus",
                    SUB,
                    "Smaller terminal text",
                    Op::Zoom(-1),
                    cx,
                ))
                .child(btn(
                    "larger",
                    "plus",
                    SUB,
                    "Larger terminal text",
                    Op::Zoom(1),
                    cx,
                ))
                .child(btn(
                    "term-menu",
                    "more",
                    SUB,
                    "Terminal actions",
                    Op::Menu(8),
                    cx,
                ))
            });
        let mut main = island()
            .flex_1()
            .relative()
            .child(head);
        if let Some(i) = t.doc {
            let d = &t.docs[i];
            main = main.child(self.viewer(d, cx));
        } else {
            main = main.child(self.console(w, cx))
        }
        if let Some((s, err, _)) = &t.info {
            main = main.child(
                row()
                    .absolute()
                    .bottom(px(10.))
                    .right(px(12.))
                    .max_w(px(530.))
                    .rounded(px(7.))
                    .bg(paint(0x303238))
                    .shadow_md()
                    .pl(px(12.))
                    .pr(px(5.))
                    .py(px(5.))
                    .gap(px(10.))
                    .occlude()
                    .child(dot(if *err { RED } else { GREEN }))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(100.))
                            .text_size(px(12.))
                            .child(s.chars().take(320).collect::<String>()),
                    )
                    .when(t.ended, |v| {
                        v.child(txt("Double-click session to retry", 11.5, BLUE))
                    })
                    .child(btn("dismiss", "close", SUB, "Dismiss", Op::Dismiss, cx)),
            )
        }
        main
    }
    fn footer(&self, w: &W) -> Div {
        if let Some(msg) = &self.message {
            return row()
                .h(px(25.))
                .px(px(12.))
                .child(txt(msg.clone(), 12., RED));
        }
        if self.tabs.is_empty() {
            return row()
                .h(px(25.))
                .px(px(11.))
                .gap(px(7.))
                .flex_shrink_0()
                .child(ic("monitor", TEAL, 14.))
                .child(txt("Synora", 11.5, FG))
                .child(ic("chevron-right", SUB, 11.))
                .child(txt("Sessions", 11.5, SUB))
                .child(fill_space())
                .child(txt(
                    if self.scanning {
                        "Detecting WSL…".into()
                    } else {
                        format!(
                            "{} WSL   ·   {} SSH",
                            self.distros.len(),
                            self.config
                                .profiles
                                .iter()
                                .filter(|p| p.kind == Kind::Ssh)
                                .count()
                        )
                    },
                    11.5,
                    SUB,
                ));
        }
        let t = self.tab();
        let wide = f32::from(w.viewport_size().width);
        let mut foot = row()
            .h(px(28.))
            .flex_shrink_0()
            .px(px(12.))
            .gap(px(if wide > 1200. { 11. } else { 6. }))
            .overflow_hidden()
            .child(dot(if t.ended {
                RED
            } else if t.online {
                GREEN
            } else {
                GOLD
            }))
            .child(
                txt(
                    if t.ended {
                        "Disconnected".into()
                    } else if !t.online {
                        "Connecting…".into()
                    } else {
                        t.metrics
                            .as_ref()
                            .map(|m| m.host.clone())
                            .filter(|h| !h.is_empty())
                            .unwrap_or(t.p.name.clone())
                    },
                    11.5,
                    FG,
                )
                .max_w(px(150.)),
            )
            .child(sep());
        if let Some(m) = &t.metrics {
            foot = foot
                .child(metric(
                    "cpu",
                    GREEN,
                    format!(
                        "CPU {}",
                        m.cpu
                            .map(|v| format!("{v:.0}%"))
                            .unwrap_or_else(|| "…".into())
                    ),
                ))
                .child(
                    row()
                        .h(px(16.))
                        .w(px(57.))
                        .items_end()
                        .justify_end()
                        .gap(px(0.))
                        .px(px(2.))
                        .pb(px(1.))
                        .rounded(px(3.))
                        .bg(paint(0x1d2225))
                        .children(t.history.iter().rev().take(26).rev().map(|&v| {
                            div()
                                .w(px(2.))
                                .h(px((v * 0.13 + 1.).max(1.) as f32))
                                .bg(paint(GREEN))
                        })),
                )
                .child(metric(
                    "ram",
                    VIOLET,
                    format!("RAM {:.1} / {:.1} GiB", m.used, m.total),
                ))
                .child(sep())
                .child(metric("arrow-up", TEAL, rate(m.up)))
                .child(metric("arrow-down", BLUE, rate(m.down)))
                .when(wide > 1000., |s| {
                    s.child(sep()).child(metric("clock", GOLD, m.time()))
                })
                .child(fill_space())
                .when(wide > 1090., |s| {
                    s.child(
                        row()
                            .gap(px(5.))
                            .child(ic("user", VIOLET, 14.))
                            .child(txt(m.user.clone(), 11.5, FG).max_w(px(120.))),
                    )
                    .child(sep())
                })
                .children(
                    m.disks
                        .iter()
                        .take(if wide >= 1240. { 3 } else { 1 })
                        .map(|(d, p)| {
                            metric(
                                "disk",
                                if *p > 89 { RED } else { TEAL },
                                format!("{d}  {p}%"),
                            )
                        }),
                )
        } else {
            foot = foot
                .child(txt(
                    if t.online {
                        "Waiting for system metrics…"
                    } else {
                        "No active metrics"
                    },
                    11.5,
                    SUB,
                ))
                .child(fill_space())
        }
        foot
    }
    fn items(&self, menu: usize) -> Vec<Entry> {
        let a = Entry::new;
        let line = Entry::line;
        if menu == CONTEXT {
            return self
                .popup
                .as_ref()
                .map(|p| p.items.clone())
                .unwrap_or_default();
        }
        let mut items = match menu {
            0 => vec![
                a(
                    "server",
                    TEAL,
                    "New SSH Session…",
                    "Ctrl+Shift+N",
                    Op::Profile,
                ),
                a("folder-open", TEAL, "Open Folder…", "Ctrl+O", Op::Path),
                line(),
                a("newfile", BLUE, "New File…", "", Op::New(false)),
                a("newdir", GOLD, "New Folder…", "", Op::New(true)),
                a("save", VIOLET, "Save", "Ctrl+S", Op::Save),
                line(),
                a("upload", TEAL, "Upload File…", "", Op::Upload),
                a("download", BLUE, "Download File…", "", Op::Download),
                line(),
                a("settings", VIOLET, "Settings…", "Ctrl+Alt+S", Op::Settings),
                line(),
                a("", 0, "Exit", "Alt+F4", Op::Quit),
            ],
            1 | 7 => vec![
                a(
                    "panel",
                    VIOLET,
                    "Toggle Sidebar",
                    "Ctrl+Shift+E",
                    Op::ToggleSide,
                ),
                a(
                    if self.top && self.side { "check" } else { "" },
                    TEAL,
                    "Sessions",
                    "",
                    Op::ToggleTop,
                ),
                a(
                    if self.files && self.side { "check" } else { "" },
                    TEAL,
                    "Files",
                    "",
                    Op::ToggleFiles,
                ),
                line(),
                a(
                    if self.config.hidden { "check" } else { "" },
                    TEAL,
                    "Show Hidden Files",
                    "",
                    Op::Hidden,
                ),
                a("refresh", TEAL, "Refresh File Tree", "", Op::Refresh),
                a("expand", SUB, "Expand All", "", Op::Expand(None)),
                a("collapse", SUB, "Collapse All", "", Op::Collapse),
            ],
            2 => vec![
                a(
                    "server",
                    TEAL,
                    "New SSH Session…",
                    "Ctrl+Shift+N",
                    Op::Profile,
                ),
                a(
                    "panel",
                    VIOLET,
                    "Show Sessions",
                    "Ctrl+Shift+T",
                    Op::Sessions,
                ),
                a("refresh", TEAL, "Refresh WSL Distributions", "F5", Op::Scan),
                line(),
                a(
                    "close",
                    SUB,
                    "Close Session",
                    "Ctrl+Shift+W",
                    Op::Close(self.active),
                ),
            ],
            3 | 8 => vec![
                a("terminal", TEAL, "Show Terminal", "", Op::Terminal),
                line(),
                a("copy", BLUE, "Copy Selection", "Ctrl+Shift+C", Op::Copy),
                a("", 0, "Paste", "Ctrl+Shift+V", Op::Paste),
                a("", 0, "Clear Screen", "", Op::Clear),
                line(),
                a("plus", SUB, "Increase Text Size", "Ctrl++", Op::Zoom(1)),
                a("minus", SUB, "Decrease Text Size", "Ctrl+−", Op::Zoom(-1)),
                a("", 0, "Reset Zoom", "Ctrl+0", Op::Zoom(0)),
            ],
            4 => vec![
                a("window-minimize", SUB, "Minimize", "", Op::Minimize),
                a(
                    "window-restore",
                    SUB,
                    "Maximize / Restore",
                    "",
                    Op::Maximize,
                ),
                line(),
                a(
                    "terminal",
                    TEAL,
                    "Next Session",
                    "Ctrl+Tab",
                    Op::Select((self.active + 1) % self.tabs.len().max(1)),
                ),
            ],
            5 => vec![
                a("help", VIOLET, "Keyboard Shortcuts", "F1", Op::Shortcuts),
                line(),
                a("terminal", TEAL, "About Synora", "", Op::About),
            ],
            _ => vec![],
        };
        if menu == 4 || menu == 6 {
            if menu == 4 && !self.tabs.is_empty() {
                items.push(line())
            }
            for (j, t) in self.tabs.iter().enumerate() {
                items.push(a(
                    if j == self.active { "check" } else { "" },
                    TEAL,
                    &shorten(&t.p.name, 23),
                    t.p.kind.label(),
                    Op::Select(j),
                ));
            }
        }
        items
    }
    fn menu_key(&mut self, menu: usize, key: &str, w: &mut W, cx: &mut C) {
        let items = self.items(menu);
        match key {
            "escape" => self.act(Op::Cancel, w, cx),
            "left" | "right" if menu < 6 => {
                let step = if key == "left" { 5 } else { 1 };
                let next = (menu + step) % 6;
                self.menu = Some(next);
                self.menu_item = None
            }
            "up" | "down" => {
                let n = items.len();
                let mut j =
                    self.menu_item
                        .unwrap_or(if key == "up" { 0 } else { n.saturating_sub(1) });
                for _ in 0..n {
                    j = (j + if key == "up" { n - 1 } else { 1 }) % n;
                    if items[j].op.as_ref().is_some_and(|op| self.enabled(op)) {
                        self.menu_item = Some(j);
                        break;
                    }
                }
            }
            "enter" => {
                if let Some(op) = self
                    .menu_item
                    .and_then(|j| items.get(j))
                    .and_then(|item| item.op.clone())
                {
                    self.act(op, w, cx)
                }
            }
            _ => {}
        }
        cx.notify()
    }
    fn menus(&self, i: usize, w: &W, cx: &C) -> Div {
        use gpui::synora_frame::{HEIGHT, LOGO, MENU};
        let width = if i == 2 || i == CONTEXT { 256. } else { 242. };
        let (left, top) = match i {
            CONTEXT => self
                .popup
                .as_ref()
                .map(|p| p.origin(w.viewport_size(), width))
                .unwrap_or((5., HEIGHT)),
            6 => (10., 65.),
            7 | 8 => (
                f32::from(w.viewport_size().width) - width - 12.,
                if i == 7 { 65. } else { 101. },
            ),
            _ => (LOGO + MENU[..i].iter().sum::<f32>(), HEIGHT),
        };
        let menu = col()
            .id(("dropmenu", i))
            .absolute()
            .left(px(left))
            .top(px(top - HEIGHT))
            .bg(paint(BASE))
            .rounded(px(7.))
            .border_1()
            .border_color(paint(0x3b3d43))
            .p(px(4.))
            .w(px(width))
            .max_h(px(425.))
            .overflow_y_scroll()
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .children(self.items(i).into_iter().enumerate().map(|(j, item)| {
                let Some(op) = item.op else {
                    return div()
                        .flex_shrink_0()
                        .h(px(1.))
                        .my(px(3.))
                        .bg(paint(0x36383e))
                        .into_any_element();
                };
                let on = self.enabled(&op);
                let mut r = row()
                    .id(("option", j))
                    .h(px(23.))
                    .flex_shrink_0()
                    .rounded(px(4.))
                    .px(px(6.))
                    .gap(px(6.))
                    .when(on && self.menu_item == Some(j), |s| s.bg(paint(SEL)))
                    .child(row().size(px(15.)).justify_center().when(
                        self.config.appearance.menu_icons && !item.icon.is_empty(),
                        |s| s.child(ic(item.icon, if on { item.tint } else { 0x656971 }, 14.)),
                    ))
                    .child(txt(item.label, 12., if on { FG } else { 0x777b84 }))
                    .child(fill_space())
                    .child(txt(
                        item.shortcut,
                        11.,
                        if on { 0x969ba5 } else { 0x6e717a },
                    ));
                if on {
                    r = r
                        .on_mouse_move(cx.listener(move |s, _, _, cx| {
                            if s.menu_item != Some(j) {
                                s.menu_item = Some(j);
                                cx.notify()
                            }
                        }))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            s.act(op.clone(), w, cx)
                        }))
                }
                r.into_any_element()
            }));
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(HEIGHT))
            .bottom_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.menu = None;
                    s.popup = None;
                    cx.stop_propagation();
                    cx.notify()
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, _, _, cx| {
                    s.menu = None;
                    s.popup = None;
                    cx.stop_propagation();
                    cx.notify()
                }),
            )
            .child(menu)
    }
    fn overlay(&self, m: &Modal, w: &W, cx: &C) -> Div {
        if matches!(m.kind, Dialog::Settings) {
            return self.settings_ui(w, cx);
        }
        if matches!(m.kind, Dialog::About) {
            return self.about(m, cx);
        }
        let (title, icon, tint) = match m.kind {
            Dialog::Profile(Some(_)) => ("Edit SSH Session", "server", TEAL),
            Dialog::Profile(None) => ("New SSH Session", "server", TEAL),
            Dialog::Login(_) => ("SSH Authentication", "lock", TEAL),
            Dialog::Path => ("Open Folder", "folder-open", TEAL),
            Dialog::Rename => ("Rename", "edit", VIOLET),
            Dialog::Delete(true) => ("Delete Empty Folder", "trash", RED),
            Dialog::Delete(false) => ("Delete File", "trash", RED),
            Dialog::New(true) => ("New Folder", "newdir", GOLD),
            Dialog::New(false) => ("New File", "newfile", BLUE),
            Dialog::Trust(_) => ("Verify SSH Host Key", "key", GOLD),
            Dialog::Paste => ("Paste Multiple Lines?", "terminal", GOLD),
            Dialog::Help => ("Keyboard Shortcuts", "help", VIOLET),
            Dialog::Remove(_) => ("Remove Session", "trash", RED),
            _ => ("Unsaved Changes", "file", GOLD),
        };
        let mut box_ = col()
            .w(px(if matches!(m.kind, Dialog::Profile(_)) {
                510.
            } else {
                468.
            }))
            .rounded(px(9.))
            .border_1()
            .border_color(paint(0x44474e))
            .bg(paint(BASE))
            .shadow_2xl()
            .px(px(18.))
            .pb(px(16.))
            .gap(px(12.))
            .occlude()
            .child(
                row()
                    .gap(px(8.))
                    .h(px(43.))
                    .border_b_1()
                    .border_color(paint(0x383b41))
                    .child(ic(icon, tint, 17.))
                    .child(txt(title, 13., FG).font_weight(FontWeight::SEMIBOLD))
                    .child(fill_space())
                    .child(btn("x-modal", "close", SUB, "Close", Op::Cancel, cx)),
            );
        let mut buttons = row().gap(px(8.)).justify_end().mt(px(6.));
        let field = |n: usize, label: &'static str| {
            col().flex_1().gap(px(5.)).child(txt(label, 12., FG)).child(
                Field::new(&m.fields[n])
                    .tab_index(n as isize)
                    .when(matches!(m.kind, Dialog::Login(_)), |f| f.mask_toggle()),
            )
        };
        let ok;
        match m.kind {
            Dialog::Login(i) => {
                let p = &self.config.profiles[i];
                box_ = box_
                    .child(
                        row()
                            .gap(px(9.))
                            .child(badge(p.kind))
                            .child(txt(p.name.clone(), 12.5, FG))
                            .child(txt(m.message.clone(), 12., SUB)),
                    )
                    .child(row().child(field(
                        0,
                        if p.key.is_empty() {
                            "Password"
                        } else {
                            "Private key passphrase"
                        },
                    )))
                    .child(txt(
                        "Credentials are used only for this connection.",
                        11.5,
                        SUB,
                    ));
                ok = "Connect"
            }
            Dialog::Profile(index) => {
                let entry = |n: usize, label: &'static str| {
                    row()
                        .gap(px(10.))
                        .child(txt(label, 12.5, FG).w(px(90.)).flex_shrink_0())
                        .child(
                            col()
                                .flex_1()
                                .child(Field::new(&m.fields[n]).tab_index(n as isize)),
                        )
                };
                box_=box_.child(entry(0,"Name"))
                    .child(row().gap(px(10.)).child(entry(1,"Host").flex_1()).child(txt("Port",12.5,FG))
                        .child(col().w(px(76.)).child(Field::new(&m.fields[2]).tab_index(2))))
                    .child(entry(3,"Username"))
                    .child(group("Authentication"))
                    .child(entry(4,"Private key"))
                    .child(div().pl(px(100.)).text_size(px(11.5)).text_color(paint(SUB))
                        .child("Leave blank for password authentication. Double-click the saved session to connect."));
                if let Some(i) = index {
                    buttons = buttons
                        .child(
                            action("delete", Op::Remove(i), cx)
                                .h(px(27.))
                                .px(px(6.))
                                .child(ic("trash", RED, 14.))
                                .child(txt("Remove", 12., RED)),
                        )
                        .child(fill_space())
                }
                ok = "Save"
            }
            Dialog::Rename => {
                box_ = box_.child(row().child(field(0, "New name"))).child(txt(
                    self.tab().p.display_path(&m.message),
                    11.5,
                    SUB,
                ));
                ok = "Rename";
            }
            Dialog::Delete(dir) => {
                box_ = box_
                    .child(div().text_size(px(12.5)).child(if dir {
                        "Delete this empty folder? Folders containing files will be kept."
                    } else {
                        "Permanently delete this file? This cannot be undone."
                    }))
                    .child(
                        div()
                            .p(px(8.))
                            .rounded(px(4.))
                            .bg(paint(PANEL))
                            .font_family(crate::terminal::MONO)
                            .text_size(px(12.))
                            .child(self.tab().p.display_path(&m.message)),
                    );
                ok = "Delete";
            }
            Dialog::Path | Dialog::New(_) => {
                box_ = box_
                    .child(row().child(field(
                        0,
                        if matches!(m.kind, Dialog::Path) {
                            "Folder path"
                        } else {
                            "Name"
                        },
                    )))
                    .child(txt(m.message.clone(), 12., SUB));
                ok = if matches!(m.kind, Dialog::Path) {
                    "Open"
                } else {
                    "Create"
                }
            }
            Dialog::Trust(i) => {
                box_=box_.child(txt(self.tabs[i].p.endpoint(),13.,BLUE)).child(div().text_size(px(scaled(13.))).child("Compare this fingerprint with the server administrator’s copy before trusting this host."))
     .child(txt(m.message.clone(),12.,TEAL).font_family(crate::terminal::MONO).p(px(8.)).bg(paint(PANEL)).rounded(px(4.)));
                ok = "Trust & connect";
            }
            Dialog::Help => {
                ok = "Close";
                for (label, key) in [
                    ("New SSH session", "Ctrl + Shift + N"),
                    ("Show sessions", "Ctrl + Shift + T"),
                    ("Next terminal", "Ctrl + Tab"),
                    ("Toggle sidebar", "Ctrl + Shift + E"),
                    ("Save file", "Ctrl + S"),
                    ("Find in file", "Ctrl + F"),
                    ("Copy / paste", "Ctrl + Shift + C / V"),
                    ("Zoom in / out / reset", "Ctrl + Plus / Minus / 0"),
                    ("Settings", "Ctrl + Alt + S"),
                    ("Keyboard shortcuts", "F1"),
                    ("Close connection", "Ctrl + Shift + W"),
                ] {
                    box_ = box_.child(
                        row()
                            .child(txt(label, 13., FG))
                            .child(fill_space())
                            .child(txt(key, 12., SUB)),
                    )
                }
            }
            Dialog::Paste => {
                box_ = box_
                    .child(
                        div()
                            .text_size(px(12.))
                            .child("Pasting multiple lines can execute commands."),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .max_h(px(180.))
                            .overflow_hidden()
                            .font_family(crate::terminal::MONO)
                            .child(m.message.chars().take(500).collect::<String>()),
                    );
                ok = "Paste"
            }
            _ => {
                box_ = box_.child(div().text_size(px(scaled(13.))).child(m.message.clone()));
                ok = if matches!(m.kind, Dialog::Remove(_)) {
                    "Remove"
                } else {
                    "Discard"
                }
            }
        }
        if !m.error.is_empty() {
            box_ = box_.child(txt(m.error.clone(), 12., RED))
        }
        if !matches!(m.kind, Dialog::Help) {
            buttons = buttons.child(command("cancel", "Cancel", Op::Cancel, false, cx))
        }
        buttons = buttons.child(command("ok", ok, Op::Submit, true, cx).when(
            matches!(m.kind, Dialog::Delete(_) | Dialog::Remove(_)),
            |s| s.bg(paint(0xad3c48)).border_color(paint(0xd4636c)),
        ));
        row()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x06080c76))
            .justify_center()
            .child(box_.child(buttons))
    }
}
impl Render for Desk {
    fn render(&mut self, w: &mut W, cx: &mut C) -> impl IntoElement {
        #[cfg(windows)]
        if let Some(player) = &self.player {
            let doc = self
                .tabs
                .get(self.active)
                .and_then(|t| t.doc.map(|i| &t.docs[i]));
            if !doc.is_some_and(|d| {
                d.editor.entity_id() == player.doc && matches!(d.preview.view, View::Media)
            }) {
                self.player = None
            } else if self.modal.is_some() || self.menu.is_some() {
                player.hide()
            }
        }
        let mut body = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .pr(px(6.))
            .child(self.rail(cx));
        if self.side {
            let width = self.side_w.min(f32::from(w.viewport_size().width) * 0.43);
            body = body
                .child(
                    col()
                        .w(px(width))
                        .flex_shrink_0()
                        .when(self.top, |s| s.child(self.sessions(cx)))
                        .when(self.top && self.files, |s| {
                            s.child(
                                div()
                                    .h(px(5.))
                                    .flex_shrink_0()
                                    .cursor_row_resize()
                                    .hover(|s| s.bg(paint(0x536c95)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|s, _, _, _| s.resizing_sessions = true),
                                    ),
                            )
                        })
                        .when(self.files, |s| s.child(self.tree(cx))),
                )
                .child(
                    div()
                        .w(px(5.))
                        .cursor_col_resize()
                        .flex_shrink_0()
                        .hover(|s| s.bg(paint(0x536c95)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|s, _, _, _| s.resize = true),
                        ),
                )
        }
        body = body.child(self.workspace(w, cx));
        col()
            .relative()
            .size_full()
            .bg(if self.config.appearance.background.scope == 0 {
                gpui::rgba(0x00000000)
            } else {
                paint(BASE)
            })
            .text_color(paint(FG))
            .font_family(self.config.appearance.family.clone())
            .text_size(px(scaled(13.)))
            .line_height(px(18.))
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, w, cx| {
                if !e.dragging() {
                    s.resize = false;
                    s.resizing_sessions = false;
                    if let Some(t) = s.tabs.get(s.active) {
                        t.term.borrow_mut().dragging = false
                    };
                    return;
                }
                if s.resizing_sessions {
                    let available = (f32::from(w.viewport_size().height) - 95.).max(240.);
                    s.sessions_ratio =
                        ((f32::from(e.position.y) - 69.) / available).clamp(0.21, 0.72);
                    cx.notify()
                }
                if s.resize {
                    s.side_w = (f32::from(e.position.x) - 34.).clamp(230., 510.);
                    cx.notify()
                }
                if s.tabs.is_empty() {
                    return;
                }
                if s.tab().term.borrow().dragging {
                    s.tab().term.borrow_mut().drag(e.position);
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| {
                    s.resize = false;
                    s.resizing_sessions = false;
                    if let Some(t) = s.tabs.get(s.active) {
                        t.term.borrow_mut().dragging = false
                    }
                }),
            )
            .child(self.app_wall())
            .child(self.title(w, cx))
            .child(self.toolbar(cx))
            .child(body)
            .child(self.footer(w))
            .when_some(self.menu, |s, i| s.child(self.menus(i, w, cx)))
            .when_some(self.modal.as_ref(), |s, m| s.child(self.overlay(m, w, cx)))
    }
}

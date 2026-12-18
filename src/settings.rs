fn build_info() -> Vec<String> {
    let os = sysinfo::System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into());
    let arch = std::env::consts::ARCH;
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    vec![
        format!("Synora {}", env!("CARGO_PKG_VERSION")),
        format!(
            "Build #SY-{}.{}  ·  {}",
            env!("CARGO_PKG_VERSION"),
            env!("SYNORA_REV"),
            env!("SYNORA_BUILT")
        ),
        format!(
            "Native {} build  ·  {}",
            env!("SYNORA_PROFILE"),
            env!("SYNORA_TARGET")
        ),
        format!("Compiler   {}", env!("SYNORA_COMPILER")),
        "UI runtime   GPUI 0.2.2  ·  GPUI Component 0.5.1".into(),
        format!("System   {os}  ·  {arch}"),
        format!(
            "Graphics   {}  ·  {cores} logical processors",
            if cfg!(windows) {
                "Direct3D 11"
            } else {
                "Vulkan"
            }
        ),
        "Powered by open-source software".into(),
    ]
}
fn shade(card: Div) -> Div {
    row()
        .absolute()
        .inset_0()
        .occlude()
        .justify_center()
        .bg(rgba(0x03060a78))
        .child(card)
}
fn frame(title: &'static str, width: f32, cx: &C) -> Div {
    col()
        .occlude()
        .w(px(width))
        .rounded(px(9.))
        .shadow_2xl()
        .border_1()
        .border_color(paint(0x44474e))
        .bg(paint(PANEL))
        .overflow_hidden()
        .child(
            row()
                .h(px(43.))
                .flex_shrink_0()
                .pl(px(15.))
                .pr(px(8.))
                .gap(px(10.))
                .child(brand(16.))
                .child(txt(title, 13., FG).font_weight(FontWeight::MEDIUM))
                .child(fill_space())
                .child(btn("modal-x", "close", FG, "Close   Esc", Op::Cancel, cx)),
        )
}
fn foot() -> Div {
    row()
        .h(px(58.))
        .flex_shrink_0()
        .border_t_1()
        .border_color(paint(LINE))
        .px(px(16.))
        .gap(px(10.))
        .justify_end()
}
fn section(label: &'static str) -> Div {
    row()
        .gap(px(9.))
        .h(px(26.))
        .mt(px(5.))
        .child(txt(label, 13., FG).font_weight(FontWeight::MEDIUM))
        .child(fill_space().h(px(1.)).bg(paint(0x393b40)))
}
impl Desk {
    fn about(&self, m: &Modal, cx: &C) -> Div {
        let mut info = col().gap(px(4.)).flex_1();
        for (idx, line) in m.message.lines().enumerate() {
            if idx == 7 {
                let path = std::env::current_exe()
                    .unwrap_or_default()
                    .with_file_name("notices")
                    .join("THIRD-PARTY.txt");
                if path.exists() {
                    info = info.child(
                        row()
                            .id("notices")
                            .cursor_pointer()
                            .mt(px(10.))
                            .on_click(move |_, _, cx| cx.open_with_system(&path))
                            .child(txt(line.to_owned(), 12., BLUE)),
                    );
                    continue;
                }
            }
            info = info.child(
                div()
                    .text_size(px(if idx == 0 { 19. } else { 12.5 }))
                    .line_height(px(if idx == 0 { 29. } else { 19. }))
                    .text_color(paint(if idx == 7 {
                        BLUE
                    } else if idx < 2 {
                        FG
                    } else {
                        0xc3c5cb
                    }))
                    .when(idx == 0, |s| s.font_weight(FontWeight::SEMIBOLD))
                    .when(matches!(idx, 2 | 3 | 7), |s| s.mt(px(9.)))
                    .child(line.to_string()),
            )
        }
        shade(
            frame("About Synora", 565., cx)
                .child(
                    row()
                        .items_start()
                        .gap(px(23.))
                        .p(px(23.))
                        .child(div().mt(px(4.)).child(brand(56.)))
                        .child(info),
                )
                .child(
                    foot()
                        .child(command(
                            "copy-close",
                            "Copy and Close",
                            Op::CopyBuild,
                            true,
                            cx,
                        ))
                        .child(command("close-about", "Close", Op::Cancel, false, cx)),
                ),
        )
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Setting {
    Page(usize),
    Theme(usize),
    Fonts,
    Themes,
    Family(usize),
    Size(usize, i8),
    Toggle(usize),
    Wallpaper,
    Browse,
    Load,
    SetImage,
    Clear,
    Align(usize),
    Fit(usize),
    Scope(usize),
    Opacity(u8),
    Cancel,
    Apply,
    Accept,
    Defaults,
    Dismiss,
}
struct Draft {
    p: Prefs,
    term: u8,
    hidden: bool,
    page: usize,
    drop: Option<Setting>,
    fonts: Vec<String>,
    filter: Edit,
    path: Edit,
    pic: Option<Picture>,
    bg: Option<Background>,
    test_pic: Option<Picture>,
    loading: bool,
    error: String,
    _watch: Vec<Subscription>,
}
impl Draft {
    fn changed(&self, cfg: &Config) -> bool {
        self.p != cfg.appearance || self.term != cfg.font_size || self.hidden != cfg.hidden
    }
}
fn read_picture(path: &str) -> anyhow::Result<Picture> {
    use std::io::Read;
    let f = std::fs::File::open(path)?;
    anyhow::ensure!(f.metadata()?.is_file(), "Select a local image");
    let mut b = vec![];
    f.take((32 << 20) + 1).read_to_end(&mut b)?;
    anyhow::ensure!(b.len() <= 32 << 20, "Image exceeds 32 MiB");
    preview::picture(&b, preview::ext(path) == "svg", false)
}
// Clip to the exact editor or terminal viewport. A background never receives clicks.
fn backdrop(pic: Option<&Picture>, opts: &Background) -> Div {
    let base = div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .opacity(opts.opacity as f32 / 100.);
    let Some(pic) = pic.cloned() else { return base };
    let prefs = opts.clone();
    base.child(
        canvas(
            |_, _, _| (),
            move |b, _, win, _| {
                let width = f32::from(b.size.width);
                let height = f32::from(b.size.height);
                if width <= 0. || height <= 0. {
                    return;
                }
                let (w, h) = (pic.width as f32, pic.height as f32);
                let scale = match prefs.mode {
                    0 => (width / w).max(height / h),
                    1 => (width / w).min(height / h),
                    3 => (32. / w).max(32. / h).max(1.),
                    _ => 1.,
                };
                let (w, h) = (w * scale, h * scale);
                let mut x = (width - w) * (prefs.anchor % 3) as f32 * 0.5;
                let mut y = (height - h) * (prefs.anchor / 3) as f32 * 0.5;
                let tile = prefs.mode == 3;
                if tile {
                    x = x.rem_euclid(w) - w;
                    y = y.rem_euclid(h) - h;
                }
                while y < height {
                    let mut col = x;
                    while col < width {
                        let bounds =
                            Bounds::new(b.origin + point(px(col), px(y)), size(px(w), px(h)));
                        let _ = win.paint_image(
                            bounds,
                            Corners::default(),
                            pic.pixels.clone(),
                            0,
                            false,
                        );
                        if !tile {
                            break;
                        }
                        col += w;
                    }
                    if !tile {
                        break;
                    }
                    y += h;
                }
            },
        )
        .size_full(),
    )
}
impl Desk {
    fn wall(&self, target: usize) -> Div {
        let bg = &self.config.appearance.background;
        if bg.scope == 0 || [bg.editor, bg.terminal, bg.empty][target] {
            backdrop(self.wallpaper.as_ref(), bg)
        } else {
            div().absolute()
        }
    }
    fn app_wall(&self) -> Div {
        let bg = &self.config.appearance.background;
        if bg.scope == 0 {
            backdrop(self.wallpaper.as_ref(), bg)
        } else {
            div().absolute()
        }
    }
    fn load_background(&mut self, cx: &mut C) {
        let path = self.config.appearance.background.path.clone();
        if path.is_empty() {
            return;
        }
        cx.spawn(async move |desk, cx| {
            let p = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move { read_picture(&p) })
                .await;
            let _ = desk.update(cx, |s, cx| {
                if s.config.appearance.background.path == path {
                    match result {
                        Ok(pic) => {
                            s.wallpaper = Some(pic);
                        }
                        Err(_) => {
                            s.message = Some("Background image unavailable. Check Settings.".into())
                        }
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn open_settings(&mut self, w: &mut W, cx: &mut C) {
        let filter = input(String::new(), "Search settings", false, w, cx);
        let path = input(
            self.config.appearance.background.path.clone(),
            "Choose a local image",
            false,
            w,
            cx,
        );
        let watches = vec![
            cx.subscribe(&filter, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&path, |s, field, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let Some(d) = &mut s.settings else { return };
                    let Some(bg) = &mut d.bg else { return };
                    let v = field.read(cx).value().trim().trim_matches('"').to_string();
                    if bg.path != v {
                        bg.path = v;
                        d.test_pic = None;
                        d.error.clear();
                        d.loading = false
                    }
                    cx.notify()
                }
            }),
        ];
        let mut fonts = cx.text_system().all_font_names();
        fonts.push("Inter".into());
        fonts.push(crate::terminal::MONO.into());
        fonts.sort();
        fonts.dedup();
        fonts.retain(|n| !n.starts_with('@') && !n.starts_with('.') && !n.is_empty());
        fonts.sort_by_key(|s| match s.as_str() {
            "Inter" => 0,
            "Segoe UI" => 1,
            "Arial" => 2,
            crate::terminal::MONO => 3,
            _ => 4,
        });
        self.settings = Some(Draft {
            p: self.config.appearance.clone(),
            term: self.config.font_size,
            hidden: self.config.hidden,
            page: 0,
            drop: None,
            fonts,
            filter,
            path,
            pic: self.wallpaper.clone(),
            bg: None,
            test_pic: None,
            error: String::new(),
            loading: false,
            _watch: watches,
        });
        self.dialog(Dialog::Settings, "", w, cx)
    }
    fn preview_background(&mut self, cx: &mut C) {
        let Some(d) = &mut self.settings else { return };
        let Some(bg) = d.bg.as_ref() else { return };
        let path = bg.path.clone();
        let field = d.path.entity_id();
        if path.is_empty() {
            d.error = "Select an image first.".into();
            return;
        }
        d.loading = true;
        d.error.clear();
        cx.spawn(async move |desk, cx| {
            let name = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move { read_picture(&name) })
                .await;
            let _ = desk.update(cx, |s, cx| {
                if let Some(d) = &mut s.settings
                    && d.path.entity_id() == field
                    && d.bg.as_ref().is_some_and(|b| b.path == path)
                {
                    d.loading = false;
                    match result {
                        Ok(img) => d.test_pic = Some(img),
                        Err(e) => {
                            d.test_pic = None;
                            d.error = format!("Cannot load image. {e}")
                        }
                    }
                    cx.notify()
                }
            });
        })
        .detach()
    }
    fn setting(&mut self, o: Setting, w: &mut W, cx: &mut C) {
        use Setting::*;
        let Some(d) = &mut self.settings else { return };
        let drop = d.drop.take();
        match o {
            Page(i) => d.page = i,
            Themes | Fonts => {
                if drop != Some(o) {
                    d.drop = Some(o)
                }
            }
            Theme(i) => d.p.theme = i,
            Family(i) => d.p.family = d.fonts[i].clone(),
            Size(i, n) => match i {
                0 => d.p.ui_size = d.p.ui_size.saturating_add_signed(n).clamp(10, 18),
                1 => d.p.editor_size = next_size(d.p.editor_size, n),
                2 => d.term = next_size(d.term, n),
                _ => {
                    if let Some(b) = &mut d.bg {
                        b.opacity = b.opacity.saturating_add_signed(n).min(100)
                    }
                }
            },
            Toggle(i) => {
                let flag = match i {
                    0 => &mut d.p.menu_icons,
                    1 => &mut d.hidden,
                    2 => &mut d.p.lines,
                    3 => &mut d.p.wrap,
                    4 => &mut d.bg.as_mut().unwrap().editor,
                    5 => &mut d.bg.as_mut().unwrap().terminal,
                    _ => &mut d.bg.as_mut().unwrap().empty,
                };
                *flag = !*flag
            }
            Defaults => {
                d.p = Prefs::default();
                d.term = 14;
                d.hidden = false;
                d.pic = None
            }
            Wallpaper => {
                d.bg = Some(d.p.background.clone());
                d.error.clear();
                d.test_pic = d.pic.clone();
                d.loading = false;
                d.path
                    .clone()
                    .update(cx, |f, c| f.set_value(d.p.background.path.clone(), w, c));
            }
            Load => self.preview_background(cx),
            Browse => {
                let paths = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Choose a background image".into()),
                });
                let field = d.path.entity_id();
                cx.spawn_in(w, async move |desk, cx| {
                    if let Ok(Ok(Some(list))) = paths.await
                        && let Some(path) = list.first()
                    {
                        let v = path.to_string_lossy().to_string();
                        let _ = desk.update_in(cx, |s, w, cx| {
                            if let Some(d) = &mut s.settings
                                && d.path.entity_id() == field
                                && let Some(bg) = &mut d.bg
                            {
                                bg.path = v.clone();
                                d.test_pic = None;
                                d.path.update(cx, |f, c| f.set_value(v, w, c));
                                s.preview_background(cx);
                                cx.notify()
                            }
                        });
                    }
                })
                .detach()
            }
            Align(i) => {
                if let Some(bg) = &mut d.bg {
                    bg.anchor = i
                }
            }
            Fit(i) => {
                if let Some(bg) = &mut d.bg {
                    bg.mode = i
                }
            }
            Scope(i) => {
                if let Some(bg) = &mut d.bg {
                    bg.scope = i.min(1)
                }
            }
            Opacity(i) => {
                if let Some(bg) = &mut d.bg {
                    bg.opacity = i.min(100)
                }
            }
            Clear | SetImage => {
                if o == Clear {
                    d.p.background = Background::default();
                    d.pic = None
                } else if d.test_pic.is_none() {
                    self.preview_background(cx);
                    return;
                } else {
                    d.p.background = d.bg.clone().unwrap();
                    d.pic = d.test_pic.take()
                }
                d.bg = None;
                d.error.clear();
                d.test_pic = None;
                self.focus.focus(w);
            }
            Cancel if drop.is_some() => {}
            Cancel if d.bg.is_some() => {
                d.bg = None;
                d.test_pic = None;
                d.error.clear();
                self.focus.focus(w);
            }
            Cancel => {
                self.settings = None;
                self.modal = None;
                self.refocus(w, cx)
            }
            Accept | Apply => {
                let (previous, term, hidden) = (
                    self.config.appearance.clone(),
                    self.config.font_size,
                    self.config.hidden,
                );
                self.config.appearance = d.p.clone();
                self.config.font_size = d.term;
                self.config.hidden = d.hidden;
                if !self.persist() {
                    self.config.appearance = previous;
                    self.config.font_size = term;
                    self.config.hidden = hidden;
                    self.settings.as_mut().unwrap().error =
                        "Could not write data/sessions.json".into();
                    return;
                }
                let d = self.settings.as_mut().unwrap();
                if let Some(old) = self.wallpaper.take()
                    && !d.pic.as_ref().is_some_and(|p| p.pixels == old.pixels)
                {
                    cx.drop_image(old.pixels, Some(w))
                }
                self.wallpaper = d.pic.clone();
                d.error.clear();
                crate::art::apply(&d.p, cx);
                for t in &self.tabs {
                    for doc in &t.docs {
                        doc.editor.update(cx, |ed, c| {
                            ed.set_line_number(d.p.lines, w, c);
                            ed.set_soft_wrap(d.p.wrap, w, c)
                        })
                    }
                }
                if o == Accept {
                    self.settings = None;
                    self.modal = None;
                    self.refocus(w, cx)
                }
                w.refresh();
            }
            Dismiss => {}
        }
        cx.notify()
    }
}
fn stepper(i: usize, num: u8, cx: &C) -> Div {
    row()
        .h(px(29.))
        .rounded(px(5.))
        .border_1()
        .border_color(paint(0x50535a))
        .gap(px(3.))
        .child(btn(
            format!("dec{i}"),
            "minus",
            SUB,
            "Decrease",
            Op::Option(Setting::Size(i, -1)),
            cx,
        ))
        .child(txt(num.to_string(), 13., FG).w(px(32.)).text_center())
        .child(btn(
            format!("inc{i}"),
            "plus",
            SUB,
            "Increase",
            Op::Option(Setting::Size(i, 1)),
            cx,
        ))
}
fn check(i: usize, label: &'static str, value: bool, cx: &C) -> Stateful<Div> {
    action(format!("bool{i}"), Op::Option(Setting::Toggle(i)), cx)
        .gap(px(8.))
        .h(px(26.))
        .px(px(4.))
        .child(
            row()
                .size(px(16.))
                .justify_center()
                .rounded(px(3.))
                .border_1()
                .border_color(paint(if value { 0x487ad6 } else { 0x555a64 }))
                .bg(paint(if value { 0x356ac6 } else { 0x26282c }))
                .when(value, |s| s.child(ic("check", 0xffffff, 14.))),
        )
        .child(txt(label, 13., FG))
}
fn combo(d: &Draft, theme: bool, cx: &C) -> Div {
    use Setting::*;
    let list = if theme { Themes } else { Fonts };
    let name = if theme {
        THEMES[d.p.theme]
    } else {
        d.p.family.as_str()
    };
    let selected = d.drop == Some(list);
    let id = if theme { "themes" } else { "fonts" };
    let mut container = div().relative().w(px(214.)).h(px(29.)).child(
        action(id, Op::Option(list), cx)
            .size_full()
            .px(px(9.))
            .bg(paint(BASE))
            .border_1()
            .border_color(paint(if selected { BLUE } else { 0x44474e }))
            .child(txt(name.to_owned(), 13., FG).flex_1())
            .child(ic("chevron-down", BLUE, 13.)),
    );
    if selected {
        let mut menu = col()
            .id("drop-prefs")
            .absolute()
            .top(px(32.))
            .left_0()
            .w(px(235.))
            .max_h(px(199.))
            .p(px(4.))
            .bg(paint(BASE))
            .occlude()
            .border_1()
            .border_color(paint(0x44474e))
            .rounded(px(7.))
            .shadow_lg()
            .overflow_y_scroll()
            .on_mouse_down_out(cx.listener(|s, _, w, cx| s.setting(Setting::Dismiss, w, cx)));
        for i in 0..if theme { 6 } else { d.fonts.len() } {
            let (label, op) = if theme {
                (THEMES[i], Theme(i))
            } else {
                (d.fonts[i].as_str(), Family(i))
            };
            if theme && i == 3 {
                menu = menu.child(
                    div()
                        .h(px(1.))
                        .flex_shrink_0()
                        .bg(paint(0x44474e))
                        .my(px(3.)),
                )
            }
            menu = menu.child(
                action(format!("choice{i}"), Op::Option(op), cx)
                    .px(px(8.))
                    .h(px(28.))
                    .w_full()
                    .when(label == name, |s| s.bg(paint(SEL)))
                    .when(theme, |s| {
                        s.child(
                            div()
                                .size(px(14.))
                                .rounded(px(3.))
                                .border_1()
                                .border_color(paint(SUB))
                                .bg(rgb(crate::appearance::mapped(i, PANEL))),
                        )
                    })
                    .child(txt(label.to_owned(), 12.5, FG).flex_1())
                    .when(label == name, |s| s.child(ic("check", BLUE, 14.))),
            );
        }
        container = container.child(deferred(menu));
    }
    container
}
fn swatch(i: usize, current: bool, cx: &C) -> Stateful<Div> {
    let c = |v| rgb(crate::appearance::mapped(i, v));
    let mut code = col()
        .flex_1()
        .p(px(8.))
        .gap(px(5.))
        .bg(c(PANEL))
        .rounded(px(4.));
    for (j, width) in [0.55, 0.85, 0.44, 0.7].into_iter().enumerate() {
        code = code.child(
            row()
                .gap(px(5.))
                .child(div().size(px(4.)).bg(c(SUB)).rounded_full())
                .child(
                    div()
                        .w(relative(width))
                        .h(px(3.))
                        .bg(c([BLUE, FG, GREEN, VIOLET][j]))
                        .rounded(px(2.)),
                ),
        );
    }
    action(format!("scheme{i}"), Op::Option(Setting::Theme(i)), cx)
        .flex_col()
        .gap(px(5.))
        .flex_1()
        .min_w_0()
        .p(px(4.))
        .h(px(100.))
        .child(
            row()
                .w_full()
                .h(px(64.))
                .rounded(px(7.))
                .bg(c(BASE))
                .border_color(paint(if current { 0x487ad6 } else { 0x44474e }))
                .border(px(if current { 2. } else { 1. }))
                .p(px(5.))
                .gap(px(4.))
                .child(
                    col()
                        .gap(px(6.))
                        .px(px(3.))
                        .child(div().size(px(7.)).rounded(px(2.)).bg(c(BLUE)))
                        .child(div().size(px(7.)).rounded(px(2.)).bg(c(SUB)))
                        .child(div().size(px(7.)).rounded(px(2.)).bg(c(TEAL))),
                )
                .child(code),
        )
        .child(txt(THEMES[i], 12., if current { BLUE } else { FG }))
}
fn sample(p: &Prefs, term: u8) -> Div {
    let c = |v| rgb(crate::appearance::mapped(p.theme, v));
    let mut box_ = col()
        .bg(c(PANEL))
        .border_1()
        .border_color(c(0x44474e))
        .p(px(14.))
        .rounded(px(6.))
        .gap(px(7.))
        .overflow_hidden();
    for (s, n, font, tint) in [
        ("Synora   /   Workspace", p.ui_size, p.family.clone(), FG),
        (
            "fn main() {",
            p.editor_size,
            crate::terminal::MONO.into(),
            BLUE,
        ),
        (
            "    println!(\"Hello, world!\");",
            p.editor_size,
            crate::terminal::MONO.into(),
            GREEN,
        ),
        ("}", p.editor_size, crate::terminal::MONO.into(), FG),
        (
            "dev@synora  ~  $  cargo run",
            term,
            crate::terminal::MONO.into(),
            TEAL,
        ),
    ] {
        box_ = box_.child(
            div()
                .whitespace_nowrap()
                .font_family(font)
                .text_color(c(tint))
                .text_size(px(n as f32))
                .line_height(px(n as f32 * 1.4))
                .child(s),
        )
    }
    box_
}
impl Desk {
    fn settings_ui(&self, w: &W, cx: &C) -> Div {
        let Some(d) = &self.settings else {
            return div();
        };
        if let Some(bg) = &d.bg {
            return self.background_ui(d, bg, w, cx);
        }
        let width = (f32::from(w.viewport_size().width) - 26.).min(890.);
        let height = (f32::from(w.viewport_size().height) - 24.).min(625.);
        let labels = ["Appearance", "Fonts & Sizes", "Editor", "Terminal", "Files"];
        let groups = [
            "Appearance & Behavior",
            "Appearance & Behavior",
            "Editor",
            "Tools",
            "Tools",
        ];
        let hints = [
            "color dark light image background theme menu icons",
            "font size text typeface",
            "lines numbers wrap font code",
            "font size zoom shell",
            "hidden tree folders",
        ];
        let q = d.filter.read(cx).value().trim().to_lowercase();
        let mut nav = col()
            .w(px((width * 0.266).min(236.)))
            .flex_shrink_0()
            .border_r_1()
            .border_color(paint(LINE))
            .gap(px(2.))
            .pt(px(5.))
            .child(
                div().mx(px(10.)).mb(px(10.)).child(
                    Field::new(&d.filter)
                        .prefix(ic("search", SUB, 14.))
                        .cleanable(true)
                        .h(px(29.)),
                ),
            );
        let mut last = "";
        for (i, label) in labels.into_iter().enumerate() {
            if !format!("{} {} {}", groups[i], label, hints[i])
                .to_lowercase()
                .contains(&q)
            {
                continue;
            }
            if last != groups[i] {
                nav = nav.child(
                    row()
                        .px(px(10.))
                        .h(px(29.))
                        .gap(px(6.))
                        .child(ic("chevron-down", FG, 13.))
                        .child(txt(groups[i], 13., FG).font_weight(FontWeight::MEDIUM)),
                );
                last = groups[i]
            }
            nav = nav.child(
                action(format!("page{i}"), Op::Option(Setting::Page(i)), cx)
                    .rounded_none()
                    .h(px(27.))
                    .w_full()
                    .pl(px(43.))
                    .when(i == d.page, |s| s.bg(paint(SEL)))
                    .child(txt(if i == 2 { "General" } else { label }, 13., FG)),
            );
        }
        if last.is_empty() {
            nav = nav.child(txt("No matching settings", 12., SUB).pl(px(14.)))
        }
        let mut pane = col().gap(px(12.)).py(px(6.)).px(px(19.)).flex_1().child(
            row()
                .h(px(26.))
                .gap(px(8.))
                .child(txt(groups[d.page], 13., FG).font_weight(FontWeight::SEMIBOLD))
                .child(ic("chevron-right", SUB, 13.))
                .child(
                    txt(
                        if d.page == 2 {
                            "General"
                        } else {
                            labels[d.page]
                        },
                        13.,
                        FG,
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                ),
        );
        let mut page = col().gap(px(11.)).pb(px(18.)).flex_shrink_0();
        let p = &d.p;
        let line = |label: &'static str| {
            row()
                .gap(px(9.))
                .h(px(31.))
                .flex_shrink_0()
                .child(txt(label, 13., FG).w(px(110.)))
        };
        let bg_btn = || {
            row()
                .gap(px(10.))
                .child(command(
                    "bg-image",
                    "Background Image…",
                    Op::Option(Setting::Wallpaper),
                    false,
                    cx,
                ))
                .when(d.pic.is_some(), |s| {
                    s.child(txt(
                        format!(
                            "{}   ·   {}%",
                            leaf(&p.background.path),
                            p.background.opacity
                        ),
                        12.,
                        SUB,
                    ))
                })
        };
        let sizes = |i: usize, v: u8| {
            row()
                .gap(px(8.))
                .child(stepper(i, v, cx))
                .child(txt("px", 12., SUB))
        };
        match d.page {
            0 => {
                page = page
                    .child(line("Theme").child(combo(d, true, cx)))
                    .child(
                        line("UI font")
                            .child(combo(d, false, cx))
                            .child(txt("Size", 13., SUB))
                            .child(stepper(0, p.ui_size, cx)),
                    )
                    .child(section("Color schemes"));
                for k in [0, 3] {
                    page = page.child(
                        row()
                            .gap(px(8.))
                            .children((k..k + 3).map(|i| swatch(i, i == p.theme, cx))),
                    )
                }
                page = page
                    .child(section("UI Options"))
                    .child(row().gap(px(20.)).child(check(
                        0,
                        "Display icons in menu items",
                        p.menu_icons,
                        cx,
                    )))
                    .child(bg_btn());
            }
            1 => {
                page = page
                    .child(
                        line("UI font")
                            .child(combo(d, false, cx))
                            .child(stepper(0, p.ui_size, cx)),
                    )
                    .child(line("Editor").child(sizes(1, p.editor_size)).child(txt(
                        crate::terminal::MONO,
                        12.,
                        SUB,
                    )))
                    .child(line("Terminal").child(sizes(2, d.term)).child(txt(
                        crate::terminal::MONO,
                        12.,
                        SUB,
                    )))
                    .child(section("Preview"))
                    .child(sample(p, d.term))
            }
            2 => {
                page = page
                    .child(line("Font size").child(sizes(1, p.editor_size)))
                    .child(check(2, "Show line numbers", p.lines, cx))
                    .child(check(3, "Soft-wrap long lines", p.wrap, cx))
                    .child(section("Background"))
                    .child(bg_btn())
                    .child(section("Preview"))
                    .child(sample(p, d.term))
            }
            3 => {
                page = page
                    .child(line("Font size").child(sizes(2, d.term)))
                    .child(txt(
                        "Ctrl + Plus / Minus to zoom. Ctrl + 0 to reset.",
                        12.,
                        SUB,
                    ))
                    .child(section("Background"))
                    .child(bg_btn())
                    .child(section("Preview"))
                    .child(sample(p, d.term))
            }
            _ => {
                page = page.child(section("File tree")).child(check(
                    1,
                    "Show hidden files and folders",
                    d.hidden,
                    cx,
                ))
            }
        }
        pane = pane.child(
            col()
                .id(("settings-panel", d.page))
                .flex_1()
                .overflow_y_scroll()
                .child(page),
        );
        let mut bar = foot()
            .child(
                action("restore-prefs", Op::Option(Setting::Defaults), cx)
                    .px(px(6.))
                    .h(px(27.))
                    .child(txt("Restore Defaults", 12., BLUE)),
            )
            .child(txt(d.error.clone(), 12., RED))
            .child(fill_space())
            .child(command(
                "prefs-ok",
                "OK",
                Op::Option(Setting::Accept),
                true,
                cx,
            ))
            .child(command("prefs-cancel", "Cancel", Op::Cancel, false, cx));
        bar = if d.changed(&self.config) {
            bar.child(command(
                "apply",
                "Apply",
                Op::Option(Setting::Apply),
                false,
                cx,
            ))
        } else {
            bar.child(
                row()
                    .rounded(px(5.))
                    .w(px(77.))
                    .h(px(29.))
                    .justify_center()
                    .border_1()
                    .border_color(paint(LINE))
                    .child(txt("Apply", 13., 0x777b84)),
            )
        };
        shade(
            frame("Settings  –  Synora", width, cx)
                .h(px(height))
                .child(div().flex().flex_1().min_h_0().child(nav).child(pane))
                .child(bar),
        )
    }
    fn background_ui(&self, d: &Draft, bg: &Background, w: &W, cx: &C) -> Div {
        let width = (f32::from(w.viewport_size().width) - 24.).min(675.);
        let height = (f32::from(w.viewport_size().height) - 20.).min(540.);
        let slider_w = width - 238.;
        let origin = (f32::from(w.viewport_size().width) - width) * 0.5 + 107.;
        let percent = move |x: Pixels| {
            Setting::Opacity(
                ((f32::from(x) - origin) * 100. / slider_w)
                    .round()
                    .clamp(0., 100.) as u8,
            )
        };
        let slider = row()
            .id("opacity")
            .relative()
            .w(px(slider_w))
            .h(px(28.))
            .mr(px(14.))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.setting(percent(e.position.x), w, cx)
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, w, cx| {
                if e.dragging() {
                    s.setting(percent(e.position.x), w, cx)
                }
            }))
            .child(
                row()
                    .w_full()
                    .h(px(4.))
                    .bg(paint(0x50535a))
                    .rounded_full()
                    .child(
                        div()
                            .h_full()
                            .bg(paint(0x487ad6))
                            .rounded_full()
                            .w(relative(bg.opacity as f32 / 100.)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(slider_w * bg.opacity as f32 / 100. - 6.))
                    .top(px(6.))
                    .w(px(13.))
                    .h(px(16.))
                    .rounded(px(3.))
                    .bg(paint(FG)),
            );
        let mut matrix = col().gap(px(2.));
        for r in 0..3 {
            let mut line = row().gap(px(2.));
            for c in 0..3 {
                let n = r * 3 + c;
                line = line.child(
                    action(format!("anchor{n}"), Op::Option(Setting::Align(n)), cx)
                        .size(px(21.))
                        .justify_center()
                        .rounded(px(2.))
                        .border_1()
                        .border_color(paint(0x44474e))
                        .when(bg.anchor == n, |s| s.bg(paint(SEL)).child(dot(BLUE))),
                )
            }
            matrix = matrix.child(line)
        }
        let mut modes = row().gap(px(5.));
        for (i, label) in ["Cover", "Fit", "Center", "Tile"].into_iter().enumerate() {
            let mut icon = row()
                .w(px(44.))
                .h(px(29.))
                .rounded(px(2.))
                .justify_center()
                .bg(paint(PANEL))
                .border_1()
                .border_color(paint(0x50535a))
                .overflow_hidden();
            for _ in 0..if i == 3 { 3 } else { 1 } {
                icon = icon.child(
                    div()
                        .w(px([42., 34., 15., 11.][i]))
                        .h(px([27., 18., 12., 11.][i]))
                        .mx(px(1.))
                        .rounded(px(2.))
                        .bg(paint(if i == bg.mode { BLUE } else { SUB })),
                )
            }
            modes = modes.child(
                action(format!("fit{i}"), Op::Option(Setting::Fit(i)), cx)
                    .flex_col()
                    .justify_center()
                    .w(px(80.))
                    .h(px(67.))
                    .border_1()
                    .border_color(paint(if bg.mode == i { 0x487ad6 } else { LINE }))
                    .when(i == bg.mode, |s| s.bg(paint(SEL)))
                    .child(icon)
                    .child(txt(label, 12., FG)),
            );
        }
        let mut example = col()
            .relative()
            .flex_1()
            .border_1()
            .border_color(paint(0x44474e))
            .rounded(px(5.))
            .overflow_hidden()
            .bg(paint(PANEL))
            .child(backdrop(d.test_pic.as_ref(), bg))
            .p(px(15.))
            .gap(px(6.))
            .font_family(crate::terminal::MONO);
        for (line, c) in [
            ("//  Workspace preview", SUB),
            ("use synora::Session;", VIOLET),
            ("", SUB),
            ("fn main() {", BLUE),
            ("    let host = Session::local();", FG),
            ("    println!(\"Connected to {}\", host.name());", GREEN),
            ("}", BLUE),
        ] {
            example = example.child(
                div()
                    .text_color(paint(c))
                    .text_size(px(13.))
                    .whitespace_nowrap()
                    .h(px(18.))
                    .flex_shrink_0()
                    .child(line),
            )
        }
        let attribute = |label| {
            row()
                .gap(px(8.))
                .h(px(31.))
                .flex_shrink_0()
                .child(txt(label, 13., FG).w(px(77.)))
        };
        let mut page = col()
            .flex_1()
            .gap(px(13.))
            .px(px(21.))
            .pt(px(8.))
            .pb(px(14.))
            .child(
                attribute("Image")
                    .child(fill_space().child(Field::new(&d.path).h(px(29.))))
                    .child(command(
                        "browse",
                        "Browse…",
                        Op::Option(Setting::Browse),
                        false,
                        cx,
                    ))
                    .child(btn(
                        "preview",
                        "refresh",
                        TEAL,
                        "Load preview   Enter",
                        Op::Option(Setting::Load),
                        cx,
                    )),
            )
            .child(
                attribute("Opacity")
                    .child(slider)
                    .child(stepper(3, bg.opacity, cx))
                    .child(txt("%", 12., SUB)),
            )
            .child(
                row()
                    .gap(px(7.))
                    .child(txt("Placement", 13., FG).w(px(77.)))
                    .child(modes)
                    .child(fill_space())
                    .child(matrix),
            )
            .child(
                row()
                    .gap(px(13.))
                    .child(txt("Apply to", 13., FG).w(px(68.)))
                    .child(
                        action("scope-full-app", Op::Option(Setting::Scope(0)), cx)
                            .h(px(28.))
                            .px(px(9.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(paint(if bg.scope == 0 { 0x487ad6 } else { LINE }))
                            .when(bg.scope == 0, |s| s.bg(paint(SEL)))
                            .child(txt("Full app", 12., FG)),
                    )
                    .child(
                        action("scope-workspace", Op::Option(Setting::Scope(1)), cx)
                            .h(px(28.))
                            .px(px(9.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(paint(if bg.scope == 1 { 0x487ad6 } else { LINE }))
                            .when(bg.scope == 1, |s| s.bg(paint(SEL)))
                            .child(txt("Workspace", 12., FG)),
                    ),
            )
            .when(bg.scope == 1, |page| {
                page.child(
                    row()
                        .gap(px(13.))
                        .child(txt("Show in", 13., FG).w(px(68.)))
                        .child(check(4, "Editor", bg.editor, cx))
                        .child(check(5, "Terminal", bg.terminal, cx))
                        .child(check(6, "Empty frame", bg.empty, cx)),
                )
            })
            .child(example);
        if d.loading || !d.error.is_empty() {
            page = page.child(txt(
                if d.loading {
                    "Loading preview…".into()
                } else {
                    d.error.clone()
                },
                12.,
                if d.loading { SUB } else { RED },
            ))
        }
        let bar = foot()
            .child(command(
                "set-bg",
                if d.test_pic.is_some() {
                    "Set Background"
                } else {
                    "Preview Image"
                },
                Op::Option(if d.test_pic.is_some() {
                    Setting::SetImage
                } else {
                    Setting::Load
                }),
                true,
                cx,
            ))
            .child(command("bg-cancel", "Cancel", Op::Cancel, false, cx))
            .child(command(
                "clear-bg",
                "Clear and Close",
                Op::Option(Setting::Clear),
                false,
                cx,
            ));
        shade(
            frame("Background Image", width, cx)
                .h(px(height))
                .child(page)
                .child(bar),
        )
    }
}
#[cfg(test)]
#[::core::prelude::v1::test]
fn settings_compatibility() {
    let mut cfg: Config =
        serde_json::from_str(r#"{"profiles":[],"font_size":18,"hidden":true}"#).unwrap();
    assert_eq!(cfg.appearance, Prefs::default());
    assert_eq!(cfg.font_size, 18);
    assert!(cfg.hidden);
    cfg.appearance.background = Background {
        path: "C:\\ảnh.png".into(),
        anchor: 7,
        opacity: 32,
        mode: 3,
        editor: false,
        ..Default::default()
    };
    cfg.appearance.theme = 5;
    cfg.appearance.family = "Segoe UI".into();
    cfg.appearance.ui_size = 15;
    let parsed: Config = serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
    assert_eq!(parsed.appearance, cfg.appearance);
    let info = build_info().join("\n");
    for word in [
        env!("SYNORA_PROFILE"),
        env!("SYNORA_TARGET"),
        env!("SYNORA_REV"),
        env!("SYNORA_COMPILER"),
        env!("SYNORA_BUILT"),
        env!("CARGO_PKG_VERSION"),
    ] {
        assert!(info.contains(word))
    }
}

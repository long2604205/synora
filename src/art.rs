use gpui::*;
use gpui_component::{Theme, ThemeMode};
use std::borrow::Cow;
pub struct Assets;
impl AssetSource for Assets {
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let icon = path.trim_start_matches("icons/").trim_end_matches(".svg");
        if path == "synora.png" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/synora.png"
            ))));
        }
        if path == "synora.ico" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/synora.ico"
            ))));
        }
        if icon == "synora" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/synora.svg"
            ))));
        }
        let d = match icon {
            "windows" => "M3 5l18-2v18L3 19ZM11 5v14M4 12h16",
            "stop" => "M5 5h14v14H5Z",
            "logo" => "M3 18 10 5l3 6 2-4 6 11H3Zm5 0 4-6m-2 6 3-5",
            "square-terminal" | "terminal" => "M3 4h18v16H3z M7 9l3 3-3 3m6 0h4",
            "shell" => "m5 6 6 6-6 6m8 0h6",
            "monitor" => "M4 4h16q1 0 1 1v11H3V5q0-1 1-1M12 16v4m-5 0h10M7 8l2 2-2 2m5 0h3",
            "server" => {
                "M4 3h16q1 0 1 1v6H3V4q0-1 1-1m0 11h16q1 0 1 1v6H3v-6q0-1 1-1M7 6.5h.5M7 17.5h.5M12 10v4"
            }
            "folder" | "folder-closed" => {
                "M2 6q0-1 1-1h6l2 2h10q1 0 1 1v10q0 1-1 1H3q-1 0-1-1Z M3 10h18"
            }
            "folder-open" => "M2 18V5h7l2 2h9v3M3 19l3-9h16l-3 9Z",
            "newdir" => "M2 18V5h7l2 2h10v5M2 18h10m5-5v8m-4-4h8",
            "newfile" => "M13 21H5V3h9l5 5v4m-6-9v6h6m-1 5v7m-3.5-3.5h7",
            "file" => "M5 3h9l5 5v13H5zm8 0v6h6m-10 4h6m-6 4h4",
            "code" => "M7 7l-5 5 5 5M17 7l5 5-5 5M14 4l-4 16",
            "save" => "M4 3h13l4 4v14H3V3h1zm3 0v6h9V3m-9 18v-8h10v8",
            "home" => "m2 11 10-9 10 9m-17-2v12h5v-7h4v7h5V9",
            "edit" => "M4 16 16 4l4 4L8 20l-5 1zM13 7l4 4",
            "refresh" => "M20 10A8.25 8.25 0 1 0 19 16m1-12v6h-6",
            "chevron-right" => "m9 5 7 7-7 7",
            "chevron-left" => "m15 5-7 7 7 7",
            "chevron-down" => "m5 9 7 7 7-7",
            "chevron-up" => "m5 15 7-7 7 7",
            "arrow-up" => "M12 21V3M5 10l7-7 7 7",
            "arrow-down" => "M12 3v18m-7-7 7 7 7-7",
            "arrow-left" => "M21 12H3m7-7-7 7 7 7",
            "arrow-right" => "M3 12h18m-7-7 7 7-7 7",
            "upload" => "M12 16V3m-6 6 6-6 6 6M3 16v5h18v-5",
            "download" => "M12 3v13m-6-6 6 6 6-6M3 16v5h18v-5",
            "check" => "m4 12 5 5L20 6",
            "plus" => "M5 12h14M12 5v14",
            "minus" => "M5 12h14",
            "close" | "window-close" => "M5 5l14 14M19 5 5 19",
            "window-minimize" => "M4 12h16",
            "window-maximize" => "M5 5h14v14H5Z",
            "window-restore" => "M4 8h12v12H4ZM8 7V4h12v12h-3",
            "lock" => "M6 10h12q2 0 2 2v9H4v-9q0-2 2-2M7 10V7a5 5 0 0 1 10 0v3m-5 4v3",
            "key" => "M13 9a5 5 0 1 1 2 4l-8 8H3v-4l3-3h3v-3zM17 7h.1",
            "picture" => {
                "M3 4h18v16H3zM3 17l6-6 5 5 3-3 4 4M17 8.5a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0"
            }
            "play" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M10 8l6 4-6 4Z",
            "archive" => "M3 4h18v5H3zM5 9v11h14V9M10 13h4",
            "search" => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6",
            "cpu" => {
                "M5 5h14v14H5ZM9 9h6v6H9zM9 2v3m6-3v3m0 14v3m-6-3v3M2 9h3m-3 6h3m14 0h3m-3-6h3"
            }
            "ram" => "M2 6h20v11H2Zm4 4v3m4-3v3m4-3v3m4-3v3M6 17v2m4-2v2m4-2v2m4-2v2",
            "disk" => "M2 14l4-9h12l4 9v5H2zM3 14h18m-15 2.5h1m3 0h1",
            "activity" => "M2 12h4l4-9 4 18 4-9h4",
            "clock" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l4 2",
            "user" => "M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M4 21q0-7 8-7t8 7",
            "settings" => {
                "M4 6h7m4 0h5M4 12h2m4 0h10M4 18h9m4 0h3M15 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M10 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0"
            }
            "panel" => "M3 4h18v16H3Zm6 0v16",
            "split" => "M3 4h18v16H3zM3 13h18",
            "copy" => "M9 9h12v12H9zM5 15H3V3h12v2",
            "eye" | "eye-off" => "M2 12Q12-4 22 12 12 28 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
            "trash" => "M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15m-8 5v5m4-5v5",
            "power" => "M12 3v9M7 6a8 8 0 1 0 10 0",
            "help" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M9 9a3 3 0 1 1 4 3l-1 1v1m0 3h.1",
            "more" | "ellipsis" => "M5 12h1m6 0h1m6 0h1",
            "wsl" => "M12 3 3 8l9 5 9-5-9-5ZM3 12l9 5 9-5M3 16l9 5 9-5",
            "expand" => "m6 9 6-6 6 6M6 15l6 6 6-6",
            "continue" => "M6 4v16l13-8Z",
            "collapse" => "m6 3 6 6 6-6M6 21l6-6 6 6",
            _ => "M5 12h14",
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="{d}" stroke="white" stroke-width="1.75" stroke-linejoin="round" stroke-linecap="round" fill="none"/></svg>"#).into_bytes())))
    }
}
pub fn ic(name: &'static str, color: u32, n: f32) -> Svg {
    svg()
        .path(name)
        .size(px(n))
        .flex_shrink_0()
        .text_color(crate::appearance::paint(color))
}
pub fn setup(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/Inter-Regular.otf")),
        Cow::Borrowed(include_bytes!("../assets/Inter-Medium.otf")),
        Cow::Borrowed(include_bytes!("../assets/Inter-SemiBold.otf")),
        Cow::Borrowed(include_bytes!("../assets/JetBrainsMonoNL-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/JetBrainsMonoNL-Bold.ttf")),
    ];
    let _ = cx.text_system().add_fonts(fonts);
    gpui_component::init(cx);
}
pub fn apply(p: &crate::appearance::Prefs, cx: &mut App) {
    crate::appearance::use_prefs(p);
    let light = crate::appearance::light();
    Theme::change(
        if light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        },
        None,
        cx,
    );
    let t = Theme::global_mut(cx);
    t.font_family = p.family.clone().into();
    t.mono_font_family = crate::terminal::MONO.into();
    t.font_size = px(p.ui_size as f32);
    t.mono_font_size = px(p.editor_size as f32);
    t.background = crate::appearance::paint(0x191a1c).into();
    t.title_bar = crate::appearance::paint(0x26282c).into();
    t.title_bar_border = t.title_bar;
    t.foreground = crate::appearance::paint(0xd0d2d8).into();
    t.input = crate::appearance::paint(0x45484f).into();
    t.border = crate::appearance::paint(0x393b40).into();
    t.caret = crate::appearance::paint(0x94b9ff).into();
    t.ring = crate::appearance::paint(0x4776bd).into();
    t.selection = crate::appearance::paint(0x334f78).into();
    t.primary = crate::appearance::paint(0x3a72cc).into();
    let style = &mut std::sync::Arc::make_mut(&mut t.highlight_theme).style;
    style.editor_active_line = Some(crate::appearance::paint(0x25282d).into());
    style.editor_line_number = Some(crate::appearance::paint(0x747985).into());
    style.editor_active_line_number = Some(crate::appearance::paint(0xb9c6df).into());
    style.editor_background = Some(gpui::transparent_black());
    let token = |v: &str| serde_json::from_value(serde_json::json!({"color":v})).ok();
    let s = &mut style.syntax;
    if light {
        s.keyword = token("#0033b3");
        s.function = token("#00627a");
        s.string = token("#067d17");
        s.number = token("#1750eb");
        s.boolean = token("#0033b3");
        s.type_ = token("#202d42");
        s.property = token("#871094");
        s.comment = token("#73777e");
        s.variable = token("#282932");
        s.constructor = token("#624648");
        s.attribute = token("#785410");
        s.constant = token("#871094");
        return;
    }
    s.keyword = token("#cf8e6d");
    s.function = token("#68a7e7");
    s.string = token("#6aab73");
    s.number = token("#2aacb8");
    s.boolean = token("#cf8e6d");
    s.type_ = token("#bcbec4");
    s.property = token("#c77dbb");
    s.comment = token("#81858e");
    s.variable = token("#bcbec4");
    s.constructor = token("#b8c9ea");
    s.attribute = token("#bbb529");
    s.constant = token("#c77dbb");
}

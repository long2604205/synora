// Right-click actions are built from the target under the pointer, not the
// currently focused terminal. Main menus and context menus share one renderer.
const CONTEXT: usize = 9;
struct Popup {
    anchor: Point<Pixels>,
    items: Vec<Entry>,
}
impl Popup {
    fn origin(&self, viewport: Size<Pixels>, width: f32) -> (f32, f32) {
        let height: f32 = 10.
            + self
                .items
                .iter()
                .map(|i| if i.op.is_some() { 23. } else { 7. })
                .sum::<f32>();
        let x = f32::from(self.anchor.x);
        let y = f32::from(self.anchor.y);
        let max_x = f32::from(viewport.width) - width - 5.;
        let max_y = f32::from(viewport.height) - height - 6.;
        let x = if x + 2. <= max_x {
            x + 2.
        } else {
            x - width - 2.
        };
        let y = if y + 2. <= max_y {
            y + 2.
        } else {
            y - height - 2.
        };
        let min = gpui::synora_frame::HEIGHT;
        (x.clamp(5., max_x.max(5.)), y.clamp(min, max_y.max(min)))
    }
}
impl Desk {
    fn popup_at(&mut self, e: &MouseDownEvent, items: Vec<Entry>, cx: &mut C) {
        cx.stop_propagation();
        self.menu_item = None;
        self.menu = Some(CONTEXT);
        self.popup = Some(Popup {
            anchor: e.position,
            items,
        });
        cx.notify()
    }
    fn session_popup(&mut self, e: &MouseDownEvent, profile: Option<Profile>, cx: &mut C) {
        let a = Entry::new;
        let line = Entry::line;
        let mut items = vec![];
        if let Some(p) = profile {
            self.chosen = Some(p.clone());
            let live = self.tabs.iter().position(|t| t.p == p);
            let saved = self
                .config
                .profiles
                .iter()
                .position(|v| v == &p && v.kind == Kind::Ssh);
            match live {
                Some(i) if !self.tabs[i].ended => {
                    items.push(a("terminal", TEAL, "Switch to Terminal", "", Op::Select(i)))
                }
                _ if p.kind != Kind::Ssh || saved.is_some() => items.push(a(
                    "terminal",
                    GREEN,
                    if live.is_some() {
                        "Reconnect"
                    } else if p.kind == Kind::Ssh {
                        "Connect…"
                    } else {
                        "Open Terminal"
                    },
                    "",
                    Op::Activate(p.clone()),
                )),
                _ => {}
            }
            if let Some(i) = live {
                items.push(a("close", SUB, "Close Session", "", Op::Close(i)));
            }
            items.push(line());
            if let Some(i) = saved {
                items.push(a("edit", BLUE, "Edit Session…", "", Op::Edit(i)));
                items.push(a(
                    "copy",
                    VIOLET,
                    "Duplicate Session…",
                    "",
                    Op::Duplicate(i),
                ));
            }
            let (label, value) = match p.kind {
                Kind::Ssh => ("Copy Address", p.detail()),
                Kind::Local => ("Copy Home Path", home()),
                Kind::Wsl => ("Copy WSL Path", p.display_path("/")),
            };
            items.push(a("copy", BLUE, label, "", Op::CopyText(value)));
            if let Some(i) = saved {
                items.push(line());
                items.push(a("trash", RED, "Remove Session…", "", Op::Remove(i)));
            }
            items.push(line());
        }
        items.push(a(
            "server",
            TEAL,
            "New SSH Session…",
            "Ctrl+Shift+N",
            Op::Profile,
        ));
        items.push(a(
            "refresh",
            TEAL,
            "Refresh WSL Distributions",
            "F5",
            Op::Scan,
        ));
        self.popup_at(e, items, cx)
    }
    fn file_popup(&mut self, e: &MouseDownEvent, target: Option<Node>, cx: &mut C) {
        let a = Entry::new;
        let line = Entry::line;
        let Some(t) = self.tabs.get_mut(self.active) else {
            return;
        };
        t.selected = target.as_ref().map(|n| n.path.clone()).unwrap_or_default();
        let mut items = Vec::new();
        if let Some(n) = &target {
            if n.dir {
                let open = t.expanded.contains(&n.path);
                items.push(a(
                    if open {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    TEAL,
                    if open {
                        "Collapse Folder"
                    } else {
                        "Expand Folder"
                    },
                    "",
                    Op::Choose(n.clone()),
                ));
                items.push(a(
                    "folder-open",
                    GOLD,
                    "Open as Root",
                    "",
                    Op::Go(n.path.clone()),
                ));
                items.push(a(
                    "expand",
                    SUB,
                    "Expand All Under Folder",
                    "",
                    Op::Expand(Some(n.path.clone())),
                ));
            } else {
                items.push(a("code", BLUE, "Open in Editor", "", Op::Choose(n.clone())));
                items.push(a(
                    "folder-open",
                    GOLD,
                    "Open Containing Folder",
                    "",
                    Op::Go(files::parent(&n.path, t.local())),
                ));
                items.push(a("download", TEAL, "Download…", "", Op::Download));
            }
            items.push(line());
        }
        if target.as_ref().is_none_or(|n| n.dir) {
            items.push(a("newfile", BLUE, "New File…", "", Op::New(false)));
            items.push(a("newdir", GOLD, "New Folder…", "", Op::New(true)));
            items.push(a("upload", TEAL, "Upload Here…", "", Op::Upload));
            items.push(line());
        }
        if let Some(n) = target {
            items.push(a("copy", SUB, "Copy Name", "", Op::CopyText(n.name)));
            items.push(a(
                "copy",
                BLUE,
                "Copy Path",
                "",
                Op::CopyText(t.p.display_path(&n.path)),
            ));
            items.push(a("edit", VIOLET, "Rename…", "", Op::Rename));
            items.push(line());
            items.push(a(
                "trash",
                RED,
                if n.dir {
                    "Delete Empty Folder…"
                } else {
                    "Delete File…"
                },
                "",
                Op::Delete(n.dir),
            ));
        } else {
            items.push(a("copy", BLUE, "Copy Root Path", "", Op::CopyPath));
            items.push(a("folder-open", TEAL, "Open Folder…", "Ctrl+O", Op::Path));
            items.push(a("refresh", TEAL, "Refresh", "", Op::Refresh));
            items.push(line());
            items.push(a("expand", SUB, "Expand All", "", Op::Expand(None)));
            items.push(a("collapse", SUB, "Collapse All", "", Op::Collapse));
            items.push(a(
                if self.config.hidden { "check" } else { "eye" },
                TEAL,
                "Show Hidden Files",
                "",
                Op::Hidden,
            ));
        }
        self.popup_at(e, items, cx)
    }
    fn doc_popup(&mut self, e: &MouseDownEvent, index: usize, cx: &mut C) {
        let t = self.tab();
        let d = &t.docs[index];
        let a = Entry::new;
        let mut items = vec![a(
            "file",
            BLUE,
            if d.editable() {
                "Show Editor"
            } else {
                "Show Preview"
            },
            "",
            Op::Doc(index),
        )];
        if t.doc == Some(index) && d.editable() {
            items.push(a("save", VIOLET, "Save", "Ctrl+S", Op::Save))
        }
        items.push(a(
            "copy",
            BLUE,
            "Copy Path",
            "",
            Op::CopyText(t.p.display_path(&d.path)),
        ));
        items.push(Entry::line());
        items.push(a("close", SUB, "Close File", "", Op::CloseDoc(index)));
        self.popup_at(e, items, cx)
    }
}

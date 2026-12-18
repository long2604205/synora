fn zoom_key(k: &str) -> Option<i8> {
    match k {
        "=" | "+" | "plus" | "equal" | "add" | "kp_add" | "numpadadd" => Some(1),
        "-" | "_" | "minus" | "subtract" | "kp_subtract" | "numpadsubtract" => Some(-1),
        "0" | "kp_0" => Some(0),
        _ => None,
    }
}
fn next_size(size: u8, n: i8) -> u8 {
    if n == 0 {
        14
    } else {
        size.saturating_add_signed(n).clamp(9, 36)
    }
}
impl Desk {
    fn pdf(&mut self, page: u32, w: &mut W, cx: &mut C) {
        let Some(i) = self.tab().doc else { return };
        let d = &self.tab().docs[i];
        if page >= d.preview.pages || page == d.preview.page {
            return;
        }
        let id = d.editor.entity_id();
        let bytes = d.original.clone();
        cx.spawn_in(w, async move |desk, cx| {
            let page_result = cx
                .background_executor()
                .spawn(async move { preview::pdf_page(&bytes, page) })
                .await;
            let _ = desk.update_in(cx, |s, w, cx| {
                for t in &mut s.tabs {
                    if let Some(d) = t.docs.iter_mut().find(|d| d.editor.entity_id() == id) {
                        match page_result {
                            Ok((img, _)) => {
                                if let Some(old) = d.preview.image.replace(img) {
                                    cx.drop_image(old.pixels, Some(w))
                                }
                                d.preview.page = page;
                            }
                            Err(e) => t.note(format!("Cannot render page. {e}"), true),
                        }
                        cx.notify();
                        break;
                    }
                }
            });
        })
        .detach()
    }
    fn zoom(&mut self, n: i8, cx: &mut C) {
        if let Some(i) = self.tab().doc {
            let d = &mut self.now().docs[i];
            if matches!(d.preview.view, View::Image) {
                d.zoom = if n == 0 {
                    0
                } else {
                    (if d.zoom == 0 { 100 } else { d.zoom })
                        .saturating_add_signed(n as i16 * 10)
                        .clamp(10, 400)
                };
                return;
            }
            self.config.appearance.editor_size = next_size(self.config.appearance.editor_size, n);
        } else {
            self.config.font_size = next_size(self.config.font_size, n)
        }
        self.persist();
        cx.notify()
    }
    fn switch_view(&mut self, w: &mut W, cx: &mut C) {
        let Some(i) = self.tab().doc else { return };
        let d = &mut self.now().docs[i];
        if d.dirty {
            self.now().note("Save changes before previewing.", true);
            return;
        }
        if d.editable() && preview::ext(&d.path) == "svg" {
            if let Ok(pic) = preview::picture(&d.original, true, false) {
                if let Some(prev) = d.preview.image.replace(pic) {
                    cx.drop_image(prev.pixels, Some(w))
                }
            } else {
                self.now().note("Invalid or unsupported SVG", true);
                return;
            }
        }
        d.preview.view = match d.preview.view {
            View::Image if d.preview.encoding.is_some() => View::Source,
            View::Hex if matches!(preview::external(&d.path), Some("Audio" | "Video")) => {
                View::Media
            }
            View::Hex if !d.preview.lines.is_empty() => View::Lines,
            _ if d.preview.image.is_some() && !matches!(d.preview.view, View::Image) => View::Image,
            _ => View::Hex,
        };
        self.refocus(w, cx)
    }
    fn launch_viewer(
        &mut self,
        doc: EntityId,
        path: std::path::PathBuf,
        local: bool,
        internal: bool,
        _w: &mut W,
        cx: &mut C,
    ) {
        let Some(d) = self
            .tabs
            .get(self.active)
            .and_then(|t| t.doc.map(|i| &t.docs[i]))
        else {
            if !local {
                let _ = std::fs::remove_file(path);
            }
            return;
        };
        if d.editor.entity_id() != doc {
            if !local {
                let _ = std::fs::remove_file(path);
            }
            return;
        }
        if internal {
            #[cfg(windows)]
            match crate::media::Player::new(doc, path.clone(), local, _w) {
                Ok(player) => self.player = Some(Rc::new(player)),
                Err(e) => {
                    if !local {
                        let _ = std::fs::remove_file(path);
                    }
                    self.now().note(format!("{e}. Try the default app."), true)
                }
            }
        } else {
            cx.open_with_system(&path);
            if !local {
                self.now().note(
                    "Opened a local copy in data/previews. Changes stay local.",
                    false,
                )
            }
        }
    }
    fn open_external(&mut self, internal: bool, w: &mut W, cx: &mut C) {
        let Some(i) = self.tab().doc else { return };
        let d = &self.tab().docs[i];
        if preview::external(&d.path).is_none() {
            return;
        }
        if internal && !matches!(d.preview.view, View::Media) {
            return;
        }
        let doc = d.editor.entity_id();
        if self.tab().local() {
            self.launch_viewer(doc, Path::new(&d.path).into(), true, internal, w, cx);
            return;
        }
        if d.preview.partial {
            return;
        }
        let ext = preview::ext(&d.path);
        let data = d.original.clone();
        let dir = crate::backend::data_dir().join("previews");
        cx.spawn_in(w, async move |desk, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    use std::{fs, io::Write};
                    fs::create_dir_all(&dir)?;
                    let nonce = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos();
                    let path = dir.join(format!("preview-{nonce}.{ext}"));
                    let mut f = fs::File::create_new(&path)?;
                    if let Err(e) = f.write_all(&data) {
                        drop(f);
                        let _ = fs::remove_file(path);
                        return Err(e);
                    }
                    Ok::<_, std::io::Error>(path)
                })
                .await;
            let _ = desk.update_in(cx, |s, w, cx| {
                match result {
                    Ok(path) => s.launch_viewer(doc, path, false, internal, w, cx),
                    Err(e) => s.message = Some(e.to_string()),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn viewer(&self, d: &Doc, cx: &C) -> Div {
        let fs = self.config.appearance.editor_size as f32;
        let mut body = col().flex_1().relative().overflow_hidden();
        let mut status = row()
            .h(px(27.))
            .px(px(11.))
            .flex_shrink_0()
            .gap(px(13.))
            .bg(paint(0x202125))
            .child(txt(self.tab().p.display_path(&d.path), 11.5, SUB).flex_1());
        let a = &d.preview;
        if let Some(pic) = &a.image {
            let label = if d.editable() {
                "Preview"
            } else if a.encoding.is_some() {
                "Source"
            } else if matches!(a.view, View::Hex) {
                "Image"
            } else {
                "Hex"
            };
            status = status.child(
                action("image-mode", Op::SwitchView, cx)
                    .px(px(6.))
                    .h(px(21.))
                    .child(txt(label, 12., BLUE)),
            );
            if matches!(a.view, View::Image) {
                if a.pages > 0 {
                    status = status
                        .child(btn(
                            "pdf-prev",
                            "chevron-left",
                            SUB,
                            "Previous page",
                            Op::Pdf(a.page.saturating_sub(1)),
                            cx,
                        ))
                        .child(txt(format!("{} / {}", a.page + 1, a.pages), 12., FG))
                        .child(btn(
                            "pdf-next",
                            "chevron-right",
                            SUB,
                            "Next page",
                            Op::Pdf(a.page + 1),
                            cx,
                        ));
                }
                let mut area = div()
                    .id("image-area")
                    .absolute()
                    .inset_0()
                    .overflow_scroll();
                if d.zoom == 0 {
                    if pic.pixels.frame_count() == 1 {
                        area = area.child(backdrop(
                            Some(pic),
                            &Background {
                                mode: 1,
                                opacity: 100,
                                ..Default::default()
                            },
                        ));
                    } else {
                        area = area.child(
                            img(pic.pixels.clone())
                                .id("animation")
                                .absolute()
                                .size_full()
                                .max_h_full()
                                .max_w_full()
                                .object_fit(ObjectFit::Contain),
                        );
                    }
                } else {
                    let scale = d.zoom as f32 / 100.;
                    area = area.child(
                        div()
                            .flex()
                            .justify_center()
                            .items_center()
                            .min_w_full()
                            .min_h_full()
                            .w(px(pic.width as f32 * scale))
                            .h(px(pic.height as f32 * scale))
                            .child(
                                img(pic.pixels.clone())
                                    .id("scaled-image")
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                    );
                }
                body = body.child(area);
                status = status
                    .child(txt(a.label.clone(), 12., SUB))
                    .child(btn("img-minus", "minus", SUB, "Zoom out", Op::Zoom(-1), cx))
                    .child(action("fit", Op::Zoom(0), cx).child(txt(
                        if d.zoom == 0 {
                            "Fit".into()
                        } else {
                            format!("{}%", d.zoom)
                        },
                        12.,
                        BLUE,
                    )))
                    .child(btn("img-plus", "plus", SUB, "Zoom in", Op::Zoom(1), cx));
            }
        }
        if d.editable() {
            let pos = d.editor.read(cx).cursor_position();
            body = body.child(self.wall(0)).pt(px(5.)).child(
                Field::new(&d.editor)
                    .font_family(crate::terminal::MONO)
                    .text_size(px(fs))
                    .line_height(px((fs * 1.52).round()))
                    .appearance(false)
                    .bordered(false)
                    .w_full()
                    .h_full(),
            );
            status = status
                .child(txt(
                    format!("{}:{}", pos.line + 1, pos.character + 1),
                    11.5,
                    SUB,
                ))
                .child(txt(d.lang.clone(), 11.5, BLUE))
                .child(txt(if d.crlf { "CRLF" } else { "LF" }, 11.5, SUB))
                .child(txt(a.encoding.unwrap().label(), 11.5, SUB))
                .child(txt(format!("{fs} px"), 11.5, SUB));
        } else if matches!(a.view, View::Media) {
            let available = !a.partial || self.tab().local();
            let controls = bar()
                .border_b_1()
                .border_color(paint(LINE))
                .child(ic("play", TEAL, 15.))
                .child(txt(a.label.clone(), 12., FG))
                .child(fill_space())
                .child(
                    action("media-hex", Op::SwitchView, cx)
                        .px(px(7.))
                        .child(txt("Hex", 12., BLUE)),
                )
                .when(available, |s| {
                    s.child(
                        action("app", Op::External, cx)
                            .px(px(9.))
                            .h(px(25.))
                            .child(txt(
                                if self.tab().local() {
                                    "Open in default app"
                                } else {
                                    "Open local copy…"
                                },
                                12.,
                                FG,
                            )),
                    )
                });
            body = body.child(controls);
            let center = col()
                .items_center()
                .justify_center()
                .flex_1()
                .gap(px(13.))
                .child(ic("play", TEAL, 50.))
                .child(txt(leaf(&d.path).to_owned(), 16., FG).font_weight(FontWeight::MEDIUM))
                .child(txt(
                    if a.partial {
                        "Partial preview".into()
                    } else {
                        format!(
                            "{}   ·   {} bytes",
                            preview::ext(&d.path).to_uppercase(),
                            d.original.len()
                        )
                    },
                    12.,
                    SUB,
                ));
            #[cfg(windows)]
            if let Some(player) = self.player.clone() {
                let hidden = self.modal.is_some() || self.menu.is_some();
                body = body.child(
                    div().flex_1().min_h_0().child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, w, _| {
                                if !hidden {
                                    player.place(bounds, w.scale_factor())
                                }
                            },
                        )
                        .size_full(),
                    ),
                );
                status = status.child(action("stop-player", Op::Play, cx).child(txt(
                    "Close player",
                    12.,
                    BLUE,
                )))
            } else {
                body = body.child(center.when(available, |s| {
                    s.child(command("play", "Play in Synora", Op::Play, true, cx))
                        .child(txt(
                            "Playback depends on installed Windows codecs.",
                            12.,
                            SUB,
                        ))
                }));
            }
            #[cfg(not(windows))]
            {
                body = body.child(center.when(available, |s| {
                    s.child(command(
                        "play",
                        "Open in default app",
                        Op::External,
                        true,
                        cx,
                    ))
                }));
            }
        } else if !matches!(a.view, View::Image) {
            let hex = matches!(a.view, View::Hex);
            let count = if hex {
                d.original.len().div_ceil(16)
            } else {
                a.lines.len()
            };
            let mut bar = bar()
                .border_b_1()
                .border_color(paint(LINE))
                .child(ic("file", BLUE, 16.))
                .child(txt(a.label.clone(), 12.5, FG))
                .child(txt(format!("   {} bytes", d.original.len()), 12., SUB))
                .when(a.partial, |s| s.child(txt("Partial preview", 12., GOLD)))
                .child(fill_space());
            if !a.lines.is_empty() || matches!(preview::external(&d.path), Some("Audio" | "Video"))
            {
                bar = bar.child(action("hex-mode", Op::SwitchView, cx).px(px(7.)).child(txt(
                    if hex { "Preview" } else { "Hex" },
                    12.,
                    BLUE,
                )))
            }
            if preview::external(&d.path).is_some() && (!a.partial || self.tab().local()) {
                bar = bar.child(
                    action("app", Op::External, cx)
                        .px(px(9.))
                        .h(px(25.))
                        .bg(paint(OVER))
                        .child(ic("folder-open", TEAL, 14.))
                        .child(txt(
                            if self.tab().local() {
                                "Open in default app"
                            } else {
                                "Open local copy…"
                            },
                            12.,
                            FG,
                        )),
                );
            }
            let doc_id = d.editor.entity_id();
            let list = uniform_list(
                SharedString::from(format!("preview-{doc_id:?}-{hex}")),
                count,
                cx.processor(move |s, range: std::ops::Range<usize>, _, _| {
                    let target = s
                        .tabs
                        .get(s.active)
                        .and_then(|t| t.docs.iter().find(|d| d.editor.entity_id() == doc_id));
                    range
                        .map(|i| {
                            let label = target
                                .map(|d| {
                                    if hex {
                                        preview::hex(&d.original, i)
                                    } else {
                                        d.preview.lines.get(i).cloned().unwrap_or_default()
                                    }
                                })
                                .unwrap_or_default();
                            div()
                                .font_family(crate::terminal::MONO)
                                .text_size(px(fs))
                                .line_height(px(fs * 1.55))
                                .h(px(fs * 1.55))
                                .whitespace_nowrap()
                                .pl(px(13.))
                                .child(label)
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .size_full();
            body = body.child(bar).child(
                div()
                    .id("bytes-scroll")
                    .overflow_x_scroll()
                    .flex_1()
                    .min_h_0()
                    .py(px(6.))
                    .child(
                        div()
                            .h_full()
                            .min_w_full()
                            .w(px(fs * if hex { 51. } else { 160. }))
                            .child(list),
                    ),
            );
            status = status
                .child(txt(
                    if hex { "Hex  ·  ASCII" } else { "Preview" },
                    12.,
                    BLUE,
                ))
                .child(txt("Read only", 12., SUB))
                .child(txt(format!("{fs} px"), 12., SUB))
        }
        col().flex_1().child(body).child(status)
    }
}
#[cfg(test)]
#[::core::prelude::v1::test]
fn zoom_bindings_are_bounded_and_reset() {
    for k in ["=", "+", "kp_add", "add"] {
        assert_eq!(zoom_key(k), Some(1))
    }
    for k in ["-", "_", "kp_subtract", "subtract"] {
        assert_eq!(zoom_key(k), Some(-1))
    }
    assert_eq!(zoom_key("s"), None);
    assert_eq!(next_size(9, -1), 9);
    assert_eq!(next_size(36, 1), 36);
    assert_eq!(next_size(27, 0), 14)
}

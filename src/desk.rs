use crate::appearance::{Background, Prefs, THEMES, paint, scaled};
use crate::preview::{self, Picture, Prepared, View};
use crate::{
    art::ic,
    backend::{Config, Event, Kind, Link, Profile, Secret, home},
    files::{self, Job, Node, leaf},
    metrics::{Metrics, rate},
    terminal::Terminal,
};
use async_channel::Sender;
use gpui::{prelude::*, *};
use gpui_component::{
    highlighter::Language,
    input::{Input as Field, InputEvent, InputState},
    tooltip::Tooltip,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

type W = Window;
type C<'a> = Context<'a, Desk>;
type Edit = Entity<InputState>;
struct Doc {
    path: String,
    editor: Edit,
    original: std::sync::Arc<Vec<u8>>,
    preview: Prepared,
    zoom: u16,
    dirty: bool,
    crlf: bool,
    lang: String,
    _watch: Subscription,
}
impl Doc {
    fn editable(&self) -> bool {
        matches!(self.preview.view, View::Source)
    }
    fn bytes(&self, cx: &App) -> Option<Vec<u8>> {
        let text = self.editor.read(cx).value();
        let enc = self.preview.encoding?;
        if self.crlf {
            enc.encode(&text.replace("\r\n", "\n").replace('\n', "\r\n"))
        } else {
            enc.encode(&text)
        }
    }
}
struct Tab {
    id: usize,
    p: Profile,
    link: Link,
    term: Rc<RefCell<Terminal>>,
    online: bool,
    ended: bool,
    metrics: Option<Metrics>,
    history: VecDeque<f64>,
    home: String,
    root: String,
    selected: String,
    entries: HashMap<String, Vec<Node>>,
    expanded: HashSet<String>,
    walk: Option<crate::tree::Walk>,
    docs: Vec<Doc>,
    doc: Option<usize>,
    info: Option<(String, bool, Instant)>,
}
impl Tab {
    fn local(&self) -> bool {
        self.p.kind == Kind::Local
    }
    fn job(&mut self, j: Job) {
        if self.link.jobs.try_send(j).is_err() {
            self.note("File service is unavailable", true)
        }
    }
    fn note(&mut self, msg: impl Into<String>, err: bool) {
        self.info = Some((msg.into(), err, Instant::now()))
    }
    fn folder(&self) -> String {
        if self.selected.is_empty() || self.selected == self.root {
            self.root.clone()
        } else if self.selected_directory() {
            self.selected.clone()
        } else {
            files::parent(&self.selected, self.local())
        }
    }
    fn navigate(&mut self, path: String) {
        self.walk = None;
        self.root = path.clone();
        self.selected = String::new();
        self.entries.clear();
        self.expanded.clear();
        self.job(Job::List(path));
    }
    fn selected_directory(&self) -> bool {
        !self.selected.is_empty()
            && (self.selected == self.root
                || self
                    .entries
                    .get(&files::parent(&self.selected, self.local()))
                    .is_some_and(|nodes| nodes.iter().any(|n| n.path == self.selected && n.dir)))
    }
    fn has_buffer(&self, path: &str) -> bool {
        self.docs
            .iter()
            .any(|d| Path::new(&d.path).starts_with(Path::new(path)))
    }
    fn refresh(&mut self) {
        if self.root.is_empty() {
            return;
        }
        self.walk = Some(crate::tree::Walk::new(self.root.clone(), false));
        self.step();
    }
    fn step(&mut self) {
        let Some(walk) = self.walk.as_mut() else {
            return;
        };
        if let Some(path) = walk.next() {
            if self.link.jobs.try_send(Job::List(path)).is_err() {
                self.walk = None;
                self.note("File queue is busy. Try again.", true)
            }
        } else if walk.paused {
            self.note(
                "Large tree paused. Click Continue in Files to load the next batch.",
                false,
            )
        } else {
            let skipped = walk.skipped;
            self.walk = None;
            if skipped > 0 {
                self.note(
                    format!("Skipped {skipped} system, mounted or inaccessible folders"),
                    false,
                )
            }
        }
    }
    fn listing(&mut self, p: String, result: Result<Vec<Node>, String>, hidden: bool) {
        let in_walk = self.walk.as_ref().is_some_and(|w| w.accepts(&p));
        if in_walk {
            let walk = self.walk.as_mut().unwrap();
            if walk.recursive && result.is_ok() && self.root != p {
                self.expanded.insert(p.clone());
            }
            walk.receive(
                result.as_ref().ok().map(Vec::as_slice),
                hidden,
                &self.expanded,
            );
        }
        match result {
            Ok(nodes) => {
                self.entries.insert(p, nodes);
            }
            Err(e) => {
                self.expanded.remove(&p);
                if !in_walk || p == self.root {
                    self.note(format!("{p}  ·  {e}"), true)
                }
            }
        }
        if in_walk {
            self.step()
        }
    }
    fn forget(&mut self, path: &str) {
        self.walk = None;
        self.expanded.retain(|p| !Path::new(p).starts_with(path));
        self.entries.retain(|p, _| !Path::new(p).starts_with(path));
    }
    fn other(&mut self, n: usize, w: &mut W, cx: &mut C) {
        if let Some(img) = self.docs.remove(n).preview.image {
            cx.drop_image(img.pixels, Some(w));
        }
        self.doc = match self.doc {
            Some(k) if k == n => None,
            Some(k) if k > n => Some(k - 1),
            d => d,
        }
    }
    fn flat(&self, hidden: bool) -> Vec<(usize, Node, bool)> {
        fn collect(t: &Tab, at: &str, d: usize, h: bool, out: &mut Vec<(usize, Node, bool)>) {
            if d > 70 {
                return;
            }
            if let Some(nodes) = t.entries.get(at) {
                for n in nodes {
                    if !h && n.name.starts_with('.') {
                        continue;
                    }
                    let open = t.expanded.contains(&n.path);
                    out.push((d, n.clone(), open));
                    if open {
                        collect(t, &n.path, d + 1, h, out)
                    }
                }
            }
        }
        let mut rows = Vec::new();
        collect(self, &self.root, 0, hidden, &mut rows);
        rows
    }
}

#[derive(Clone, Copy)]
enum Dialog {
    Profile(Option<usize>),
    Login(usize),
    Path,
    New(bool),
    Rename,
    Delete(bool),
    Remove(usize),
    Discard(usize),
    Close(usize),
    Quit,
    Help,
    About,
    Settings,
    Trust(usize),
    Paste,
}
struct Modal {
    kind: Dialog,
    fields: Vec<Edit>,
    error: String,
    message: String,
    answer: Option<Sender<bool>>,
}
#[derive(Clone)]
enum Op {
    Menu(usize),
    Profile,
    Pick(Profile, usize),
    Activate(Profile),
    Duplicate(usize),
    CopyText(String),
    Go(String),
    Expand(Option<String>),
    StopWalk,
    ResumeWalk,
    Rename,
    Delete(bool),
    Scan,
    Sessions,
    Minimize,
    Maximize,
    Edit(usize),
    Remove(usize),
    Submit,
    Cancel,
    About,
    CopyBuild,
    Settings,
    Option(Setting),
    Shortcuts,
    Pdf(u32),
    External,
    #[cfg(windows)]
    Play,
    SwitchView,
    Select(usize),
    Close(usize),
    Terminal,
    Doc(usize),
    CloseDoc(usize),
    Save,
    Choose(Node),
    Path,
    Home,
    Up,
    Refresh,
    Collapse,
    Hidden,
    Upload,
    Download,
    New(bool),
    CopyPath,
    ToggleSide,
    ToggleTop,
    ToggleFiles,
    Zoom(i8),
    Dismiss,
    Copy,
    Paste,
    Clear,
    Quit,
}
pub struct Desk {
    config: Config,
    settings: Option<Draft>,
    wallpaper: Option<Picture>,
    #[cfg(windows)]
    player: Option<Rc<crate::media::Player>>,
    can_write: bool,
    tabs: Vec<Tab>,
    active: usize,
    serial: usize,
    focus: FocusHandle,
    modal: Option<Modal>,
    menu: Option<usize>,
    distros: Vec<String>,
    side: bool,
    top: bool,
    files: bool,
    side_w: f32,
    resize: bool,
    resizing_sessions: bool,
    sessions_ratio: f32,
    chosen: Option<Profile>,
    scanning: bool,
    message: Option<String>,
    menu_item: Option<usize>,
    popup: Option<Popup>,
}
fn input(default: String, placeholder: &'static str, mask: bool, w: &mut W, cx: &mut C) -> Edit {
    cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder(placeholder)
            .masked(mask)
            .default_value(default)
    })
}
fn focus(f: &Edit, w: &mut W, cx: &mut C) {
    f.update(cx, |s, c| s.focus(w, c))
}
impl Desk {
    pub fn new(w: &mut W, cx: &mut C) -> Self {
        let cfg = Config::load();
        let ok = cfg.is_ok();
        let mut state = Self {
            config: cfg.unwrap_or_else(|_| Config {
                font_size: 14,
                ..Default::default()
            }),
            can_write: ok,
            settings: None,
            wallpaper: None,
            #[cfg(windows)]
            player: None,
            tabs: vec![],
            active: 0,
            serial: 0,
            focus: cx.focus_handle(),
            modal: None,
            menu: None,
            distros: vec![],
            side: true,
            top: true,
            files: true,
            side_w: 300.,
            resize: false,
            resizing_sessions: false,
            sessions_ratio: 0.43,
            chosen: None,
            scanning: false,
            message: (!ok).then(|| "Cannot parse data/sessions.json. Saving is disabled.".into()),
            menu_item: None,
            popup: None,
        };
        crate::art::apply(&state.config.appearance, cx);
        state.load_background(cx);
        state.scan(cx);
        state.refocus(w, cx);
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            weak.update(cx, |s, cx| s.request_quit(w, cx))
                .unwrap_or(true)
        });
        cx.spawn_in(w, async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(22)).await;
                if this.update_in(cx, |s, w, cx| s.poll(w, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        state
    }
    fn now(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    fn request_quit(&mut self, w: &mut W, cx: &mut C) -> bool {
        if self.tabs.iter().any(|t| t.docs.iter().any(|d| d.dirty)) {
            self.dialog(
                Dialog::Quit,
                "Closing Synora will discard all unsaved changes.",
                w,
                cx,
            );
            false
        } else {
            true
        }
    }
    fn scan(&mut self, cx: &mut C) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        let scan = cx
            .background_executor()
            .spawn(async { crate::backend::distributions() });
        cx.spawn(async move |this, cx| {
            let names = scan.await;
            let _ = this.update(cx, |s, cx| {
                s.scanning = false;
                if s.chosen
                    .as_ref()
                    .is_some_and(|p| p.kind == Kind::Wsl && !names.contains(&p.host))
                {
                    s.chosen = None
                }
                s.distros = names;
                cx.notify()
            });
        })
        .detach()
    }
    fn persist(&mut self) -> bool {
        if !self.can_write {
            return false;
        }
        if let Err(e) = self.config.save() {
            self.message = Some(format!("Cannot save settings. {e}"));
            false
        } else {
            self.message = None;
            true
        }
    }
    fn pick(&mut self, p: Profile, count: usize, w: &mut W, cx: &mut C) {
        let launch = double_click(self.chosen.as_ref(), &p, count);
        self.chosen = Some(p.clone());
        if launch {
            self.activate_profile(p, w, cx)
        }
    }
    fn activate_profile(&mut self, p: Profile, w: &mut W, cx: &mut C) {
        if let Some(i) = self.tabs.iter().position(|t| t.p == p && !t.ended) {
            self.act(Op::Select(i), w, cx);
        } else if p.kind == Kind::Ssh {
            if let Some(i) = self.config.profiles.iter().position(|x| x == &p) {
                self.dialog(Dialog::Login(i), p.detail(), w, cx);
            }
        } else {
            self.start(p, Secret::default(), w, cx)
        }
    }
    fn start(&mut self, p: Profile, password: Secret, w: &mut W, cx: &mut C) {
        let previous = self.tabs.iter().position(|t| t.p == p);
        if let Some(i) = previous {
            if !self.tabs[i].ended {
                self.act(Op::Select(i), w, cx);
                return;
            }
        }
        self.serial += 1;
        let link = Link::start(
            p.clone(),
            password,
            self.config.hosts.get(&p.endpoint()).cloned(),
        );
        let term = Rc::new(RefCell::new(Terminal::new(link.input.clone())));
        let mut new_tab = Tab {
            id: self.serial,
            p,
            link,
            term,
            online: false,
            ended: false,
            metrics: None,
            history: VecDeque::new(),
            home: String::new(),
            root: String::new(),
            selected: String::new(),
            entries: HashMap::new(),
            expanded: HashSet::new(),
            walk: None,
            docs: vec![],
            doc: None,
            info: None,
        };
        if let Some(i) = previous {
            // Reconnect in the same slot, retaining all editor buffers.
            new_tab.docs = std::mem::take(&mut self.tabs[i].docs);
            self.tabs[i] = new_tab;
            self.active = i
        } else {
            self.tabs.push(new_tab);
            self.active = self.tabs.len() - 1;
        }
        self.refocus(w, cx)
    }
    fn refocus(&self, w: &mut W, cx: &mut C) {
        if self.tabs.is_empty() {
            self.focus.focus(w);
            w.set_window_title("Synora");
            return;
        }
        if let Some(i) = self.tab().doc.filter(|&i| self.tab().docs[i].editable()) {
            focus(&self.tab().docs[i].editor, w, cx)
        } else {
            self.focus.focus(w)
        }
        w.set_window_title(&format!("{}  —  Synora", self.tab().p.name));
    }
    fn dialog(&mut self, d: Dialog, message: impl Into<String>, w: &mut W, cx: &mut C) {
        if !matches!(d, Dialog::Settings) {
            self.settings = None
        }
        self.menu = None;
        self.popup = None;
        self.resize = false;
        self.resizing_sessions = false;
        let fields = match d {
            Dialog::Login(i) => vec![input(
                String::new(),
                if self.config.profiles[i].key.is_empty() {
                    "Password"
                } else {
                    "Key passphrase, if required"
                },
                true,
                w,
                cx,
            )],
            Dialog::Rename => vec![input(
                leaf(&self.tab().selected).into(),
                "New name",
                false,
                w,
                cx,
            )],
            Dialog::Path => vec![input(
                self.tab().p.display_path(&self.tab().root),
                "Folder path",
                false,
                w,
                cx,
            )],
            Dialog::New(dir) => vec![input(
                String::new(),
                if dir { "Folder name" } else { "File name" },
                false,
                w,
                cx,
            )],
            _ => vec![],
        };
        if let Some(f) = fields.first() {
            focus(f, w, cx)
        } else {
            self.focus.focus(w)
        }
        self.modal = Some(Modal {
            kind: d,
            fields,
            error: String::new(),
            message: message.into(),
            answer: None,
        });
        cx.notify();
    }
    fn profile(&mut self, i: Option<usize>, w: &mut W, cx: &mut C) {
        let p = i
            .map(|i| self.config.profiles[i].clone())
            .unwrap_or_else(|| Profile {
                name: String::new(),
                ..Profile::new(Kind::Ssh)
            });
        self.profile_fields(p, i, w, cx)
    }
    fn profile_fields(&mut self, p: Profile, i: Option<usize>, w: &mut W, cx: &mut C) {
        self.dialog(Dialog::Profile(i), "", w, cx);
        let m = self.modal.as_mut().unwrap();
        m.fields = vec![
            input(p.name, "Session name", false, w, cx),
            input(p.host, "Hostname or IP address", false, w, cx),
            input(p.port.to_string(), "22", false, w, cx),
            input(p.user, "Username", false, w, cx),
            input(p.key, "Optional private key path", false, w, cx),
        ];
        focus(&m.fields[0], w, cx)
    }
    fn poll(&mut self, w: &mut W, cx: &mut C) {
        let mut redraw = false;
        for i in 0..self.tabs.len() {
            if self.tabs[i]
                .info
                .as_ref()
                .is_some_and(|(_, err, t)| !*err && t.elapsed().as_secs() > 5)
            {
                self.tabs[i].info = None;
                redraw = true
            }
            for _ in 0..64 {
                let Ok(e) = self.tabs[i].link.events.try_recv() else {
                    break;
                };
                redraw |= i == self.active || !matches!(e, Event::Data(_) | Event::Stats(_));
                let t = &mut self.tabs[i];
                match e {
                    Event::Data(b) => t.term.borrow_mut().write(&b),
                    Event::Online => t.online = true,
                    Event::Trust(fp, reply) => {
                        if self.modal.is_some() {
                            let _ = reply.try_send(false);
                            t.note("Connection canceled while a dialog was open. Double-click the session to retry.",true);
                            continue;
                        }
                        self.active = i;
                        self.dialog(Dialog::Trust(i), fp, w, cx);
                        self.modal.as_mut().unwrap().answer = Some(reply);
                    }
                    Event::Root(p) => {
                        t.home = p.clone();
                        t.navigate(p)
                    }
                    Event::Listing(p, n) => t.listing(p, Ok(n), self.config.hidden),
                    Event::Opened(p, b, mut prepared) => {
                        if let Some(n) = t.docs.iter().position(|d| d.path == p) {
                            t.doc = Some(n)
                        } else {
                            let raw = std::mem::take(&mut prepared.text);
                            let crlf =
                                raw.contains("\r\n") && !raw.replace("\r\n", "").contains('\n');
                            let text = if crlf { raw.replace("\r\n", "\n") } else { raw };
                            let ext = Path::new(&p)
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or_default();
                            let lang = Language::from_str(ext).name().to_string();
                            let editor = cx.new(|cx| {
                                InputState::new(w, cx)
                                    .code_editor(lang.clone())
                                    .soft_wrap(self.config.appearance.wrap)
                                    .line_number(self.config.appearance.lines)
                                    .default_value(text)
                            });
                            let watch = cx.subscribe(&editor, |s, ed, ev: &InputEvent, cx| {
                                if matches!(ev, InputEvent::Change) {
                                    for tab in &mut s.tabs {
                                        if let Some(d) = tab
                                            .docs
                                            .iter_mut()
                                            .find(|d| d.editor.entity_id() == ed.entity_id())
                                        {
                                            d.dirty =
                                                d.bytes(cx).as_ref() != Some(d.original.as_ref());
                                            break;
                                        }
                                    }
                                    cx.notify();
                                }
                            });
                            t.doc = Some(t.docs.len());
                            t.docs.push(Doc {
                                path: p,
                                editor,
                                original: std::sync::Arc::new(b),
                                preview: *prepared,
                                zoom: 0,
                                dirty: false,
                                crlf,
                                lang,
                                _watch: watch,
                            })
                        }
                        if i == self.active && self.modal.is_none() {
                            self.refocus(w, cx)
                        }
                    }
                    Event::Saved(p, b) => {
                        if let Some(d) = t.docs.iter_mut().find(|d| d.path == p) {
                            d.original = std::sync::Arc::new(b);
                            d.dirty = d.bytes(cx).as_ref() != Some(d.original.as_ref());
                        }
                        t.note(format!("Saved {}", leaf(&p)), false)
                    }
                    Event::Created(path, dir) => {
                        t.selected = path.clone();
                        t.note(format!("Created {}", leaf(&path)), false);
                        t.refresh();
                        if !dir {
                            t.job(Job::Read(path))
                        }
                    }
                    Event::Notice(s) => {
                        t.note(s, false);
                        t.refresh()
                    }
                    Event::Changed(old, dst) => {
                        t.forget(&old);
                        if t.selected == old {
                            t.selected = dst.clone().unwrap_or_default()
                        }
                        t.note(
                            if let Some(p) = dst {
                                format!("Renamed to {}", leaf(&p))
                            } else {
                                format!("Deleted {}", leaf(&old))
                            },
                            false,
                        );
                        t.refresh();
                    }
                    Event::ListFailed(p, err) => t.listing(p, Err(err), self.config.hidden),
                    Event::Error(s) => t.note(s, true),
                    Event::Stats(m) => {
                        if let Some(v) = m.cpu {
                            if t.history.len() >= 28 {
                                t.history.pop_front();
                            }
                            t.history.push_back(v)
                        }
                        t.metrics = Some(m)
                    }
                    Event::NoStats => t.metrics = None,
                    Event::End(reason) => {
                        t.online = false;
                        t.ended = true;
                        t.walk = None;
                        t.metrics = None;
                        t.note(reason, true);
                        if matches!(self.modal.as_ref().map(|m|m.kind),Some(Dialog::Trust(j)) if j==i)
                        {
                            self.modal = None
                        }
                    }
                }
            }
        }
        if redraw {
            cx.notify()
        }
    }
    fn submit(&mut self, w: &mut W, cx: &mut C) {
        let Some(mut m) = self.modal.take() else {
            return;
        };
        let val = |n: usize| m.fields[n].read(cx).value().trim().to_string();
        match m.kind {
            Dialog::Login(i) => {
                let secret = Secret::new(m.fields[0].read(cx).value().to_string());
                self.start(self.config.profiles[i].clone(), secret, w, cx)
            }
            Dialog::Profile(i) => {
                let mut p = Profile {
                    name: val(0),
                    kind: Kind::Ssh,
                    host: val(1),
                    port: val(2).parse().unwrap_or(0),
                    user: val(3),
                    key: val(4),
                };
                if p.name.is_empty() {
                    p.name = p.host.clone()
                }
                if let Err(e) = p.validate() {
                    m.error = e.to_string();
                    self.modal = Some(m);
                    return;
                }
                if self.config.profiles.iter().enumerate().any(|(j, other)| {
                    i != Some(j) && other.kind == Kind::Ssh && other.name == p.name
                }) {
                    m.error = "A session with this name already exists".into();
                    self.modal = Some(m);
                    return;
                }
                let prev = self.config.profiles.clone();
                if let Some(j) = i {
                    self.config.profiles[j] = p.clone()
                } else {
                    self.config.profiles.push(p.clone())
                }
                if !self.persist() {
                    self.config.profiles = prev;
                    m.error = "Could not write data/sessions.json".into();
                    self.modal = Some(m);
                    return;
                }
                self.chosen = Some(p);
                self.side = true;
                self.top = true;
            }
            Dialog::Rename => {
                let name = val(0);
                if !files::valid_name(&name) || name == leaf(&m.message) {
                    m.error = "Enter a different valid name".into();
                    self.modal = Some(m);
                    return;
                }
                if self.tab().has_buffer(&m.message) {
                    m.error = "Close open editors for this item first".into();
                    self.modal = Some(m);
                    return;
                }
                self.now().job(Job::Rename(m.message, name));
            }
            Dialog::Delete(dir) => {
                if self.tab().has_buffer(&m.message) {
                    m.error = "Close open editors for this item first".into();
                    self.modal = Some(m);
                    return;
                }
                self.now().job(Job::Delete(m.message, dir));
            }
            Dialog::New(dir) => {
                let n = val(0);
                if !files::valid_name(&n) {
                    m.error = "Enter one file or folder name".into();
                    self.modal = Some(m);
                    return;
                }
                let t = self.now();
                let folder = t.folder();
                if folder != t.root {
                    t.expanded.insert(folder.clone());
                }
                let path = files::join(&folder, &n, t.local());
                t.job(Job::New(path, dir));
            }
            Dialog::Path => {
                let Some(path) = self.tab().p.parse_path(&val(0)) else {
                    m.error = "Use an absolute folder path for this session".into();
                    self.modal = Some(m);
                    return;
                };
                self.now().navigate(path)
            }
            Dialog::Remove(i) => {
                let p = self.config.profiles.remove(i);
                if !self.persist() {
                    self.config.profiles.insert(i, p)
                } else if self.chosen.as_ref() == Some(&p) {
                    self.chosen = None
                }
            }
            Dialog::Discard(i) => self.now().other(i, w, cx),
            Dialog::Close(i) => self.close(i, w, cx),
            Dialog::Quit => {
                w.remove_window();
                return;
            }
            Dialog::Trust(i) => {
                let endpoint = self.tabs[i].p.endpoint();
                self.config.hosts.insert(endpoint, m.message);
                self.persist();
                if let Some(reply) = m.answer.take() {
                    let _ = reply.try_send(true);
                }
            }
            Dialog::Paste => self.tab().term.borrow_mut().paste(m.message),
            Dialog::Help | Dialog::About | Dialog::Settings => {}
        }
        self.refocus(w, cx)
    }
    fn close(&mut self, i: usize, w: &mut W, cx: &mut C) {
        for doc in self.tabs.remove(i).docs {
            if let Some(img) = doc.preview.image {
                cx.drop_image(img.pixels, Some(w))
            }
        }
        if i < self.active {
            self.active -= 1
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        self.refocus(w, cx)
    }
    fn transfer(&mut self, upload: bool, cx: &mut C) {
        let t = self.tab();
        let id = t.id;
        let local = t.local();
        if upload {
            let folder = t.folder();
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Upload file".into()),
            });
            cx.spawn(async move |this, cx| {
                if let Ok(Ok(Some(list))) = paths.await {
                    if let Some(p) = list.into_iter().next() {
                        let dst = files::join(&folder, leaf(p.to_str().unwrap_or_default()), local);
                        let _ = this.update(cx, |s, _| {
                            if let Some(t) = s.tabs.iter_mut().find(|t| t.id == id) {
                                if t.root != folder {
                                    t.expanded.insert(folder.clone());
                                }
                                t.job(Job::Upload(p, dst))
                            }
                        });
                    }
                }
            })
            .detach();
        } else {
            let path = t.selected.clone();
            if path.is_empty() || t.selected_directory() {
                self.now().note("Select a file first", false);
                return;
            }
            let target = cx.prompt_for_new_path(Path::new(&home()), Some(leaf(&path)));
            cx.spawn(async move |this, cx| {
                if let Ok(Ok(Some(dest))) = target.await {
                    let _ = this.update(cx, |s, _| {
                        if let Some(t) = s.tabs.iter_mut().find(|t| t.id == id) {
                            t.job(Job::Download(path, dest))
                        }
                    });
                }
            })
            .detach()
        }
    }
    fn enabled(&self, op: &Op) -> bool {
        let t = self.tabs.get(self.active);
        match op {
            Op::Menu(6) | Op::Zoom(_) => t.is_some(),
            Op::Scan => !self.scanning,
            Op::Rename | Op::Delete(_) => {
                t.is_some_and(|x| x.online && !x.selected.is_empty() && x.selected != x.root)
            }
            Op::Go(_) | Op::Expand(_) | Op::StopWalk | Op::ResumeWalk => {
                t.is_some_and(|x| x.online && !x.root.is_empty())
            }
            Op::Close(i) | Op::Select(i) => *i < self.tabs.len(),
            Op::Save => t.is_some_and(|x| x.online && x.doc.is_some_and(|i| x.docs[i].editable())),
            Op::Terminal | Op::Dismiss | Op::Doc(_) | Op::CloseDoc(_) => t.is_some(),
            Op::Clear | Op::Paste | Op::Copy => t.is_some_and(|x| x.doc.is_none()),
            Op::Choose(_)
            | Op::New(_)
            | Op::Path
            | Op::Home
            | Op::Up
            | Op::Refresh
            | Op::Collapse
            | Op::Upload
            | Op::Download
            | Op::CopyPath => t.is_some_and(|x| x.online && !x.root.is_empty()),
            _ => true,
        }
    }
    fn act(&mut self, op: Op, w: &mut W, cx: &mut C) {
        let old = self.menu.take();
        self.popup = None;
        self.menu_item = None;
        if !self.enabled(&op) {
            cx.notify();
            return;
        }
        match op {
            Op::Menu(i) => {
                if old != Some(i) {
                    self.menu = Some(i)
                }
            }
            Op::Minimize => w.minimize_window(),
            Op::Maximize => w.zoom_window(),
            Op::Profile => self.profile(None, w, cx),
            Op::Edit(i) => self.profile(Some(i), w, cx),
            Op::Activate(p) => {
                self.chosen = Some(p.clone());
                self.activate_profile(p, w, cx)
            }
            Op::Duplicate(i) => {
                let mut p = self.config.profiles[i].clone();
                p.name.push_str(" copy");
                self.profile_fields(p, None, w, cx)
            }
            Op::CopyText(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Op::Scan => self.scan(cx),
            Op::Sessions => {
                self.side = true;
                self.top = true;
            }
            Op::Pick(p, count) => self.pick(p, count, w, cx),
            Op::Remove(i) => self.dialog(
                Dialog::Remove(i),
                format!(
                    "Remove {} from saved sessions?",
                    self.config.profiles[i].name
                ),
                w,
                cx,
            ),
            Op::Select(i) => {
                self.active = i;
                self.chosen = Some(self.tab().p.clone());
                self.now().doc = None;
                self.refocus(w, cx)
            }
            Op::Close(i) => {
                if self.tabs[i].docs.iter().any(|d| d.dirty) {
                    self.dialog(
                        Dialog::Close(i),
                        "Discard unsaved changes in this session?",
                        w,
                        cx,
                    )
                } else {
                    self.close(i, w, cx)
                }
            }
            Op::Terminal => {
                self.now().doc = None;
                self.focus.focus(w)
            }
            Op::Choose(n) => {
                let t = self.now();
                t.selected = n.path.clone();
                if n.dir {
                    t.walk = None;
                    if !t.expanded.remove(&n.path) {
                        t.expanded.insert(n.path.clone());
                        t.job(Job::List(n.path))
                    }
                } else if let Some(i) = t.docs.iter().position(|d| d.path == n.path) {
                    t.doc = Some(i);
                    self.refocus(w, cx)
                } else {
                    t.job(Job::Read(n.path))
                }
            }
            Op::Doc(i) => {
                let t = self.now();
                t.doc = Some(i);
                t.selected = t.docs[i].path.clone();
                self.refocus(w, cx)
            }
            Op::CloseDoc(i) => {
                if self.tab().docs[i].dirty {
                    self.dialog(
                        Dialog::Discard(i),
                        "Discard unsaved edits to this file?",
                        w,
                        cx,
                    )
                } else {
                    self.now().other(i, w, cx);
                    self.refocus(w, cx)
                }
            }
            Op::Save => {
                let t = self.now();
                if let Some(i) = t.doc {
                    let d = &t.docs[i];
                    if let Some(b) = d.bytes(cx) {
                        t.job(Job::Write(d.path.clone(), (*d.original).clone(), b))
                    } else {
                        t.note("Cannot encode these characters in the original encoding. File unchanged.",true)
                    }
                }
            }
            Op::New(dir) => self.dialog(
                Dialog::New(dir),
                self.tab().p.display_path(&self.tab().folder()),
                w,
                cx,
            ),
            Op::Path => self.dialog(Dialog::Path, "Open an absolute folder path", w, cx),
            Op::Home => {
                let t = self.now();
                t.navigate(t.home.clone())
            }
            Op::Up => {
                let t = self.now();
                t.navigate(files::parent(&t.root, t.local()))
            }
            Op::Go(path) => self.now().navigate(path),
            Op::Expand(path) => {
                let t = self.now();
                t.info = None;
                let path = path.unwrap_or_else(|| t.root.clone());
                t.walk = Some(crate::tree::Walk::new(path, true));
                t.step()
            }
            Op::StopWalk => {
                let t = self.now();
                t.walk = None;
                t.info = None;
            }
            Op::ResumeWalk => {
                let t = self.now();
                if let Some(walk) = &mut t.walk
                    && walk.paused
                {
                    walk.resume();
                    t.info = None;
                    t.step()
                }
            }
            Op::Rename | Op::Delete(_) => {
                let path = self.tab().selected.clone();
                if self.tab().has_buffer(&path) {
                    self.now().note(
                        "Close open editors for this item before renaming or deleting it.",
                        true,
                    );
                } else {
                    let d = if let Op::Delete(dir) = op {
                        Dialog::Delete(dir)
                    } else {
                        Dialog::Rename
                    };
                    self.dialog(d, path, w, cx)
                }
            }
            Op::Refresh => self.now().refresh(),
            Op::Collapse => {
                let t = self.now();
                if t.walk.as_ref().is_some_and(|w| w.paused) {
                    t.info = None
                }
                t.walk = None;
                t.expanded.clear();
                t.selected.clear()
            }
            Op::Upload | Op::Download => self.transfer(matches!(op, Op::Upload), cx),
            Op::Hidden => {
                self.config.hidden = !self.config.hidden;
                self.persist();
            }
            Op::CopyPath => {
                let t = self.tab();
                cx.write_to_clipboard(ClipboardItem::new_string(t.p.display_path(
                    if t.selected.is_empty() {
                        &t.root
                    } else {
                        &t.selected
                    },
                )));
                self.now().note("Path copied", false)
            }
            Op::ToggleSide => self.side = !self.side,
            Op::ToggleTop => {
                if !self.side {
                    self.side = true;
                    self.top = true
                } else {
                    self.top = !self.top;
                    if !self.top {
                        self.files = true
                    }
                }
            }
            Op::ToggleFiles => {
                if !self.side {
                    self.side = true;
                    self.files = true
                } else {
                    self.files = !self.files;
                    if !self.files {
                        self.top = true
                    }
                }
            }
            Op::Zoom(n) => self.zoom(n, cx),
            Op::Pdf(i) => self.pdf(i, w, cx),
            Op::External => self.open_external(false, w, cx),
            #[cfg(windows)]
            Op::Play => {
                if self.player.is_some() {
                    self.player = None
                } else {
                    self.open_external(true, w, cx)
                }
            }
            Op::SwitchView => self.switch_view(w, cx),
            Op::Dismiss => self.now().info = None,
            Op::Copy => {
                let s = self.tab().term.borrow().selected();
                if !s.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(s))
                }
            }
            Op::Paste => {
                if let Some(txt) = cx.read_from_clipboard().and_then(|b| b.text()) {
                    if txt.contains(['\r', '\n']) {
                        self.dialog(Dialog::Paste, txt, w, cx)
                    } else {
                        self.tab().term.borrow_mut().paste(txt)
                    }
                }
            }
            Op::Clear => self.tab().term.borrow_mut().write(b"\x1b[2J\x1b[H"),
            Op::Submit => self.submit(w, cx),
            Op::Cancel if self.settings.is_some() => self.setting(Setting::Cancel, w, cx),
            Op::Cancel => {
                if let Some(m) = self.modal.take() {
                    if let Some(tx) = m.answer {
                        let _ = tx.try_send(false);
                    }
                }
                self.refocus(w, cx)
            }
            Op::Shortcuts => self.dialog(Dialog::Help, "", w, cx),
            Op::About => self.dialog(Dialog::About, build_info().join("\n"), w, cx),
            Op::CopyBuild => {
                if let Some(m) = self.modal.take() {
                    cx.write_to_clipboard(ClipboardItem::new_string(m.message))
                }
                self.refocus(w, cx)
            }
            Op::Settings => self.open_settings(w, cx),
            Op::Option(o) => self.setting(o, w, cx),
            Op::Quit => {
                if self.request_quit(w, cx) {
                    w.remove_window();
                    return;
                }
            }
        }
        cx.notify()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut W, cx: &mut C) {
        let k = &e.keystroke;
        if k.modifiers.alt && k.key == "f4" {
            return;
        }
        let ctrl = k.modifiers.control;
        let shift = k.modifiers.shift;
        if let Some(m) = &self.modal {
            if k.key == "escape" {
                self.act(Op::Cancel, w, cx)
            } else if k.key == "enter" && matches!(m.kind, Dialog::Settings) {
                let op = if self.settings.as_ref().is_some_and(|d| d.bg.is_some()) {
                    Setting::Load
                } else {
                    Setting::Accept
                };
                self.act(Op::Option(op), w, cx)
            } else if k.key == "enter" && matches!(m.kind, Dialog::About | Dialog::Help) {
                self.act(Op::Cancel, w, cx)
            } else if k.key == "enter"
                && matches!(
                    m.kind,
                    Dialog::Path
                        | Dialog::Profile(..)
                        | Dialog::Login(_)
                        | Dialog::New(_)
                        | Dialog::Rename
                )
            {
                self.act(Op::Submit, w, cx)
            } else {
                return;
            }
        } else if let Some(menu) = self.menu {
            self.menu_key(menu, &k.key, w, cx);
        } else if let Some(op) = match (ctrl, shift, k.key.as_str()) {
            (_, _, "f1") => Some(Op::Shortcuts),
            (true, false, "s") if k.modifiers.alt => Some(Op::Settings),
            (true, false, ",") => Some(Op::Settings),
            (_, _, "f5") => Some(Op::Scan),
            (true, false, "o") => Some(Op::Path),
            (true, true, "n") => Some(Op::Profile),
            (true, true, "t") => Some(Op::Sessions),
            (true, true, "w") => Some(Op::Close(self.active)),
            (true, true, "e") => Some(Op::ToggleSide),
            (true, false, "s") if !self.tabs.is_empty() && self.tab().doc.is_some() => {
                Some(Op::Save)
            }
            (true, false, "tab") if !self.tabs.is_empty() => {
                Some(Op::Select((self.active + 1) % self.tabs.len()))
            }
            (true, _, key) if !k.modifiers.alt && zoom_key(key).is_some() => {
                zoom_key(key).map(Op::Zoom)
            }
            (true, true, "c") if self.focus.is_focused(w) => Some(Op::Copy),
            (true, _, "v") if self.focus.is_focused(w) => Some(Op::Paste),
            (true, false, "c")
                if !self.tabs.is_empty()
                    && self.tab().doc.is_none()
                    && self.focus.is_focused(w)
                    && !self.tab().term.borrow().selected().is_empty() =>
            {
                Some(Op::Copy)
            }
            _ => None,
        } {
            self.act(op, w, cx)
        } else if !self.tabs.is_empty()
            && self.tab().doc.is_none()
            && self.focus.is_focused(w)
            && !(k.modifiers.alt && k.key == "f4")
        {
            self.tab().term.borrow_mut().key(k);
            cx.notify()
        } else {
            return;
        }
        cx.stop_propagation();
        w.prevent_default()
    }
}
fn double_click(first: Option<&Profile>, p: &Profile, count: usize) -> bool {
    count == 2 && first == Some(p)
}
#[::core::prelude::v1::test]
fn session_activation_requires_same_row_double_click() {
    let a = Profile::new(Kind::Local);
    let b = Profile::wsl("Debian");
    assert!(!double_click(None, &a, 1));
    assert!(!double_click(Some(&a), &a, 1));
    assert!(!double_click(Some(&a), &b, 2));
    assert!(double_click(Some(&b), &b, 2));
    assert!(!double_click(Some(&b), &b, 3));
}
include!("ui.rs");
include!("viewer.rs");
include!("settings.rs");
include!("context_menu.rs");

#[derive(Clone)]
struct Entry {
    icon: &'static str,
    tint: u32,
    label: String,
    shortcut: &'static str,
    op: Option<Op>,
}
impl Entry {
    fn new(icon: &'static str, tint: u32, label: &str, shortcut: &'static str, op: Op) -> Self {
        Self {
            icon,
            tint,
            label: label.to_owned(),
            shortcut,
            op: Some(op),
        }
    }
    fn line() -> Self {
        Self {
            icon: "",
            tint: 0,
            label: String::new(),
            shortcut: "",
            op: None,
        }
    }
}

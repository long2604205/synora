use crate::backend::Input;
use async_channel::Sender;
use gpui::*;
use vt100::{Color, Parser};
pub const MONO: &str = "JetBrains Mono NL";
const FG: u32 = 0xd5d9e2;
const BG: u32 = 0x191a1c;
const ANSI: [u32; 16] = [
    0x27292d, 0xf0787e, 0x78c998, 0xe8bb77, 0x76a9f9, 0xc59bf5, 0x65c6ce, 0xd2d5db, 0x838997,
    0xff9699, 0x98e4a3, 0xf2d38c, 0x98c3ff, 0xd5afff, 0x8ce2e5, 0xfafafa,
];
fn color(c: Color, default: u32) -> u32 {
    match c {
        Color::Default => default,
        Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
        Color::Idx(i) if i < 16 && crate::appearance::light() => [
            0x202129, 0xbb303e, 0x227143, 0x975f0c, 0x225db4, 0x8039a9, 0x006d79, 0x5c6070,
            0x757888, 0xc5314b, 0x178243, 0xae6500, 0x185fcb, 0x9640b9, 0x0b7280, 0x44454a,
        ][i as usize],
        Color::Idx(i) if i < 16 => ANSI[i as usize],
        Color::Idx(i) if i >= 232 => 0x010101 * (8 + (i as u32 - 232) * 10),
        Color::Idx(i) => {
            let v = i - 16;
            let f = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
            u32::from_be_bytes([0, f(v / 36), f(v / 6 % 6), f(v % 6)])
        }
    }
}
struct Replies(Sender<Input>);
impl vt100::Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        s: &mut vt100::Screen,
        _: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        code: char,
    ) {
        let (r, c) = s.cursor_position();
        let answer = match (
            code,
            params
                .first()
                .and_then(|p| p.first())
                .copied()
                .unwrap_or_default(),
        ) {
            ('n', 6) => format!("\x1b[{};{}R", r + 1, c + 1),
            ('n', 5) => "\x1b[0n".into(),
            ('c', 0) => "\x1b[?1;2c".into(),
            _ => return,
        };
        let _ = self.0.try_send(Input::Bytes(answer.into_bytes()));
    }
}
type Cell = (u16, u16);
pub struct Terminal {
    parser: Parser<Replies>,
    input: Sender<Input>,
    origin: Point<Pixels>,
    w: f32,
    h: f32,
    selection: Option<(Cell, Cell)>,
    pub dragging: bool,
}
impl Terminal {
    pub fn new(input: Sender<Input>) -> Self {
        Self {
            parser: Parser::new_with_callbacks(30, 100, 5000, Replies(input.clone())),
            input,
            origin: Point::default(),
            w: 8.,
            h: 20.,
            selection: None,
            dragging: false,
        }
    }
    pub fn write(&mut self, b: &[u8]) {
        self.parser.process(b)
    }
    pub fn send(&mut self, b: Vec<u8>) {
        self.selection = None;
        self.parser.screen_mut().set_scrollback(0);
        if !b.is_empty() {
            let _ = self.input.try_send(Input::Bytes(b));
        }
    }
    pub fn paste(&mut self, s: String) {
        let s = s.replace("\r\n", "\n").replace('\x1b', "");
        self.send(
            if self.parser.screen().bracketed_paste() {
                format!("\x1b[200~{s}\x1b[201~")
            } else {
                s.replace('\n', "\r")
            }
            .into_bytes(),
        )
    }
    pub fn key(&mut self, k: &Keystroke) {
        let alt_cursor = self.parser.screen().application_cursor();
        let m = k.modifiers;
        let c = k.key.as_str();
        let arrow = |ch| {
            if m.control {
                format!("\x1b[1;5{ch}")
            } else if alt_cursor {
                format!("\x1bO{ch}")
            } else {
                format!("\x1b[{ch}")
            }
        };
        let s = match c {
            "enter" | "return" => "\r".into(),
            "space" if m.control => "\0".into(),
            "space" => " ".into(),
            "backspace" => "\x7f".into(),
            "escape" => "\x1b".into(),
            "tab" if m.shift => "\x1b[Z".into(),
            "tab" => "\t".into(),
            "up" => arrow('A'),
            "down" => arrow('B'),
            "right" => arrow('C'),
            "left" => arrow('D'),
            "home" => arrow('H'),
            "end" => arrow('F'),
            "pageup" => "\x1b[5~".into(),
            "pagedown" => "\x1b[6~".into(),
            "insert" => "\x1b[2~".into(),
            "delete" => "\x1b[3~".into(),
            "f1" => "\x1bOP".into(),
            "f2" => "\x1bOQ".into(),
            "f3" => "\x1bOR".into(),
            "f4" => "\x1bOS".into(),
            "f5" | "f6" | "f7" | "f8" | "f9" | "f10" | "f11" | "f12" => format!(
                "\x1b[{}~",
                [15, 17, 18, 19, 20, 21, 23, 24][c[1..].parse::<usize>().unwrap() - 5]
            ),
            _ if m.control && !m.alt && c.len() == 1 => {
                ((c.as_bytes()[0] & 31) as char).to_string()
            }
            _ => k
                .key_char
                .clone()
                .or_else(|| {
                    (c.chars().count() == 1)
                        .then(|| if m.shift { c.to_uppercase() } else { c.into() })
                })
                .unwrap_or_default(),
        };
        if !s.is_empty() {
            self.send(
                if m.alt && !m.control {
                    format!("\x1b{s}")
                } else {
                    s
                }
                .into_bytes(),
            )
        }
    }
    fn at(&self, p: Point<Pixels>) -> Cell {
        let (rows, cols) = self.parser.screen().size();
        let r = (f32::from(p.y - self.origin.y) / self.h) as u16;
        let c = (f32::from(p.x - self.origin.x) / self.w).round() as u16;
        (r.min(rows - 1), c.min(cols))
    }
    pub fn start(&mut self, p: Point<Pixels>) {
        let pos = self.at(p);
        self.selection = Some((pos, pos));
        self.dragging = true
    }
    pub fn drag(&mut self, p: Point<Pixels>) {
        if let Some((a, _)) = self.selection {
            self.selection = Some((a, self.at(p)))
        }
    }
    pub fn selected(&self) -> String {
        if let Some((a, b)) = self.range() {
            self.parser.screen().contents_between(a.0, a.1, b.0, b.1)
        } else {
            String::new()
        }
    }
    fn range(&self) -> Option<(Cell, Cell)> {
        self.selection.map(|(a, b)| (a.min(b), a.max(b)))
    }
    pub fn scroll(&mut self, delta: i32) {
        if self.parser.screen().alternate_screen() {
            self.send(if delta > 0 {
                b"\x1b[A".to_vec()
            } else {
                b"\x1b[B".to_vec()
            });
            return;
        }
        self.selection = None;
        let screen = self.parser.screen_mut();
        screen.set_scrollback((screen.scrollback() as i32 + delta).max(0) as usize)
    }
    pub fn paint(
        &mut self,
        b: Bounds<Pixels>,
        sz: f32,
        focused: bool,
        win: &mut Window,
        cx: &mut App,
    ) {
        let f = font(MONO);
        let system = win.text_system();
        let cw = system
            .ch_advance(system.resolve_font(&f), px(sz))
            .map(f32::from)
            .unwrap_or(sz * 0.6)
            .max(4.);
        let lh = (sz * 1.48).round();
        self.w = cw;
        self.h = lh;
        self.origin = b.origin;
        let cols = (f32::from(b.size.width) / cw).floor().clamp(4., 500.) as u16;
        let rows = (f32::from(b.size.height) / lh).floor().clamp(2., 220.) as u16;
        if self.parser.screen().size() != (rows, cols) {
            self.parser.screen_mut().set_size(rows, cols);
            self.selection = None;
            let _ = self.input.try_send(Input::Size(rows, cols));
        }
        let screen = self.parser.screen();
        let selected = self.range();
        let bg_default = crate::appearance::tone(BG);
        let fg_default = crate::appearance::tone(FG);
        let pos = |r: u16, c: u16| b.origin + point(px(c as f32 * cw), px(r as f32 * lh));
        for r in 0..rows {
            let mut text = String::new();
            let mut runs: Vec<TextRun> = vec![];
            for c in 0..cols {
                let Some(cell) = screen.cell(r, c) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut fg = color(cell.fgcolor(), fg_default);
                let mut bg = color(cell.bgcolor(), bg_default);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg)
                }
                if selected.is_some_and(|(a, z)| a <= (r, c) && (r, c) < z) {
                    bg = crate::appearance::tone(0x385481)
                }
                if bg != bg_default {
                    win.paint_quad(fill(
                        Bounds::new(
                            pos(r, c),
                            size(px(if cell.is_wide() { 2. * cw } else { cw }), px(lh)),
                        ),
                        rgb(bg),
                    ))
                }
                if cell.underline() {
                    win.paint_quad(fill(
                        Bounds::new(pos(r, c) + point(px(0.), px(lh - 2.)), size(px(cw), px(1.))),
                        rgb(fg),
                    ))
                }
                let value = if cell.has_contents() {
                    cell.contents()
                } else {
                    " "
                };
                text.push_str(value);
                let mut ft = f.clone();
                if cell.bold() {
                    ft.weight = FontWeight::BOLD
                }
                let col: Hsla = rgb(fg).into();
                if let Some(prev) = runs
                    .last_mut()
                    .filter(|l| l.color == col && l.font.weight == ft.weight)
                {
                    prev.len += value.len()
                } else {
                    runs.push(TextRun {
                        len: value.len(),
                        font: ft,
                        color: col,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    })
                }
            }
            if !text.trim().is_empty() {
                let line = win
                    .text_system()
                    .shape_line(text.into(), px(sz), &runs, None);
                let _ = line.paint(pos(r, 0), px(lh), win, cx);
            }
        }
        if !screen.hide_cursor() && screen.scrollback() == 0 {
            let (r, c) = screen.cursor_position();
            win.paint_quad(fill(
                Bounds::new(
                    pos(r, c.min(cols - 1)) + point(px(0.), px(1.)),
                    size(px(2.), px(lh - 2.)),
                ),
                rgb(if focused { 0x8bb4ff } else { 0x656972 }),
            ));
        }
        if screen.scrollback() > 0 {
            let fraction = screen.scrollback() as f32 / (screen.scrollback() as f32 + rows as f32);
            win.paint_quad(fill(
                Bounds::new(
                    b.origin
                        + point(
                            b.size.width - px(3.),
                            (b.size.height - px(36.)) * (1. - fraction),
                        ),
                    size(px(3.), px(36.)),
                ),
                rgb(0x646873),
            ))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Input, Keystroke, Terminal};
    #[test]
    fn shrinking_keeps_prompt() {
        let (tx, _) = async_channel::bounded(10);
        let mut t = Terminal::new(tx);
        t.write(b"one\r\ntwo\r\nthree\r\nprompt");
        t.parser.screen_mut().set_size(2, 44);
        assert_eq!(t.parser.screen().contents(), "three\nprompt");
        t.scroll(2);
        assert_eq!(t.parser.screen().contents(), "one\ntwo");
    }
    #[test]
    fn keys_and_cursor() {
        let (tx, rx) = async_channel::bounded(5);
        let mut t = Terminal::new(tx);
        t.write(b"\x1b[32mOK\x1b[0m\x1b[6n");
        assert_eq!(t.parser.screen().contents(), "OK");
        assert!(matches!(rx.try_recv(),Ok(Input::Bytes(v)) if v==b"\x1b[1;3R"));
        t.key(&Keystroke::parse("ctrl-c").unwrap());
        assert!(matches!(rx.try_recv(),Ok(Input::Bytes(v)) if v==[3]));
    }
}

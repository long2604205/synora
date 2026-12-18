use serde::{Deserialize, Serialize};
use std::cell::Cell;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub path: String,
    pub opacity: u8,
    pub anchor: usize,
    pub mode: usize,
    pub scope: usize,
    pub editor: bool,
    pub terminal: bool,
    pub empty: bool,
}
impl Default for Background {
    fn default() -> Self {
        Self {
            path: String::new(),
            opacity: 15,
            anchor: 4,
            mode: 0,
            scope: 1,
            editor: true,
            terminal: true,
            empty: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: usize,
    pub family: String,
    pub ui_size: u8,
    pub editor_size: u8,
    pub background: Background,
    pub menu_icons: bool,
    pub lines: bool,
    pub wrap: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: 0,
            family: "Inter".into(),
            ui_size: 13,
            editor_size: 14,
            background: Background::default(),
            menu_icons: true,
            lines: true,
            wrap: false,
        }
    }
}
impl Prefs {
    pub fn normalize(&mut self) {
        self.theme = self.theme.min(5);
        self.ui_size = self.ui_size.clamp(10, 18);
        self.editor_size = self.editor_size.clamp(9, 36);
        if self.family.trim().is_empty() {
            self.family = "Inter".into()
        }
        self.background.mode = self.background.mode.min(3);
        self.background.scope = self.background.scope.min(1);
        self.background.opacity = self.background.opacity.min(100);
        self.background.anchor = self.background.anchor.min(8);
    }
}
pub const THEMES: [&str; 6] = [
    "Islands Dark",
    "Midnight",
    "Graphite",
    "Islands Light",
    "Glacier",
    "Parchment",
];
// Frame, island, divider, hover, selection, label, secondary label, accent.
const COLORS: [[u32; 8]; 6] = [
    [
        0x26282c, 0x191a1c, 0x303135, 0x34363b, 0x2a4371, 0xd1d3d9, 0x9da2ad, 0x80adff,
    ],
    [
        0x1d2538, 0x111826, 0x303d55, 0x2c3a54, 0x26466d, 0xd6e3f7, 0x97aecb, 0x73c7ff,
    ],
    [
        0x302e35, 0x201e24, 0x403d47, 0x45414c, 0x52416c, 0xe6e0ea, 0xb5aebe, 0xcab1ff,
    ],
    [
        0xf1f2f4, 0xffffff, 0xdfe1e5, 0xe5e8ed, 0xc9ddff, 0x25272d, 0x616776, 0x225fbb,
    ],
    [
        0xe1edf4, 0xf7fcff, 0xcbdfe9, 0xd4e5ef, 0xb6dce9, 0x1b3547, 0x46677d, 0x076a98,
    ],
    [
        0xefe9df, 0xfffcf5, 0xddd5c8, 0xede5d9, 0xf3d9b3, 0x382f2b, 0x71645a, 0x965215,
    ],
];
thread_local! {
    static PALETTE:Cell<usize>=const {Cell::new(0)};
    static SCALE:Cell<f32>=const {Cell::new(1.)};
}
pub fn use_prefs(p: &Prefs) {
    PALETTE.set(p.theme);
    SCALE.set(p.ui_size as f32 / 13.);
}
pub fn scaled(n: f32) -> f32 {
    n * SCALE.get()
}
pub fn light() -> bool {
    PALETTE.get() >= 3
}
pub fn tone(c: u32) -> u32 {
    mapped(PALETTE.get(), c)
}
pub fn paint(c: u32) -> gpui::Rgba {
    gpui::rgb(tone(c))
}
pub fn mapped(i: usize, c: u32) -> u32 {
    if i == 0 {
        return c;
    }
    let p = COLORS[i];
    let l = i >= 3;
    match c {
        0x26282c | 0x202125 | 0x25272b | 0x303237 | 0x303238 | 0x1d2225 => p[0],
        0x191a1c => p[1],
        0x303135 | 0x393b40 | 0x2e3035 | 0x383b41 | 0x3b3d43 | 0x42444b | 0x36383e => p[2],
        0x34363b | 0x40434a | 0x444851 | 0x25282d => p[3],
        0x2a4371 | 0x2a3f60 | 0x30486e | 0x41454c | 0x334f78 | 0x385481 => p[4],
        0xd1d3d9 | 0xd0d2d8 | 0xd5d9e2 | 0xdddfe4 | 0xc3c5cb | 0xc3c7d0 | 0xbfc5d1 | 0xaaaeb6
        | 0xb9c6df | 0xb5c9ed => p[5],
        0x9da2ad | 0xa1a6b1 | 0xa1b4cc | 0xadb8cc | 0x969ba5 | 0x82868f | 0x838790 | 0x606671
        | 0x747985 => p[6],
        0x80adff | 0x94b9ff | 0x9cc2f2 => p[7],
        0x555a64 | 0x44474e | 0x50535a | 0x45484f if l => 0xb6bcc6,
        0x73767c | 0x656971 | 0x6e717a | 0x777b84 | 0x797f89 if l => 0x8a8f98,
        0x68c8bf if l => 0x037872,
        0x77ce99 if l => 0x14763f,
        0xe8946a | 0xe9b86a if l => 0x995611,
        0xf38b87 if l => 0xbb323c,
        0xb5a0f9 if l => 0x794bb3,
        _ => c,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palettes_and_old_config() {
        let mut p: Prefs = serde_json::from_str("{}").unwrap();
        assert_eq!((&*p.family, p.ui_size), ("Inter", 13));
        assert_eq!(
            COLORS
                .map(|p| p[1])
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            6
        );
        for i in 0..6 {
            p.theme = i;
            use_prefs(&p);
            assert_eq!(light(), i >= 3);
            assert!(tone(0x191a1c).abs_diff(tone(0xd1d3d9)) > 0x888888)
        }
        p.background.anchor = 99;
        p.theme = 90;
        p.editor_size = 0;
        p.normalize();
        assert_eq!((p.background.anchor, p.theme, p.editor_size), (8, 5, 9));
    }
}

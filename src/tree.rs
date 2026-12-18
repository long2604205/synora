//! One request at a time so cancellation, opening files and terminal input
//! stay responsive even on slow SSH connections.
use crate::files::Node;
use std::collections::{HashSet, VecDeque};
const BATCH: usize = 96;
const MAX_VISIBLE_AT_ONCE: usize = 5000;
pub struct Walk {
    pending: VecDeque<(String, usize)>,
    waiting: Option<(String, usize)>,
    pub recursive: bool,
    pub paused: bool,
    pub skipped: usize,
    from_root: bool,
    count: usize,
    entries: usize,
}
impl Walk {
    pub fn new(root: String, recursive: bool) -> Self {
        Self {
            from_root: root == "/",
            pending: VecDeque::from([(root, 0)]),
            waiting: None,
            recursive,
            paused: false,
            skipped: 0,
            count: 0,
            entries: 0,
        }
    }
    pub fn resume(&mut self) {
        self.paused = false;
        self.count = 0;
        self.entries = 0;
    }
    pub fn next(&mut self) -> Option<String> {
        if self.waiting.is_some() || self.pending.is_empty() {
            return None;
        }
        if self.recursive && (self.count >= BATCH || self.entries >= MAX_VISIBLE_AT_ONCE) {
            self.paused = true;
            return None;
        }
        self.count += 1;
        self.waiting = self.pending.pop_front();
        self.waiting.as_ref().map(|p| p.0.clone())
    }
    pub fn accepts(&self, path: &str) -> bool {
        self.waiting.as_ref().is_some_and(|(p, _)| p == path)
    }
    pub fn receive(&mut self, children: Option<&[Node]>, hidden: bool, expanded: &HashSet<String>) {
        let Some((_, depth)) = self.waiting.take() else {
            return;
        };
        let Some(nodes) = children else {
            self.skipped += 1;
            return;
        };
        self.entries += nodes.len();
        for n in nodes {
            if !n.dir || (!hidden && n.name.starts_with('.')) {
                continue;
            }
            if !self.recursive && !expanded.contains(&n.path) {
                continue;
            }
            // Never walk the kernel, device tree or all mounted Windows drives
            // by accident. Each can still be opened explicitly.
            if depth >= 70
                || (self.recursive
                    && self.from_root
                    && depth == 0
                    && matches!(n.path.as_str(), "/dev" | "/sys" | "/proc" | "/run" | "/mnt"))
            {
                self.skipped += 1;
                continue;
            }
            self.pending.push_back((n.path.clone(), depth + 1));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn folder(path: &str) -> Node {
        Node {
            name: path.rsplit('/').next().unwrap().to_owned(),
            dir: true,
            path: path.to_owned(),
        }
    }
    #[test]
    fn breadth_first_ignores_hidden_and_virtual_dirs() {
        let mut w = Walk::new("/".into(), true);
        let open = HashSet::new();
        assert_eq!(w.next().as_deref(), Some("/"));
        assert!(w.next().is_none());
        w.receive(
            Some(&[
                folder("/a"),
                folder("/proc"),
                folder("/.hidden"),
                folder("/b"),
            ]),
            false,
            &open,
        );
        assert_eq!(w.next().as_deref(), Some("/a"));
        w.receive(Some(&[folder("/a/sub")]), false, &open);
        assert_eq!(w.next().as_deref(), Some("/b"));
        w.receive(None, false, &open);
        assert_eq!(w.next().as_deref(), Some("/a/sub"));
        w.receive(Some(&[]), false, &open);
        assert_eq!(w.skipped, 2);
        assert!(w.next().is_none() && !w.paused);
    }
    #[test]
    fn batch_is_resumable() {
        let mut walk = Walk::new("/project".into(), true);
        let nodes = (0..BATCH + 1)
            .map(|i| folder(&format!("/project/{i}")))
            .collect::<Vec<_>>();
        let open = HashSet::new();
        assert!(walk.next().is_some());
        walk.receive(Some(&nodes), true, &open);
        let mut count = 0;
        while walk.next().is_some() {
            walk.receive(Some(&[]), true, &open);
            count += 1
        }
        assert!(walk.paused);
        walk.resume();
        while walk.next().is_some() {
            walk.receive(Some(&[]), true, &open);
            count += 1
        }
        assert_eq!(count, nodes.len());
    }
}

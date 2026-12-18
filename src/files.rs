use crate::backend::{Event, Remote, home};
use anyhow::{Result, bail, ensure};
use async_channel::{Receiver, Sender};
use russh::ChannelMsg;
use russh_sftp::{client::SftpSession, protocol::OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const LIMIT: usize = 8 * 1024 * 1024;
const TRANSFER: usize = 64 * 1024 * 1024;
#[derive(Clone, Debug)]
pub struct Node {
    pub path: String,
    pub name: String,
    pub dir: bool,
}
pub enum Job {
    List(String),
    Read(String),
    Rename(String, String),
    Delete(String, bool),
    Write(String, Vec<u8>, Vec<u8>),
    New(String, bool),
    Upload(PathBuf, String),
    Download(String, PathBuf),
}
#[derive(Clone)]
pub enum Drive {
    Local,
    Wsl(String),
    Remote(Remote, Option<Arc<SftpSession>>),
}
pub fn join(dir: &str, name: &str, local: bool) -> String {
    if local {
        Path::new(dir).join(name).to_string_lossy().into()
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}
pub fn parent(path: &str, local: bool) -> String {
    if local {
        Path::new(path)
            .parent()
            .unwrap_or(Path::new(path))
            .to_string_lossy()
            .into()
    } else {
        path.rsplit_once('/')
            .map(|(a, _)| if a.is_empty() { "/" } else { a })
            .unwrap_or("/")
            .into()
    }
}
pub fn leaf(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}
pub fn valid_name(n: &str) -> bool {
    !n.trim().is_empty() && n != "." && n != ".." && !n.contains(['/', '\\', '\0', '\r', '\n'])
}
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
pub fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn read_disk(p: &Path, max: usize) -> Result<Vec<u8>> {
    let b = read_disk_prefix(p, max + 1)?;
    ensure!(b.len() <= max, "File exceeds {} MiB limit", max >> 20);
    Ok(b)
}
fn read_disk_prefix(p: &Path, max: usize) -> Result<Vec<u8>> {
    ensure!(fs::metadata(p)?.is_file(), "Not a regular file");
    let mut b = Vec::new();
    fs::File::open(p)?.take(max as u64).read_to_end(&mut b)?;
    Ok(b)
}
fn create_disk(p: &Path, b: &[u8]) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(p)?;
    f.write_all(b)?;
    f.sync_all()?;
    Ok(())
}
fn save_disk(path: &str, old: &[u8], new: &[u8]) -> Result<()> {
    let p = Path::new(path);
    ensure!(
        p.symlink_metadata()?.is_file(),
        "Open the original file to save changes"
    );
    ensure!(
        read_disk(p, LIMIT)? == old,
        "File changed on disk. Reopen it before saving."
    );
    let meta = p.metadata()?;
    ensure!(!meta.permissions().readonly(), "File is read only");
    let tmp = p.with_file_name(format!(
        ".synora.{}.{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut opt = fs::OpenOptions::new();
    opt.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.mode(0o600);
    }
    let mut f = opt.open(&tmp)?;
    let res = (|| {
        f.write_all(new)?;
        f.sync_all()?;
        drop(f);
        fs::set_permissions(&tmp, meta.permissions())?;
        ensure!(read_disk(p, LIMIT)? == old, "File changed while saving");
        fs::rename(&tmp, p)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}
fn save_cmd(path: &str, old: &[u8], new: &[u8]) -> String {
    format!(
        r#"set -eu
p={}
[ -f "$p" ] && [ ! -L "$p" ] && [ -w "$p" ] || {{ echo 'Open a writable regular file' >&2; exit 1; }}
[ "$(stat -c %u -- "$p")" = "$(id -u)" ] || {{ echo 'Only the owner can replace this file' >&2; exit 1; }}
tmp=$(mktemp -- "$p.synora.XXXXXXXX")
trap 'rm -f -- "$tmp"' EXIT
cat >"$tmp"
[ "$(sha256sum <"$tmp" | cut -d ' ' -f1)" = '{}' ] || {{ echo 'Incomplete write' >&2; exit 1; }}
gid=$(stat -c %g -- "$p")
mode=$(stat -c %a -- "$p")
[ "$(stat -c %g -- "$tmp")" = "$gid" ] || chgrp "$gid" "$tmp"
chmod "$mode" "$tmp"
[ "$(sha256sum <"$p" | cut -d ' ' -f1)" = '{}' ] || {{ echo 'File changed on server. Reopen before saving.' >&2; exit 1; }}
mv -fT -- "$tmp" "$p"
"#,
        quote(path),
        hash(new),
        hash(old)
    )
}
// Shell builtins only. Prefix each glob with ./ so leading dashes are safe.
// NUL framing keeps tabs and newlines intact, and links are leaves.
fn list_cmd(path: &str) -> String {
    format!(
        r#"export LC_ALL=C
cd {} || exit 1
[ -r . ] && [ -x . ] || {{ echo "Cannot read directory" >&2; exit 1; }}
for f in ./* ./.[!.]* ./..?*; do
  kind=f
  if [ -L "$f" ]; then kind=l
  elif [ -d "$f" ]; then kind=d
  elif [ ! -e "$f" ]; then continue
  fi
  printf '%s%s\000' "$kind" "$f"
done
"#,
        quote(path)
    )
}
fn listing(bytes: &[u8]) -> impl Iterator<Item = (&str, bool)> {
    bytes.split(|b| *b == 0).filter_map(|v| {
        let (k, raw) = v.split_first()?;
        if !matches!(k, b'f' | b'd' | b'l') {
            return None;
        }
        Some((
            std::str::from_utf8(raw).ok()?.strip_prefix("./")?,
            *k == b'd',
        ))
    })
}
fn rename_cmd(src: &str, dst: &str) -> String {
    format!(
        r#"set -eu
old={}
dest={}
[ ! -e "$dest" ] && [ ! -L "$dest" ] || {{ echo 'Name already exists' >&2; exit 1; }}
mv -nT -- "$old" "$dest"
[ ! -e "$old" ] && [ ! -L "$old" ]"#,
        quote(src),
        quote(dst)
    )
}
impl Drive {
    pub async fn exec(&self, script: &str, body: Option<Vec<u8>>) -> Result<Vec<u8>> {
        self.exec_limited(script, body, 524288).await
    }
    async fn exec_limited(
        &self,
        script: &str,
        body: Option<Vec<u8>>,
        limit: usize,
    ) -> Result<Vec<u8>> {
        match self {
            Self::Remote(session, _) => {
                let mut ch = session.channel_open_session().await?;
                ch.exec(true, format!("sh -c {}", quote(script))).await?;
                if let Some(data) = body {
                    ch.data_bytes(data).await?
                }
                ch.eof().await?;
                let mut bytes = Vec::new();
                let mut err = Vec::new();
                let mut ok = false;
                while let Some(m) = ch.wait().await {
                    match m {
                        ChannelMsg::Data { data } => bytes.extend_from_slice(&data),
                        ChannelMsg::ExtendedData { data, .. } => err.extend_from_slice(&data),
                        ChannelMsg::ExitStatus { exit_status } => ok = exit_status == 0,
                        ChannelMsg::Failure => bail!("Exec unavailable on server"),
                        ChannelMsg::Close => break,
                        _ => {}
                    }
                    ensure!(
                        bytes.len() <= limit && err.len() <= 524288,
                        "Unexpected command output"
                    )
                }
                ensure!(
                    ok,
                    "Remote command failed. {}",
                    String::from_utf8_lossy(&err).trim()
                );
                Ok(bytes)
            }
            Self::Wsl(distro) => {
                let d = distro.clone();
                let s = script.to_owned();
                tokio::task::spawn_blocking(move || {
                    let mut c = Command::new("wsl.exe");
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        c.creation_flags(0x08000000);
                    }
                    if !d.is_empty() {
                        c.args(["-d", &d]);
                    }
                    let mut child = c
                        .args(["--exec", "sh", "-c", &s])
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()?;
                    if let Some(b) = body {
                        child.stdin.take().unwrap().write_all(&b)?;
                    }
                    let o = child.wait_with_output()?;
                    ensure!(
                        o.status.success(),
                        "WSL command failed. {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    );
                    Ok(o.stdout)
                })
                .await?
            }
            Self::Local => bail!("Expected a Linux session"),
        }
    }
    async fn list(&self, p: &str) -> Result<Vec<Node>> {
        let mut nodes = Vec::new();
        let mut add = |name: String, dir: bool| {
            if name == "." || name == ".." || name.contains(['\0', '/']) || name.is_empty() {
                return;
            }
            nodes.push(Node {
                path: join(p, &name, matches!(self, Self::Local)),
                name,
                dir,
            })
        };
        match self {
            Self::Local => {
                for e in fs::read_dir(p)?.flatten() {
                    if let Ok(name) = e.file_name().into_string() {
                        add(name, e.file_type().is_ok_and(|t| t.is_dir()))
                    }
                }
            }
            Self::Remote(_, Some(s)) => {
                for e in s.read_dir(p).await? {
                    add(e.file_name(), e.file_type().is_dir())
                }
            }
            _ => {
                let out = self.exec(&list_cmd(p), None).await?;
                for (name, dir) in listing(&out) {
                    add(name.to_string(), dir);
                }
            }
        }
        nodes.sort_by_cached_key(|n| (!n.dir, n.name.to_lowercase()));
        Ok(nodes)
    }
    async fn read_prefix(&self, p: &str, max: usize) -> Result<Vec<u8>> {
        let bytes = match self {
            Self::Local => read_disk_prefix(Path::new(p), max)?,
            Self::Remote(_, Some(s)) => {
                ensure!(
                    s.metadata(p).await?.file_type().is_file(),
                    "Not a regular file"
                );
                let mut b = Vec::new();
                s.open(p)
                    .await?
                    .take(max as u64)
                    .read_to_end(&mut b)
                    .await?;
                b
            }
            _ => {
                self.exec_limited(
                    &format!("test -f {0} && head -c {1} -- {0}", quote(p), max),
                    None,
                    max,
                )
                .await?
            }
        };
        Ok(bytes)
    }
    async fn create(&self, p: &str, dir: bool, b: Vec<u8>) -> Result<()> {
        match self {
            Self::Local => {
                if dir {
                    fs::create_dir(p)?
                } else {
                    create_disk(Path::new(p), &b)?
                }
            }
            Self::Remote(_, Some(s)) => {
                if dir {
                    s.create_dir(p).await?
                } else {
                    let mut f = s
                        .open_with_flags(
                            p,
                            OpenFlags::CREATE | OpenFlags::WRITE | OpenFlags::EXCLUDE,
                        )
                        .await?;
                    f.write_all(&b).await?;
                    f.shutdown().await?;
                }
            }
            _ => {
                if dir {
                    self.exec(&format!("mkdir -- {}", quote(p)), None).await?;
                } else {
                    self.exec(&format!("set -C; cat > {}", quote(p)), Some(b))
                        .await?;
                }
            }
        }
        Ok(())
    }
    async fn rename(&self, src: &str, name: &str) -> Result<String> {
        ensure!(valid_name(name), "Enter a single file or folder name");
        let local = matches!(self, Self::Local);
        ensure!(
            !src.is_empty() && parent(src, local) != src,
            "Cannot rename a root"
        );
        let dst = join(&parent(src, local), name, local);
        match self {
            Self::Local => {
                match Path::new(&dst).symlink_metadata() {
                    Ok(_) => bail!("Name already exists"),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.into()),
                }
                fs::rename(src, &dst)?;
            }
            Self::Remote(_, Some(s)) => {
                ensure!(
                    s.symlink_metadata(&dst).await.is_err(),
                    "Name already exists"
                );
                s.rename(src, &dst).await?;
            }
            _ => {
                self.exec(&rename_cmd(src, &dst), None).await?;
            }
        }
        Ok(dst)
    }
    async fn delete(&self, p: &str, dir: bool) -> Result<()> {
        ensure!(
            !p.is_empty() && parent(p, matches!(self, Self::Local)) != p,
            "Cannot delete a root"
        );
        match self {
            Self::Local => {
                if dir {
                    fs::remove_dir(p)?
                } else {
                    fs::remove_file(p)?
                }
            }
            Self::Remote(_, Some(s)) => {
                if dir {
                    s.remove_dir(p).await?
                } else {
                    s.remove_file(p).await?
                }
            }
            _ => {
                // No recursive deletes, including for remote filesystems.
                let op = if dir { "rmdir" } else { "rm" };
                self.exec(&format!("{op} -- {}", quote(p)), None).await?;
            }
        }
        Ok(())
    }
    async fn run(&self, j: Job) -> Result<Event> {
        Ok(match j {
            Job::List(p) => Event::Listing(p.clone(), self.list(&p).await?),
            Job::Rename(src, name) => {
                let dst = self.rename(&src, &name).await?;
                Event::Changed(src, Some(dst))
            }
            Job::Delete(p, dir) => {
                self.delete(&p, dir).await?;
                Event::Changed(p, None)
            }
            Job::Read(p) => {
                let mut b = self.read_prefix(&p, crate::preview::MAX_READ + 1).await?;
                let partial = b.len() > crate::preview::MAX_READ;
                b.truncate(crate::preview::MAX_READ);
                tokio::task::spawn_blocking(move || {
                    let prepared = crate::preview::Prepared::new(&p, &b, partial);
                    Event::Opened(p, b, Box::new(prepared))
                })
                .await?
            }
            Job::Write(p, old, new) => {
                ensure!(new.len() <= LIMIT, "Editor limit is 8 MiB");
                if matches!(self, Self::Local) {
                    save_disk(&p, &old, &new)?
                } else {
                    self.exec(&save_cmd(&p, &old, &new), Some(new.clone()))
                        .await?;
                }
                Event::Saved(p, new)
            }
            Job::New(p, dir) => {
                self.create(&p, dir, Vec::new()).await?;
                Event::Created(p, dir)
            }
            Job::Upload(src, dst) => {
                let b = read_disk(&src, TRANSFER)?;
                self.create(&dst, false, b).await?;
                Event::Notice(format!("Uploaded {}", leaf(&dst)))
            }
            Job::Download(src, dst) => {
                let b = self.read_prefix(&src, TRANSFER + 1).await?;
                ensure!(b.len() <= TRANSFER, "Download limit is 64 MiB");
                create_disk(&dst, &b)?;
                Event::Notice(format!("Saved to {}", dst.display()))
            }
        })
    }
    pub async fn serve(self, rx: Receiver<Job>, tx: Sender<Event>) {
        let root = match &self {
            Self::Local => home(),
            Self::Wsl(_) | Self::Remote(..) => "/".to_string(),
        };
        let _ = tx.send(Event::Root(root)).await;
        while let Ok(j) = rx.recv().await {
            let listing = if let Job::List(p) = &j {
                Some(p.clone())
            } else {
                None
            };
            let event = match tokio::time::timeout(Duration::from_secs(65), self.run(j)).await {
                Ok(Ok(e)) => e,
                Ok(Err(e)) => Event::Error(format!("{e:#}")),
                Err(_) => {
                    Event::Error("File operation timed out. Refresh to check its state.".into())
                }
            };
            let event = match (listing, event) {
                (Some(p), Event::Error(error)) => Event::ListFailed(p, error),
                (_, event) => event,
            };
            if tx.send(event).await.is_err() {
                break;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        assert_eq!(join("/", "x", false), "/x");
        assert_eq!(parent("/x", false), "/");
        assert!(!valid_name("../x"));
        assert!(valid_name("my file.rs"));
    }
    #[test]
    fn conflict_and_bytes() {
        let p = std::env::temp_dir().join(format!("synora-{}-local", std::process::id()));
        let path = p.to_str().unwrap();
        create_disk(&p, b"old").unwrap();
        assert!(create_disk(&p, b"new").is_err());
        save_disk(path, b"old", "mới\r\n".as_bytes()).unwrap();
        assert!(save_disk(path, b"old", b"bad").is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "mới\r\n");
        fs::remove_file(p).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn linux_atomic() {
        let path = std::env::temp_dir().join(format!("synora 'test $x-{}", std::process::id()));
        let p = path.to_str().unwrap();
        create_disk(&path, b"hello").unwrap();
        let run = || {
            let mut child = Command::new("sh")
                .args(["-c", &save_cmd(p, b"hello", b"world")])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(b"world").unwrap();
            child.wait().unwrap().success()
        };
        assert!(run());
        assert!(!run());
        assert_eq!(fs::read(&path).unwrap(), b"world");
        fs::remove_file(path).unwrap();
    }
}

#[cfg(all(unix, test))]
mod compatibility {
    use super::*;
    fn shell(cmd: &str, body: &[u8]) -> std::process::Output {
        let mut child = Command::new("sh")
            .args(["-c", cmd])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(body).unwrap();
        child.wait_with_output().unwrap()
    }
    #[test]
    fn portable_list_and_save() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let base = std::env::temp_dir().join(format!("synora-compat-{}-' $VAR", std::process::id()));
        fs::create_dir(&base).unwrap();
        let dir = base.to_str().unwrap();
        let empty = shell(&list_cmd(dir), b"");
        assert!(empty.status.success() && empty.stdout.is_empty());
        let names = [
            ".env",
            "..hidden",
            "-q",
            "code.rs",
            "thư mục.txt",
            "a\\b",
            "a\nb",
            "'\"$()&*",
        ];
        for n in names {
            fs::write(base.join(n), b"before").unwrap()
        }
        fs::create_dir(base.join("src")).unwrap();
        symlink(&base, base.join("loop")).unwrap();
        symlink("missing", base.join("broken")).unwrap();
        let out = shell(&list_cmd(dir), b"");
        assert!(out.status.success(), "{:?}", out.stderr);
        let nodes: Vec<_> = listing(&out.stdout).collect();
        assert_eq!(nodes.len(), names.len() + 3);
        for n in names {
            assert!(nodes.contains(&(n, false)));
        }
        assert!(nodes.contains(&("src", true)) && nodes.contains(&("loop", false)));
        let p = base.join("code.rs");
        fs::set_permissions(&p, fs::Permissions::from_mode(0o750)).unwrap();
        let save = save_cmd(p.to_str().unwrap(), b"before", b"after");
        let out = shell(&save, b"after");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(fs::read(&p).unwrap(), b"after");
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o750
        );
        assert!(!shell(&save, b"after").status.success());
        let dst = base.join("new 'name");
        let cmd = |to: &Path| rename_cmd(p.to_str().unwrap(), to.to_str().unwrap());
        assert!(!shell(&cmd(&base.join("broken")), b"").status.success());
        assert!(shell(&cmd(&dst), b"").status.success());
        assert_eq!(fs::read(dst).unwrap(), b"after");
        fs::remove_dir_all(&base).unwrap();
    }
    #[tokio::test]
    async fn local_context_actions() {
        let base = std::env::temp_dir().join(format!("synora-ops-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let p = base.join("file");
        let src = p.to_str().unwrap();
        fs::write(&p, b"before").unwrap();
        assert!(
            Drive::Local
                .delete(base.to_str().unwrap(), true)
                .await
                .is_err()
        );
        assert!(Drive::Local.rename(src, "../x").await.is_err());
        assert!(Drive::Local.rename(src, "file").await.is_err());
        let dst = Drive::Local.rename(src, "renamed").await.unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"before");
        Drive::Local.delete(&dst, false).await.unwrap();
        Drive::Local
            .delete(base.to_str().unwrap(), true)
            .await
            .unwrap();
    }
}

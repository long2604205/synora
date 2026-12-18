use crate::{
    files::{Drive, Job, Node},
    metrics::{Counter, Local, Metrics, SAMPLE},
};
use anyhow::{Context, Result, bail, ensure};
use async_channel::{Receiver, Sender};
use russh::{
    ChannelMsg, client,
    keys::PublicKeyOrCertificate,
    keys::{HashAlg, PrivateKeyWithHashAlg, load_secret_key},
};
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    time::Duration,
};
use tokio::{runtime::Runtime, time::timeout};
use zeroize::Zeroizing;

pub type Secret = Zeroizing<String>;
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum Kind {
    Local,
    Wsl,
    Ssh,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Windows",
            Self::Ssh => "SSH",
            Self::Wsl => "WSL",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub kind: Kind,
    pub host: String,
    pub user: String,
    pub port: u16,
    pub key: String,
}
impl Profile {
    pub fn new(kind: Kind) -> Self {
        Self {
            name: kind.label().into(),
            kind,
            host: String::new(),
            user: String::new(),
            port: 22,
            key: String::new(),
        }
    }
    pub fn endpoint(&self) -> String {
        format!("[{}]:{}", self.host.to_lowercase(), self.port)
    }
    pub fn wsl(name: &str) -> Self {
        Self {
            name: name.into(),
            host: name.into(),
            ..Self::new(Kind::Wsl)
        }
    }
    // Keep Linux paths in the file protocol. Only the UI uses the UNC alias.
    pub fn display_path(&self, path: &str) -> String {
        if self.kind != Kind::Wsl || !path.starts_with('/') {
            return path.to_owned();
        }
        let root = format!(r"\\wsl.localhost\{}", self.host);
        if path == "/" {
            root
        } else {
            format!("{}{}", root, path.replace('/', r"\"))
        }
    }
    pub fn parse_path(&self, path: &str) -> Option<String> {
        if self.kind == Kind::Local {
            return Path::new(path).is_absolute().then(|| path.to_owned());
        }
        if path.starts_with('/') {
            return Some(path.into());
        }
        if self.kind != Kind::Wsl {
            return None;
        }
        let mut parts = path.strip_prefix(r"\\")?.split('\\');
        if !parts.next()?.eq_ignore_ascii_case("wsl.localhost")
            || !parts.next()?.eq_ignore_ascii_case(&self.host)
        {
            return None;
        }
        Some(format!("/{}", parts.collect::<Vec<_>>().join("/")))
    }
    pub fn detail(&self) -> String {
        match self.kind {
            Kind::Local => "Local".into(),
            Kind::Wsl => self.display_path("/"),
            Kind::Ssh => format!(
                "{}@{}{}",
                self.user,
                self.host,
                if self.port == 22 {
                    String::new()
                } else {
                    format!(":{}", self.port)
                }
            ),
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.name.trim().is_empty(), "Enter a session name");
        if self.kind == Kind::Ssh {
            ensure!(
                !self.host.is_empty() && !self.user.is_empty() && self.port != 0,
                "Host, username and a valid port are required"
            );
            ensure!(
                !self.host.contains(char::is_whitespace),
                "Enter a host name or IP address"
            );
        }
        if self.kind == Kind::Wsl {
            ensure!(
                !self.host.is_empty()
                    && !self.host.starts_with('-')
                    && !self.host.contains(['/', '\\']),
                "Invalid distribution"
            )
        }
        Ok(())
    }
}
pub fn home() -> String {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into())
}
pub fn data_dir() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap_or(Path::new("."))
        .join("data")
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profiles: Vec<Profile>,
    pub hosts: std::collections::BTreeMap<String, String>,
    pub font_size: u8,
    pub appearance: crate::appearance::Prefs,
    pub hidden: bool,
}
impl Config {
    pub fn load() -> Result<Self> {
        let path = data_dir().join("sessions.json");
        let mut config: Self = if path.try_exists()? {
            serde_json::from_slice(&fs::read(path)?)?
        } else {
            Self::default()
        };
        if config.font_size == 0 {
            config.font_size = 14
        }
        config.font_size = config.font_size.clamp(9, 36);
        config.appearance.normalize();
        Ok(config)
    }
    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(data_dir())?;
        let p = data_dir().join("sessions.json");
        let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, p)?;
        Ok(())
    }
}

pub enum Event {
    Trust(String, Sender<bool>),
    Online,
    Data(Vec<u8>),
    Root(String),
    Listing(String, Vec<Node>),
    ListFailed(String, String),
    Changed(String, Option<String>),
    Opened(String, Vec<u8>, Box<crate::preview::Prepared>),
    Saved(String, Vec<u8>),
    Created(String, bool),
    Notice(String),
    Error(String),
    Stats(Metrics),
    NoStats,
    End(String),
}
pub enum Input {
    Bytes(Vec<u8>),
    Size(u16, u16),
}
pub struct Link {
    pub input: Sender<Input>,
    pub jobs: Sender<Job>,
    pub events: Receiver<Event>,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.input.close();
        self.jobs.close();
        self.events.close();
    }
}
pub static RT: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap()
});
impl Link {
    pub fn start(p: Profile, password: Secret, pinned: Option<String>) -> Self {
        let (input, rx) = async_channel::bounded(1024);
        let (jobs, files) = async_channel::bounded(64);
        let (sink, events) = async_channel::bounded(192);
        RT.spawn(async move {
            let result = if p.kind == Kind::Ssh {
                ssh(p, password, pinned, rx, files, sink.clone()).await
            } else {
                native(p, rx, files, sink.clone()).await
            };
            let msg = match result {
                Ok(()) => "Session ended".to_string(),
                Err(e) => format!("{e:#}"),
            };
            let _ = sink.send(Event::End(msg)).await;
        });
        Self {
            input,
            jobs,
            events,
        }
    }
}
pub struct Host {
    out: Sender<Event>,
    pinned: Option<String>,
}
impl client::Handler for Host {
    type Error = anyhow::Error;
    async fn check_server_key(&mut self, k: &PublicKeyOrCertificate) -> Result<bool> {
        let key = k.public_key();
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        if let Some(old) = &self.pinned {
            ensure!(
                old == &fingerprint,
                "Host key changed. Connection blocked. Received {fingerprint}"
            );
            return Ok(true);
        }
        let (reply, wait) = async_channel::bounded(1);
        self.out
            .send(Event::Trust(fingerprint.clone(), reply))
            .await
            .map_err(|_| anyhow::anyhow!("Closed"))?;
        let ok = wait.recv().await.unwrap_or(false);
        if ok {
            self.pinned = Some(fingerprint)
        }
        Ok(ok)
    }
}
pub type Remote = Arc<client::Handle<Host>>;
async fn ssh(
    p: Profile,
    password: Secret,
    pinned: Option<String>,
    rx: Receiver<Input>,
    files: Receiver<Job>,
    out: Sender<Event>,
) -> Result<()> {
    p.validate()?;
    let cfg = client::Config {
        keepalive_interval: Some(Duration::from_secs(25)),
        keepalive_max: 3,
        ..Default::default()
    };
    let addr = (p.host.as_str(), p.port);
    let socket = timeout(
        Duration::from_secs(15),
        tokio::net::TcpStream::connect(addr),
    )
    .await
    .context("Connection timed out")??;
    socket.set_nodelay(true)?;
    let mut session = timeout(
        Duration::from_secs(120),
        client::connect_stream(
            Arc::new(cfg),
            socket,
            Host {
                out: out.clone(),
                pinned,
            },
        ),
    )
    .await
    .context("Host verification timed out")??;
    let user = p.user.clone();
    let result = timeout(Duration::from_secs(35), async {
        if !p.key.is_empty() || password.is_empty() {
            let path = if p.key.is_empty() {
                Path::new(&home()).join(".ssh/id_ed25519")
            } else {
                PathBuf::from(&p.key)
            };
            let key = load_secret_key(&path, (!password.is_empty()).then_some(password.as_str()))
                .with_context(|| {
                format!(
                    "Cannot open key {}. Enter a password or select a key.",
                    path.display()
                )
            })?;
            let algo = session.best_supported_rsa_hash().await?.flatten();
            Ok::<_, anyhow::Error>(
                session
                    .authenticate_publickey(user, PrivateKeyWithHashAlg::new(Arc::new(key), algo))
                    .await?,
            )
        } else {
            Ok(session
                .authenticate_password(user, password.as_str())
                .await?)
        }
    })
    .await
    .context("Authentication timed out")??;
    drop(password);
    ensure!(
        result.success(),
        "Authentication failed. Check username, password or SSH key."
    );
    let mut ch = session.channel_open_session().await?;
    ch.request_pty(true, "xterm-256color", 100, 30, 0, 0, &[])
        .await?;
    ch.request_shell(true).await?;
    let session = Arc::new(session);
    let _ = out.send(Event::Online).await;
    let metrics = monitor(Drive::Remote(session.clone(), None), out.clone());
    let sess = session.clone();
    let sink = out.clone();
    let worker = tokio::spawn(async move {
        let sftp = timeout(Duration::from_secs(18), async {
            let c = sess.channel_open_session().await?;
            c.request_subsystem(true, "sftp").await?;
            Ok::<_, anyhow::Error>(SftpSession::new(c.into_stream()).await?)
        })
        .await;
        match sftp {
            Ok(Ok(s)) => {
                s.set_timeout(25);
                Drive::Remote(sess, Some(Arc::new(s)))
                    .serve(files, sink)
                    .await
            }
            _ => {
                let _ = sink
                    .send(Event::Error(
                        "SFTP unavailable on this host. Terminal is still available.".into(),
                    ))
                    .await;
            }
        }
    });
    let result:Result<()>=async{
  loop{tokio::select!{
   msg=ch.wait()=>match msg{
    Some(ChannelMsg::Data{data})|Some(ChannelMsg::ExtendedData{data,..})=>{if out.send(Event::Data(data.to_vec())).await.is_err(){break}},
    Some(ChannelMsg::Failure)=>bail!("Server rejected the interactive shell or PTY"),
    None|Some(ChannelMsg::Close)|Some(ChannelMsg::Eof)=>break,_=>{}
   },
   i=rx.recv()=>match i{
    Ok(Input::Bytes(bytes))=>ch.data_bytes(bytes).await?,
    Ok(Input::Size(rows,cols))=>ch.window_change(cols as u32,rows as u32,0,0).await?,
    Err(_)=>break
   }
  }}
  Ok(())
 }.await;
    metrics.abort();
    worker.abort();
    let _ = session
        .disconnect(russh::Disconnect::ByApplication, "", "en")
        .await;
    result
}
fn monitor(drive: Drive, out: Sender<Event>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut counters = Counter::default();
        let mut local = None;
        loop {
            if out.is_closed() {
                break;
            }
            let m = if matches!(drive, Drive::Local) {
                let result = tokio::task::spawn_blocking(move || {
                    let mut sys = local.take().unwrap_or_else(Local::new);
                    let m = sys.sample();
                    (sys, m)
                })
                .await;
                if let Ok((state, m)) = result {
                    local = Some(state);
                    Some(m)
                } else {
                    break;
                }
            } else {
                match timeout(Duration::from_secs(12), drive.exec(SAMPLE, None)).await {
                    Ok(Ok(b)) => counters.parse(&b).ok(),
                    _ => None,
                }
            };
            let wait = if m.is_none() { 12 } else { 3 };
            if out
                .send(m.map(Event::Stats).unwrap_or(Event::NoStats))
                .await
                .is_err()
            {
                break;
            }
            tokio::time::sleep(Duration::from_secs(wait)).await;
        }
    })
}
async fn native(
    p: Profile,
    rx: Receiver<Input>,
    files: Receiver<Job>,
    out: Sender<Event>,
) -> Result<()> {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    p.validate()?;
    let drive = if p.kind == Kind::Wsl {
        Drive::Wsl(p.host.clone())
    } else {
        Drive::Local
    };
    let sink = out.clone();
    let (mut child, mut writer, master, mut reader) = tokio::task::spawn_blocking(move || {
        let pair = native_pty_system().openpty(PtySize {
            rows: 30,
            cols: 100,
            ..Default::default()
        })?;
        let mut cmd = if p.kind == Kind::Wsl {
            let mut cmd = CommandBuilder::new("wsl.exe");
            if !p.host.is_empty() {
                cmd.args(["-d", p.host.as_str()])
            }
            cmd.args(["--cd", "/"]);
            cmd
        } else {
            let mut cmd = if cfg!(windows) {
                let mut c = CommandBuilder::new("powershell.exe");
                c.args(["-NoLogo", "-NoExit"]);
                c
            } else {
                CommandBuilder::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into()))
            };
            cmd.cwd(home());
            cmd
        };
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        Ok::<_, anyhow::Error>((child, writer, pair.master, reader))
    })
    .await??;
    let _ = out.send(Event::Online).await;
    let stats = monitor(drive.clone(), out.clone());
    let worker = tokio::spawn(drive.serve(files, out));
    let mut killer = child.clone_killer();
    let (ended, done) = async_channel::bounded::<()>(1);
    std::thread::spawn(move || {
        let mut buf = [0; 16384];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || sink.send_blocking(Event::Data(buf[..n].to_vec())).is_err() {
                break;
            }
        }
    });
    let input = rx.clone();
    std::thread::spawn(move || {
        while let Ok(i) = input.recv_blocking() {
            match i {
                Input::Bytes(bytes) => {
                    if writer
                        .write_all(&bytes)
                        .and_then(|_| writer.flush())
                        .is_err()
                    {
                        break;
                    }
                }
                Input::Size(rows, cols) => {
                    let _ = master.resize(PtySize {
                        rows,
                        cols,
                        ..Default::default()
                    });
                }
            }
        }
        let _ = killer.kill();
    });
    std::thread::spawn(move || {
        let _ = child.wait();
        let _ = ended.send_blocking(());
    });
    let _ = done.recv().await;
    rx.close();
    worker.abort();
    stats.abort();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_changed_host_key() {
        let (out, _) = async_channel::bounded(1);
        let mut host = Host {
            out,
            pinned: Some("SHA256:old".into()),
        };
        let key = russh::keys::PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJQzRX87jV1YjpLzBqfS2mjmJm0VJDSsD4b6xGc0y0AM",
        )
        .unwrap();
        use russh::client::Handler;
        let err = RT.block_on(host.check_server_key(&key.into())).unwrap_err();
        assert!(err.to_string().contains("Host key changed"));
    }
    #[test]
    fn format_profile() {
        let mut p = Profile::new(Kind::Ssh);
        assert!(p.validate().is_err());
        p.user = "dev".into();
        p.host = "localhost".into();
        p.port = 2222;
        assert!(p.validate().is_ok());
        assert_eq!(p.detail(), "dev@localhost:2222");
        assert!(!serde_json::to_string(&p).unwrap().contains("password"))
    }
    #[test]
    fn native_io() {
        let l = Link::start(Profile::new(Kind::Local), Secret::default(), None);
        std::thread::sleep(Duration::from_secs(3));
        l.input
            .send_blocking(Input::Bytes(if cfg!(windows) {
                b"echo (6*7)\r".to_vec()
            } else {
                b"echo $((6*7))\r".to_vec()
            }))
            .ok();
        RT.block_on(async {
            timeout(Duration::from_secs(12), async {
                let mut text = String::new();
                while let Ok(e) = l.events.recv().await {
                    if let Event::Data(b) = e {
                        let chunk = String::from_utf8_lossy(&b);
                        text += &chunk;
                        if chunk.contains("\x1b[6n") {
                            let _ = l.input.send_blocking(Input::Bytes(b"\x1b[1;1R".to_vec()));
                        }
                        if text.contains("42") {
                            return;
                        }
                    }
                }
                panic!("PTY exited early")
            })
            .await
            .unwrap()
        })
    }
}
#[cfg(test)]
mod integration {
    use super::*;
    use crate::files::Job;
    #[test]
    #[ignore = "requires SYNORA_TEST_DIR on an isolated loopback fixture"]
    fn loopback() {
        let root = std::env::var("SYNORA_TEST_DIR").unwrap();
        for by_key in [false, true] {
            let mut p = Profile::new(Kind::Ssh);
            p.user = "dev".into();
            p.host = "127.0.0.1".into();
            p.port = 22347;
            if by_key {
                p.key = format!("{root}/.testkey")
            }
            let filename = format!("{root}/check-{}.txt", std::process::id());
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&filename)
                .unwrap()
                .write_all(b"hello")
                .unwrap();
            let up = format!("{filename}.upload");
            let down = PathBuf::from(format!("{filename}.download"));
            let l = Link::start(
                p,
                Secret::new(if by_key {
                    "".into()
                } else {
                    "temporary".into()
                }),
                None,
            );
            RT.block_on(async {
                timeout(Duration::from_secs(20), async {
                    let (mut term, mut stats, mut write) = (false, false, false);
                    while let Ok(e) = l.events.recv().await {
                        match e {
                            Event::Trust(f, s) => {
                                assert!(f.starts_with("SHA256:"));
                                s.send(true).await.unwrap()
                            }
                            Event::Online => {
                                let _ = l.input.send(Input::Bytes(b"echo 42\r".to_vec())).await;
                            }
                            Event::Data(b) => term |= String::from_utf8_lossy(&b).contains("42"),
                            Event::Root(r) => {
                                assert_eq!(r, "/");
                                l.jobs.send(Job::List(root.clone())).await.unwrap()
                            }
                            Event::Listing(_, entries) => {
                                assert!(entries.iter().any(|n| n.path == filename));
                                l.jobs.send(Job::Read(filename.clone())).await.unwrap()
                            }
                            Event::Opened(p, b, _) => {
                                assert_eq!(b, b"hello");
                                l.jobs
                                    .send(Job::Write(p, b, b"changed".to_vec()))
                                    .await
                                    .unwrap()
                            }
                            Event::Saved(p, _) => {
                                assert_eq!(fs::read(&p).unwrap(), b"changed");
                                l.jobs
                                    .send(Job::Upload(p.into(), up.clone()))
                                    .await
                                    .unwrap()
                            }
                            Event::Notice(msg) if msg.starts_with("Uploaded") => {
                                assert_eq!(fs::read(&up).unwrap(), b"changed");
                                l.jobs
                                    .send(Job::Download(up.clone(), down.clone()))
                                    .await
                                    .unwrap()
                            }
                            Event::Notice(_) => {
                                assert_eq!(fs::read(&down).unwrap(), b"changed");
                                let target = format!("renamed-{}.txt", std::process::id());
                                l.jobs.send(Job::Rename(up.clone(), target)).await.unwrap()
                            }
                            Event::Changed(old, Some(new)) => {
                                assert_eq!(old, up);
                                assert!(!Path::new(&up).exists());
                                assert_eq!(fs::read(&new).unwrap(), b"changed");
                                l.jobs.send(Job::Delete(new, false)).await.unwrap()
                            }
                            Event::Changed(old, None) => {
                                assert!(!Path::new(&old).exists());
                                write = true
                            }
                            Event::Stats(m) => stats = m.total > 0.,
                            Event::End(e) | Event::ListFailed(_, e) | Event::Error(e) => {
                                panic!("{e}")
                            }
                            _ => {}
                        }
                        if term && stats && write {
                            return;
                        }
                    }
                    panic!("Lost connection")
                })
                .await
                .unwrap()
            });
            fs::remove_file(filename).unwrap();
            assert!(!Path::new(&up).exists());
            fs::remove_file(down).unwrap();
        }
    }
}

// WSL emits UTF-16LE to pipes on many Windows builds. UTF-8 also occurs.
fn distro_lines(b: &[u8]) -> Vec<String> {
    let s = if b.contains(&0) || b.starts_with(&[255, 254]) {
        String::from_utf16_lossy(
            &b.chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(b).into_owned()
    };
    let mut seen = std::collections::HashSet::new();
    s.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && !s.starts_with('-')
                && !s.contains(['\0', '\\', '/', ':'])
                && seen.insert(s.to_lowercase())
        })
        .map(str::to_owned)
        .collect()
}
pub fn distributions() -> Vec<String> {
    let mut cmd = std::process::Command::new("wsl.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let Ok(output) = cmd
        .args(["--list", "--quiet"])
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return vec![];
    };
    if output.status.success() {
        distro_lines(&output.stdout)
    } else {
        vec![]
    }
}
#[test]
fn wsl_root_and_unc() {
    let p = Profile::wsl("Ubuntu-24.04");
    assert_eq!(p.display_path("/"), r"\\wsl.localhost\Ubuntu-24.04");
    for path in ["/", "/etc", "/home/a b/src"] {
        assert_eq!(p.parse_path(&p.display_path(path)).as_deref(), Some(path));
        assert_eq!(p.parse_path(path).as_deref(), Some(path));
    }
    assert_eq!(p.parse_path(r"\\wsl.localhost\Ubuntu-24.04-2\etc"), None);
    assert_eq!(p.parse_path("etc"), None);
    assert_eq!(
        distro_lines(b"Debian\r\nUbuntu\r\ndebian\n\n"),
        ["Debian", "Ubuntu"]
    );
}
#[test]
fn legacy_root_is_ignored() {
    let p: Profile = serde_json::from_str(r#"{"name":"dev","kind":"Ssh","host":"dev","user":"me","port":22,"key":"","root":"/home/me"}"#).unwrap();
    assert_eq!(p.display_path("/"), "/");
    assert!(!serde_json::to_string(&p).unwrap().contains("root"));
}
#[test]
fn windows_names() {
    let data = "\u{feff}Ubuntu-24.04\r\nDebian\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    assert_eq!(distro_lines(&data), ["Ubuntu-24.04", "Debian"]);
    assert_eq!(distro_lines(b"Ubuntu\r\n"), ["Ubuntu"]);
}

use anyhow::{Context, Result, ensure};
use std::time::Instant;
use sysinfo::{Disks, Networks, System};

#[derive(Default, Clone, Debug)]
pub struct Metrics {
    pub cpu: Option<f64>,
    pub used: f64,
    pub total: f64,
    pub up: f64,
    pub down: f64,
    pub uptime: u64,
    pub disks: Vec<(String, u8)>,
    pub user: String,
    pub host: String,
}
impl Metrics {
    pub fn time(&self) -> String {
        let m = self.uptime / 60;
        if m >= 1440 {
            format!("{}d {}h", m / 1440, m / 60 % 24)
        } else {
            format!("{}h {:02}m", m / 60, m % 60)
        }
    }
}
pub fn rate(v: f64) -> String {
    if v >= 1048576. {
        format!("{:.1} MB/s", v / 1048576.)
    } else {
        format!("{:.1} KB/s", v / 1024.)
    }
}
pub struct Local {
    sys: System,
    net: Networks,
    disks: Disks,
    prev: Option<Instant>,
}
impl Local {
    pub fn new() -> Self {
        Self {
            sys: System::new(),
            net: Networks::new_with_refreshed_list(),
            disks: Disks::new_with_refreshed_list(),
            prev: None,
        }
    }
    pub fn sample(&mut self) -> Metrics {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.net.refresh(true);
        self.disks.refresh(false);
        let dt = self
            .prev
            .map(|p| p.elapsed().as_secs_f64())
            .unwrap_or(1.)
            .max(0.1);
        let cpu = self.prev.map(|_| self.sys.global_cpu_usage() as f64);
        self.prev = Some(Instant::now());
        let (rx, tx) = self
            .net
            .iter()
            .filter(|(n, _)| *n != "lo" && !n.contains("Loopback"))
            .fold((0, 0), |(r, t), (_, n)| {
                (r + n.received(), t + n.transmitted())
            });
        let disks: Vec<(String, u8)> = self
            .disks
            .list()
            .iter()
            .filter(|d| d.total_space() > 0)
            .filter_map(|d| {
                let m = d.mount_point().to_string_lossy();
                if !cfg!(windows) && m != "/" && m != "/home" && !m.starts_with("/mnt/") {
                    return None;
                }
                Some((
                    m.trim_end_matches('\\').into(),
                    (100. * (1. - d.available_space() as f64 / d.total_space() as f64)).round()
                        as u8,
                ))
            })
            .collect();
        #[cfg(target_os = "linux")]
        let disks = if disks.is_empty() {
            std::process::Command::new("df")
                .args(["-Pk", "/"])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .and_then(|v| {
                    v.lines()
                        .nth(1)?
                        .split_whitespace()
                        .nth(4)?
                        .trim_end_matches('%')
                        .parse::<u8>()
                        .ok()
                })
                .map(|v| vec![("/".into(), v)])
                .unwrap_or_default()
        } else {
            disks
        };
        Metrics {
            cpu,
            used: self.sys.used_memory() as f64 / 1073741824.,
            total: self.sys.total_memory() as f64 / 1073741824.,
            up: tx as f64 / dt,
            down: rx as f64 / dt,
            uptime: System::uptime(),
            disks,
            user: std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .unwrap_or_default(),
            host: System::host_name().unwrap_or_default(),
        }
    }
}

// No shell profile is modified. One bounded snapshot per sample on Linux.
pub const SAMPLE: &str = r#"export LC_ALL=C
awk '/^cpu /{print "CPU",$2+$3+$4+$5+$6+$7+$8+$9,$5+$6;exit}' /proc/stat
awk '/^MemTotal:/{m=$2} /^MemAvailable:/{a=$2} END{print "MEM",m,a}' /proc/meminfo
awk 'NR>2 && $1!="lo:"{r+=$2;t+=$10} END{printf "NET %.0f %.0f\n",r,t}' /proc/net/dev
awk '{print "TIME",$1}' /proc/uptime
printf 'WHO %s %s\n' "$(id -un)" "$(hostname)"
df -Pk | awk 'NR>1 && ($6=="/" || $6=="/boot" || $6=="/home" || $6=="/data" || $6=="/var" || $6=="/mnt/c" || $6=="/mnt/d"){print "DISK",$6,$5}'
"#;
#[derive(Default)]
pub struct Counter(Option<[f64; 5]>);
impl Counter {
    pub fn parse(&mut self, bytes: &[u8]) -> Result<Metrics> {
        let mut m = Metrics::default();
        let mut c = [0f64; 5];
        for line in std::str::from_utf8(bytes)?.lines() {
            let v: Vec<_> = line.split_whitespace().collect();
            let num =
                |i: usize| -> Result<f64> { Ok(v.get(i).context("Missing metric")?.parse()?) };
            match v.first().copied() {
                Some("CPU") => {
                    c[0] = num(1)?;
                    c[1] = num(2)?
                }
                Some("MEM") => {
                    m.total = num(1)? / 1048576.;
                    m.used = m.total - num(2)? / 1048576.
                }
                Some("NET") => {
                    c[2] = num(1)?;
                    c[3] = num(2)?
                }
                Some("TIME") => {
                    c[4] = num(1)?;
                    m.uptime = c[4] as u64
                }
                Some("WHO") if v.len() >= 3 => {
                    m.user = v[1].into();
                    m.host = v[2].into()
                }
                Some("DISK") if v.len() == 3 => {
                    if let Ok(p) = v[2].trim_end_matches('%').parse() {
                        m.disks.push((v[1].into(), p))
                    }
                }
                _ => {}
            }
        }
        ensure!(c[0] > 0. && m.total > 0., "No Linux metrics");
        if let Some(old) = self.0 {
            let d = c[0] - old[0];
            if d > 0. {
                m.cpu = Some((100. * (1. - (c[1] - old[1]) / d)).clamp(0., 100.))
            }
            let dt = (c[4] - old[4]).max(0.1);
            m.down = (c[2] - old[2]).max(0.) / dt;
            m.up = (c[3] - old[3]).max(0.) / dt;
        }
        self.0 = Some(c);
        m.disks.sort_by_key(|d| d.0.len());
        Ok(m)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates() {
        let mut c = Counter::default();
        let a = c
            .parse(b"CPU 100 80\nNET 1 2\nTIME 100\nMEM 2097152 1048576\nDISK / 33%")
            .unwrap();
        assert!(a.cpu.is_none());
        assert_eq!(a.disks[0].1, 33);
        assert_eq!(a.used, 1.);
        let b = c
            .parse(b"CPU 200 140\nNET 201 402\nTIME 102\nMEM 2097152 1048576")
            .unwrap();
        assert_eq!(b.cpu, Some(40.));
        assert_eq!(b.down, 100.);
        assert_eq!(b.up, 200.);
    }
    #[test]
    fn missing_stats() {
        assert!(Counter::default().parse(b"permission denied").is_err())
    }
    #[test]
    #[cfg(target_os = "linux")]
    fn real_linux() {
        let out = std::process::Command::new("sh")
            .args(["-c", SAMPLE])
            .output()
            .unwrap();
        let sample = Counter::default().parse(&out.stdout).unwrap();
        assert!(sample.total > 0. && sample.uptime > 0 && !sample.disks.is_empty());
    }
}

use cosmic::app::{Core, Task};
use cosmic::iced::time;
use cosmic::iced::Subscription;
use cosmic::widget::{column, row};
use cosmic::Element;
use std::fs;
use std::time::{Duration, Instant};

const REFRESH_INTERVAL_SECS: u64 = 2;

const VIRTUAL_IFACE_PREFIXES: &[&str] = &[
    "lo", "docker", "br-", "veth", "virbr", "podman", "lxc", "lxd", "tun", "tap", "wg",
    "tailscale", "zt", "cni", "flannel", "kube",
];

#[derive(Debug, Clone, Copy, Default)]
struct CpuSample {
    idle: u64,
    total: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct NetSample {
    rx: u64,
    tx: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Metrics {
    cpu_pct: f64,
    ram_pct: f64,
    ram_used_gib: f64,
    down_bps: f64,
    up_bps: f64,
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
}

struct SysMonApplet {
    core: Core,
    prev_cpu: Option<CpuSample>,
    prev_net: NetSample,
    last_tick: Instant,
    metrics: Metrics,
}

fn read_cpu_sample() -> Option<CpuSample> {
    let content = fs::read_to_string("/proc/stat").ok()?;
    let line = content.lines().next()?;
    if !line.starts_with("cpu ") {
        return None;
    }

    let vals: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse::<u64>().ok())
        .collect();

    if vals.len() < 4 {
        return None;
    }

    let user = vals[0];
    let nice = vals[1];
    let system = vals[2];
    let idle = vals[3];
    let iowait = *vals.get(4).unwrap_or(&0);
    let irq = *vals.get(5).unwrap_or(&0);
    let softirq = *vals.get(6).unwrap_or(&0);
    let steal = *vals.get(7).unwrap_or(&0);

    let idle_all = idle + iowait;
    let non_idle = user + nice + system + irq + softirq + steal;

    Some(CpuSample {
        idle: idle_all,
        total: idle_all + non_idle,
    })
}

fn read_ram_stats() -> (f64, f64) {
    let Ok(content) = fs::read_to_string("/proc/meminfo") else {
        return (0.0, 0.0);
    };

    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        }
        if total_kb > 0 && avail_kb > 0 {
            break;
        }
    }

    let used_kb = total_kb.saturating_sub(avail_kb);
    let pct = if total_kb > 0 {
        (used_kb as f64 / total_kb as f64) * 100.0
    } else {
        0.0
    };
    let used_gib = used_kb as f64 / (1024.0 * 1024.0);
    (pct, used_gib)
}

fn is_virtual_iface(name: &str) -> bool {
    VIRTUAL_IFACE_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn read_net_totals() -> NetSample {
    let Ok(content) = fs::read_to_string("/proc/net/dev") else {
        return NetSample::default();
    };

    let mut rx_total: u64 = 0;
    let mut tx_total: u64 = 0;

    for line in content.lines().skip(2) {
        let Some((iface_raw, stats_raw)) = line.split_once(':') else {
            continue;
        };
        let iface = iface_raw.trim();
        if is_virtual_iface(iface) {
            continue;
        }

        let cols: Vec<&str> = stats_raw.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }

        if let Ok(rx) = cols[0].parse::<u64>() {
            rx_total = rx_total.saturating_add(rx);
        }
        if let Ok(tx) = cols[8].parse::<u64>() {
            tx_total = tx_total.saturating_add(tx);
        }
    }

    NetSample {
        rx: rx_total,
        tx: tx_total,
    }
}

fn format_rate(bps: f64) -> String {
    if bps >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bps / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB/s", bps / 1024.0)
    }
}

impl SysMonApplet {
    fn refresh(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_secs_f64().max(0.1);
        self.last_tick = now;

        let curr_cpu = read_cpu_sample();
        let mut cpu_pct = 0.0;
        if let (Some(curr), Some(prev)) = (curr_cpu, self.prev_cpu) {
            let delta_total = curr.total.saturating_sub(prev.total);
            let delta_idle = curr.idle.saturating_sub(prev.idle);
            if delta_total > 0 {
                cpu_pct = ((delta_total.saturating_sub(delta_idle)) as f64 / delta_total as f64)
                    * 100.0;
            }
        }
        self.prev_cpu = curr_cpu;

        let (ram_pct, ram_used_gib) = read_ram_stats();

        let curr_net = read_net_totals();
        let rx_delta = curr_net.rx.saturating_sub(self.prev_net.rx);
        let tx_delta = curr_net.tx.saturating_sub(self.prev_net.tx);
        self.prev_net = curr_net;

        self.metrics = Metrics {
            cpu_pct: cpu_pct.clamp(0.0, 100.0),
            ram_pct,
            ram_used_gib,
            down_bps: rx_delta as f64 / elapsed,
            up_bps: tx_delta as f64 / elapsed,
        };
    }
}

impl cosmic::Application for SysMonApplet {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "io.github.local.CosmicAppletSysmon";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let (ram_pct, ram_used_gib) = read_ram_stats();
        let app = Self {
            core,
            prev_cpu: read_cpu_sample(),
            prev_net: read_net_totals(),
            last_tick: Instant::now(),
            metrics: Metrics {
                ram_pct,
                ram_used_gib,
                ..Default::default()
            },
        };
        (app, Task::none())
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        time::every(Duration::from_secs(REFRESH_INTERVAL_SECS)).map(|_| Message::Tick)
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::Tick => self.refresh(),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let down = format_rate(self.metrics.down_bps);
        let up = format_rate(self.metrics.up_bps);

        let content: Element<'_, Message> = if self.core.applet.is_horizontal() {
            let label = format!(
                "CPU {:2.0}%  RAM {:2.0}% ({:.1}G)  ↓ {} ↑ {}",
                self.metrics.cpu_pct, self.metrics.ram_pct, self.metrics.ram_used_gib, down, up
            );
            row![self.core.applet.text(label)].padding([0, 6]).into()
        } else {
            column![
                self.core.applet.text(format!("C{:2.0}%", self.metrics.cpu_pct)),
                self.core.applet.text(format!("R{:2.0}%", self.metrics.ram_pct)),
                self.core.applet.text(format!("↓{}", down)),
                self.core.applet.text(format!("↑{}", up)),
            ]
            .spacing(2)
            .into()
        };

        self.core.applet.autosize_window(content).into()
    }

    fn style(&self) -> Option<cosmic::iced_runtime::Appearance> {
        Some(cosmic::applet::style())
    }
}

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<SysMonApplet>(())
}

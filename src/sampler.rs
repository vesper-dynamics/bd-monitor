//! One bounded sampling worker. Histories carry actual interval deltas.
use crate::{
    counters::{self, CpuMap, IoMap, Rates},
    processes::{self, Identity, Report},
    read,
};
use bd_fetch::{Section, Snapshot};
use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant},
};
#[derive(Debug)]
pub struct Sample {
    pub cpu: Vec<(String, Option<f64>)>,
    pub hardware: Snapshot,
    pub disks: Vec<(String, Option<Rates>)>,
    pub networks: Vec<(String, Option<Rates>)>,
    pub processes: Option<Report>,
    pub elapsed: Duration,
}
#[derive(Default)]
pub struct Sampler {
    prev_cpu: CpuMap,
    prev_disk: IoMap,
    prev_net: IoMap,
    prev_process: BTreeMap<u32, Identity>,
    prev: Option<Instant>,
}
impl Sampler {
    pub fn sample(&mut self) -> Sample {
        let now = Instant::now();
        let elapsed = self.prev.map_or(Duration::ZERO, |p| now.duration_since(p));
        let root = Path::new("/");
        let cpu = read::text(root, "proc/stat", 512 * 1024)
            .map_or_else(CpuMap::new, |s| counters::cpu(&s));
        let disk = read::text(root, "proc/diskstats", 512 * 1024)
            .map_or_else(IoMap::new, |s| counters::disk(&s));
        let disk: IoMap = disk
            .into_iter()
            .filter(|(name, _)| {
                // Exclude partitions and loop/ram; show individual devices, not a double-counted total.
                !name.starts_with("loop")
                    && !name.starts_with("ram")
                    && !root
                        .join(format!("sys/class/block/{name}/partition"))
                        .exists()
            })
            .collect();
        let net = read::text(root, "proc/net/dev", 512 * 1024)
            .map_or_else(IoMap::new, |s| counters::network(&s));
        let mut cpu_rows: Vec<_> = cpu
            .iter()
            .map(|(name, &v)| {
                (
                    name.clone(),
                    self.prev_cpu
                        .get(name)
                        .and_then(|&old| counters::busy(old, v)),
                )
            })
            .collect();
        cpu_rows.sort_by_key(|(name, _)| {
            if name == "cpu" {
                0
            } else {
                name.strip_prefix("cpu")
                    .and_then(|n| n.parse::<u32>().ok())
                    .map_or(u32::MAX, |n| n.saturating_add(1))
            }
        });
        let rates = |new: &IoMap, old: &IoMap| {
            new.iter()
                .map(|(name, &v)| {
                    (
                        name.clone(),
                        old.get(name)
                            .and_then(|&previous| counters::rate(previous, v, elapsed)),
                    )
                })
                .collect()
        };
        let disks = rates(&disk, &self.prev_disk);
        let networks = rates(&net, &self.prev_net);
        let processes = processes::collect(&self.prev_process, elapsed);
        self.prev_process = processes
            .as_ref()
            .map(|r| {
                r.rows
                    .iter()
                    .map(|p| (p.identity.pid, p.identity.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.prev_cpu = cpu;
        self.prev_disk = disk;
        self.prev_net = net;
        self.prev = Some(now);
        Sample {
            cpu: cpu_rows,
            hardware: bd_fetch::snapshot(&[
                Section::Cpu,
                Section::Memory,
                Section::Gpu,
                Section::Storage,
            ]),
            disks,
            networks,
            processes,
            elapsed,
        }
    }
}
/// Only synthetic data, for the GUI paint tests.
pub fn fixture(root: &Path) -> Sample {
    let cpu = (0..16)
        .map(|i| (format!("cpu{i}"), Some((i * 11 % 100) as f64)))
        .collect::<Vec<_>>();
    let mut rows = vec![("cpu".to_owned(), Some(27.))];
    rows.extend(cpu);
    Sample {
        cpu: rows,
        hardware: bd_fetch::from_root(
            root,
            &[Section::Cpu, Section::Memory, Section::Gpu],
            None,
            None,
        ),
        disks: vec![(
            "fixture-disk".into(),
            Some(Rates {
                received: 12. * 1024. * 1024.,
                sent: 3. * 1024. * 1024.,
            }),
        )],
        networks: vec![(
            "fixture-net".into(),
            Some(Rates {
                received: 9400000.,
                sent: 700000.,
            }),
        )],
        processes: Some(Report {
            rows: (2..20)
                .map(|n| processes::Row {
                    identity: Identity {
                        pid: n,
                        start_ticks: u64::from(n) * 100,
                        parent: if n < 6 { 1 } else { 2 },
                        name: format!("fixture-worker-{n}"),
                        ticks: 100,
                    },
                    rss_kib: Some(u64::from(n) * 2560),
                    threads: 2,
                    cpu_percent: Some(f64::from(n) * 0.7),
                })
                .collect(),
            examined: 18,
            matched: 18,
            skipped: 0,
        }),
        elapsed: Duration::from_secs(1),
    }
}

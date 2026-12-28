//! Reuse bd-process status rows. Additional bounded stat observations provide
//! parent, identity and interval CPU use. Never read private argv or environ.
use crate::read;
use std::{collections::BTreeMap, path::Path, time::Duration};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub pid: u32,
    pub start_ticks: u64,
    pub name: String,
    pub parent: u32,
    pub ticks: u64,
}
#[derive(Clone, Debug)]
pub struct Row {
    pub identity: Identity,
    pub rss_kib: Option<u64>,
    pub threads: u32,
    pub cpu_percent: Option<f64>,
}
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub rows: Vec<Row>,
    pub examined: usize,
    pub skipped: usize,
    pub matched: usize,
}

pub fn parse_stat(pid: u32, text: &str) -> Option<Identity> {
    let (prefix, tail) = text.rsplit_once(") ")?;
    let (id, name) = prefix.split_once(" (")?;
    if id.parse::<u32>().ok()? != pid {
        return None;
    }
    let words: Vec<_> = tail.split_whitespace().collect();
    if words.len() < 20 {
        return None;
    }
    let ticks = words[11]
        .parse::<u64>()
        .ok()?
        .checked_add(words[12].parse().ok()?)?;
    Some(Identity {
        pid,
        start_ticks: words[19].parse().ok()?,
        name: read::clean(name),
        parent: words[1].parse().ok()?,
        ticks,
    })
}
pub fn identity(root: &Path, pid: u32) -> Option<Identity> {
    parse_stat(
        pid,
        &read::text(root, &format!("proc/{pid}/stat"), 64 * 1024)?,
    )
}
pub fn cpu_percent(
    before: &Identity,
    after: &Identity,
    elapsed: Duration,
    tickrate: u64,
) -> Option<f64> {
    if before.pid != after.pid
        || before.start_ticks != after.start_ticks
        || elapsed.is_zero()
        || tickrate == 0
    {
        return None;
    }
    Some(
        after.ticks.checked_sub(before.ticks)? as f64 / tickrate as f64 / elapsed.as_secs_f64()
            * 100.0,
    )
}
pub fn collect(previous: &BTreeMap<u32, Identity>, elapsed: Duration) -> Option<Report> {
    let query = bd_search::Query::parse("").ok()?;
    let report = bd_process::list(&query, bd_process::Sort::Memory, 4096).ok()?;
    let mut result = Report {
        rows: Vec::new(),
        examined: report.examined,
        matched: report.matched,
        skipped: report.skipped,
    };
    let ticks = rustix::param::clock_ticks_per_second();
    for p in report.rows {
        let Some(id) = identity(Path::new("/"), p.pid) else {
            result.skipped += 1;
            continue;
        };
        // A vanished/reused PID or exec can change the name between reads.
        if id.name != read::clean(&p.name) {
            result.skipped += 1;
            continue;
        }
        let cpu_percent = previous
            .get(&id.pid)
            .and_then(|old| cpu_percent(old, &id, elapsed, ticks));
        result.rows.push(Row {
            identity: id,
            rss_kib: p.rss_kib,
            threads: p.threads,
            cpu_percent,
        });
    }
    Some(result)
}

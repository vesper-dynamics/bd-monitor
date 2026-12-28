//! Pure counter parsing and interval math. First sample, resets and missing
//! observations are unavailable rather than fabricated zero rates.
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTicks {
    pub total: u64,
    pub idle: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IoTicks {
    pub received: u64,
    pub sent: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub received: f64,
    pub sent: f64,
}
pub type CpuMap = BTreeMap<String, CpuTicks>;
pub type IoMap = BTreeMap<String, IoTicks>;
pub fn cpu(text: &str) -> CpuMap {
    let mut values = CpuMap::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        if name != "cpu"
            && !name
                .strip_prefix("cpu")
                .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        let Ok(fields) = words
            .take(8)
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        if fields.len() < 4 {
            continue;
        }
        let Some(total) = fields.iter().try_fold(0u64, |a, &b| a.checked_add(b)) else {
            continue;
        };
        let Some(idle) = fields[3].checked_add(fields.get(4).copied().unwrap_or(0)) else {
            continue;
        };
        values.insert(name.into(), CpuTicks { total, idle });
    }
    values
}
pub fn busy(before: CpuTicks, after: CpuTicks) -> Option<f64> {
    let total = after.total.checked_sub(before.total)?;
    let idle = after.idle.checked_sub(before.idle)?;
    if total == 0 || idle > total {
        return None;
    }
    Some((total - idle) as f64 * 100. / total as f64)
}
pub fn network(text: &str) -> IoMap {
    text.lines()
        .filter_map(|line| {
            let (name, counts) = line.trim().split_once(':')?;
            let fields: Vec<_> = counts.split_whitespace().collect();
            if fields.len() < 16 {
                return None;
            }
            Some((
                crate::read::clean(name.trim()),
                IoTicks {
                    received: fields[0].parse().ok()?,
                    sent: fields[8].parse().ok()?,
                },
            ))
        })
        .collect()
}
pub fn disk(text: &str) -> IoMap {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() < 11 {
                return None;
            }
            // Linux diskstats sectors are 512 bytes, independent of physical sectors.
            Some((
                crate::read::clean(fields[2]),
                IoTicks {
                    received: fields[5].parse::<u64>().ok()?.checked_mul(512)?,
                    sent: fields[9].parse::<u64>().ok()?.checked_mul(512)?,
                },
            ))
        })
        .collect()
}
pub fn rate(before: IoTicks, after: IoTicks, elapsed: Duration) -> Option<Rates> {
    let sec = elapsed.as_secs_f64();
    if sec <= 0.0 {
        return None;
    }
    Some(Rates {
        received: after.received.checked_sub(before.received)? as f64 / sec,
        sent: after.sent.checked_sub(before.sent)? as f64 / sec,
    })
}

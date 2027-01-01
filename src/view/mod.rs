//! One asynchronous sampler, bounded graph histories and reviewed control intent.
mod render;
use bd_gui::ui::{AppContext, Context, Entity, ScrollStrategy, UniformListScrollHandle, Window};
use bd_gui::{TextField, interaction::ModalScope};
use bd_monitor::{
    sampler::{Sample, Sampler},
    terminate::TerminatePlan,
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::Duration,
};

const HISTORY: usize = 60;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Processes,
    Io,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcessSort {
    Cpu,
    Memory,
    Name,
    Pid,
    Tree,
}
pub struct Monitor {
    sample: Option<Sample>,
    cpu_history: VecDeque<Option<f64>>,
    core_history: BTreeMap<String, VecDeque<Option<f64>>>,
    memory_history: VecDeque<Option<f64>>,
    gpu_history: VecDeque<Option<f64>>,
    page: Page,
    paused: bool,
    fixture: bool,
    filter: Entity<TextField>,
    sort: ProcessSort,
    visible: Vec<(usize, usize)>,
    scroll: UniformListScrollHandle,
    selected: Option<(u32, u64)>,
    error: Option<String>,
    status: String,
    modal: ModalScope,
    termination: Option<TerminatePlan>,
}
fn push(history: &mut VecDeque<Option<f64>>, value: Option<f64>) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(value);
}
fn memory_percent(sample: &Sample) -> Option<f64> {
    let m = sample.hardware.memory.as_ref()?;
    let used = m.used_estimate_bytes?;
    let total = m.total_bytes?;
    if total == 0 {
        None
    } else {
        Some(used as f64 * 100. / total as f64)
    }
}
fn descending(a: Option<f64>, b: Option<f64>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => b.total_cmp(&a),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}
impl Monitor {
    pub fn new(fixture: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| {
            TextField::new(
                "Process filter",
                "Filter by process name or PID…",
                "",
                2048,
                cx,
            )
            .expect("valid filter")
        });
        cx.observe(&filter, |view, _, cx| {
            view.rebuild(cx);
            view.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify()
        })
        .detach();
        let is_fixture = fixture.is_some();
        let mut view = Self {
            sample: None,
            cpu_history: VecDeque::new(),
            core_history: BTreeMap::new(),
            memory_history: VecDeque::new(),
            gpu_history: VecDeque::new(),
            page: Page::Overview,
            paused: false,
            fixture: is_fixture,
            filter,
            sort: ProcessSort::Cpu,
            visible: vec![],
            scroll: UniformListScrollHandle::new(),
            selected: None,
            error: None,
            status: String::new(),
            modal: ModalScope::new(cx),
            termination: None,
        };
        if let Some(path) = fixture {
            view.accept(bd_monitor::sampler::fixture(&path), cx);
            for i in 0..36 {
                push(&mut view.cpu_history, Some((i * 13 % 71) as f64));
                push(&mut view.memory_history, Some(28. + (i % 7) as f64));
                push(&mut view.gpu_history, Some((i * 7 % 51) as f64));
                for (index, history) in view.core_history.values_mut().enumerate() {
                    push(history, Some(((i * 7 + index * 13) % 100) as f64));
                }
            }
        } else {
            cx.spawn(async move |weak, cx| {
                let mut sampler = Sampler::default();
                loop {
                    let paused = match weak.update(cx, |v, _| v.paused) {
                        Ok(p) => p,
                        Err(_) => break,
                    };
                    if !paused {
                        let (next, sample) = cx
                            .background_executor()
                            .spawn(async move {
                                let sample = sampler.sample();
                                (sampler, sample)
                            })
                            .await;
                        sampler = next;
                        if weak
                            .update(cx, |v, cx| {
                                if !v.paused {
                                    v.accept(sample, cx);
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    } else {
                        sampler = Sampler::default();
                    }
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                }
            })
            .detach();
        }
        view
    }
    fn accept(&mut self, sample: Sample, cx: &mut Context<Self>) {
        let cpu = sample
            .cpu
            .iter()
            .find(|(name, _)| name == "cpu")
            .and_then(|(_, v)| *v);
        let memory = memory_percent(&sample);
        let gpu = sample
            .hardware
            .gpu
            .as_ref()
            .and_then(|g| g.iter().max_by_key(|g| g.vram_total_bytes))
            .and_then(|g| g.busy_percent)
            .map(|n| n as f64);
        self.core_history
            .retain(|name, _| sample.cpu.iter().any(|(n, _)| n == name));
        for (name, value) in sample.cpu.iter().filter(|(n, _)| n != "cpu").take(512) {
            push(self.core_history.entry(name.clone()).or_default(), *value);
        }
        push(&mut self.cpu_history, cpu);
        push(&mut self.memory_history, memory);
        push(&mut self.gpu_history, gpu);
        self.sample = Some(sample);
        self.rebuild(cx);
        cx.notify();
    }
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.visible.clear();
        let Some(report) = self.sample.as_ref().and_then(|s| s.processes.as_ref()) else {
            self.selected = None;
            return;
        };
        let q = match bd_search::Query::parse(self.filter.read(cx).text()) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e.into());
                self.selected = None;
                return;
            }
        };
        self.error = None;
        let rows = &report.rows;
        let mut indices: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                q.find(&format!("{} {}", p.identity.name, p.identity.pid))
                    .is_some()
            })
            .map(|(i, _)| i)
            .collect();
        indices.sort_by(|&a, &b| {
            let a = &rows[a];
            let b = &rows[b];
            let cmp = match self.sort {
                ProcessSort::Cpu => descending(a.cpu_percent, b.cpu_percent),
                ProcessSort::Memory => b.rss_kib.cmp(&a.rss_kib),
                ProcessSort::Name => a.identity.name.cmp(&b.identity.name),
                _ => a.identity.pid.cmp(&b.identity.pid),
            };
            cmp.then_with(|| a.identity.pid.cmp(&b.identity.pid))
        });
        if self.sort == ProcessSort::Tree {
            use std::collections::{BTreeMap, BTreeSet};
            let ids: BTreeSet<_> = indices.iter().map(|&i| rows[i].identity.pid).collect();
            let mut children: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
            let mut roots = Vec::new();
            for &i in &indices {
                let p = &rows[i].identity;
                if p.parent != p.pid && ids.contains(&p.parent) {
                    children.entry(p.parent).or_default().push(i)
                } else {
                    roots.push(i)
                }
            }
            let mut visited = BTreeSet::new();
            let mut stack = roots
                .into_iter()
                .rev()
                .map(|i| (i, 0usize))
                .collect::<Vec<_>>();
            while let Some((i, depth)) = stack.pop() {
                if !visited.insert(i) {
                    continue;
                }
                self.visible.push((i, depth.min(8)));
                if let Some(kids) = children.get(&rows[i].identity.pid) {
                    stack.extend(kids.iter().rev().map(|&k| (k, depth + 1)))
                }
            }
            for i in indices {
                if visited.insert(i) {
                    self.visible.push((i, 0))
                }
            }
        } else {
            self.visible = indices.into_iter().map(|i| (i, 0)).collect();
        }
        if self.selected.is_some_and(|id| {
            !self.visible.iter().any(|(i, _)| {
                let p = &rows[*i].identity;
                (p.pid, p.start_ticks) == id
            })
        }) {
            self.selected = None
        }
    }
    fn set_sort(&mut self, sort: ProcessSort, cx: &mut Context<Self>) {
        self.sort = sort;
        self.rebuild(cx);
        cx.notify()
    }
    fn request_terminate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fixture {
            return;
        }
        let Some(id) = self.selected else { return };
        let Some(row) = self
            .sample
            .as_ref()
            .and_then(|s| s.processes.as_ref())
            .and_then(|r| {
                r.rows
                    .iter()
                    .find(|p| (p.identity.pid, p.identity.start_ticks) == id)
            })
        else {
            return;
        };
        match TerminatePlan::prepare(&row.identity) {
            Ok(plan) => {
                self.termination = Some(plan);
                self.modal.open(window, cx)
            }
            Err(e) => self.status = e.to_string(),
        }
        cx.notify();
    }
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.termination = None;
        self.modal.close(window, cx);
        cx.notify()
    }
    fn terminate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(plan) = self.termination.take() {
            self.status = match plan.apply() {
                Ok(()) => "SIGTERM requested; process exit is not guaranteed".into(),
                Err(e) => format!("Signal not sent: {e}"),
            }
        }
        self.modal.close(window, cx);
        cx.notify()
    }
}

//! Native monitor dashboard, actual history and virtualized process rows.
use super::{Monitor, Page, ProcessSort, memory_percent};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, card, col, color, divider_h,
    drag_spacer, icon_button, icon_view, keyboard_group, progress_bar, resize_grips, row,
    section_label, titlebar_shell,
};
use gpui::{
    Bounds, Context, Div, IntoElement, PathBuilder, SharedString, Window, canvas, div, point,
    prelude::*, px, size,
};
use std::collections::VecDeque;

fn pct(number: Option<f64>) -> String {
    number.map_or("—".into(), |v| format!("{v:.1}%"))
}
fn bytes(value: u64) -> String {
    for (unit, k) in [
        ("TiB", 1u64 << 40),
        ("GiB", 1 << 30),
        ("MiB", 1 << 20),
        ("KiB", 1 << 10),
    ] {
        if value >= k {
            return format!("{:.1} {unit}", value as f64 / k as f64);
        }
    }
    format!("{value} B")
}
fn rate(value: f64) -> String {
    format!("{}/s", bytes(value.max(0.0) as u64))
}
fn muted(value: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(color(Role::Muted))
        .child(value.into())
}
fn chart(pts: Vec<Option<f64>>, role: Role, height: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            window.paint_quad(gpui::fill(bounds, color(Role::Raised)));
            for ratio in [0.25f32, 0.5, 0.75] {
                let p = bounds.origin + point(px(0.), bounds.size.height * ratio);
                window.paint_quad(gpui::fill(
                    Bounds::new(p, size(bounds.size.width, px(1.))),
                    color(Role::Border),
                ));
            }
            let mut previous = None;
            for (i, v) in pts.iter().enumerate() {
                let Some(v) = v else {
                    previous = None;
                    continue;
                };
                let x = ((60usize.saturating_sub(pts.len()) + i) as f32 / 59.) * bounds.size.width;
                let y = (1.0 - ((*v / 100.).clamp(0., 1.) as f32)) * bounds.size.height;
                let p = bounds.origin + point(x, y);
                if let Some(last) = previous {
                    let mut path = PathBuilder::stroke(px(if height < 30. { 1.25 } else { 2. }));
                    path.move_to(last);
                    path.line_to(p);
                    if let Ok(built) = path.build() {
                        window.paint_path(built, color(role));
                    }
                }
                previous = Some(p)
            }
        },
    )
    .w_full()
    .h(px(height))
}
fn metric(title: &str, value: String, history: &VecDeque<Option<f64>>, role: Role) -> Div {
    card()
        .p_3()
        .flex_1()
        .min_w(px(160.))
        .child(
            row()
                .justify_between()
                .child(section_label(title.to_owned()))
                .child(
                    div()
                        .text_size(px(22.))
                        .text_color(color(role))
                        .child(value),
                ),
        )
        .child(chart(history.iter().copied().collect(), role, 76.))
        .child(muted("Last 60 samples · 0–100%"))
}
impl Monitor {
    fn chrome(&self, w: &Window) -> Div {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        let controls = w.window_controls();
        let maximized = w.is_maximized();
        let brand = row()
            .gap_2()
            .h_full()
            .px_2()
            .child(icon_view(Icon::Settings, 18., Role::Accent))
            .child("Baby Dragon Monitor")
            .when(client, |d| {
                d.on_mouse_down(gpui::MouseButton::Left, |e, w, _| {
                    if e.click_count == 2 {
                        w.zoom_window()
                    } else {
                        w.start_window_move()
                    }
                })
                .on_mouse_down(gpui::MouseButton::Right, |e, w, _| {
                    w.show_window_menu(e.position)
                })
            });
        titlebar_shell()
            .child(brand)
            .child(drag_spacer(client))
            .when(client, |d| {
                d.when(controls.minimize, |d| {
                    d.child(
                        icon_button("min", Icon::Minimize, "Minimize", false)
                            .on_click(|_, w, _| w.minimize_window()),
                    )
                })
                .when(controls.maximize, |d| {
                    d.child(
                        icon_button(
                            "max",
                            if maximized {
                                Icon::Restore
                            } else {
                                Icon::Maximize
                            },
                            "Maximize or restore",
                            false,
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                })
                .child(
                    icon_button("close", Icon::Close, "Close", false)
                        .on_click(|_, w, _| w.remove_window()),
                )
            })
    }
    fn overview(&self, wide: bool) -> Div {
        let Some(s) = &self.sample else {
            return col().child("Collecting first sample…");
        };
        let cpu = s.cpu.iter().find(|(n, _)| n == "cpu").and_then(|(_, v)| *v);
        let memory = memory_percent(s);
        let gpu = s
            .hardware
            .gpu
            .as_ref()
            .and_then(|g| g.iter().max_by_key(|g| g.vram_total_bytes))
            .and_then(|g| g.busy_percent)
            .map(|n| n as f64);
        let mut cores = col().gap_2();
        let visible: Vec<_> = s.cpu.iter().filter(|(n, _)| n != "cpu").collect();
        for chunk in visible.chunks(if wide { 4 } else { 2 }) {
            let mut line = row().gap_2();
            for (name, v) in chunk {
                line = line.child(
                    card()
                        .p_2()
                        .flex_1()
                        .min_w(px(68.))
                        .child(
                            row()
                                .justify_between()
                                .child(muted(name.clone()))
                                .child(pct(*v)),
                        )
                        .child(chart(
                            self.core_history
                                .get(name)
                                .map(|h| h.iter().copied().collect())
                                .unwrap_or_default(),
                            Role::Accent,
                            19.,
                        )),
                );
            }
            cores = cores.child(line);
        }
        let mut cards = col().gap_2();
        if let Some(gpus) = &s.hardware.gpu {
            for g in gpus {
                let used = g.vram_used_bytes;
                let total = g.vram_total_bytes;
                let fraction = used
                    .zip(total)
                    .filter(|&(_, t)| t > 0)
                    .map_or(0., |(u, t)| u as f32 / t as f32);
                let mut temperatures = row().gap_3().flex_wrap();
                for t in &g.temperatures {
                    temperatures = temperatures.child(muted(format!(
                        "{} {:.1} °C",
                        t.label.as_deref().unwrap_or("Sensor"),
                        t.milli_celsius as f64 / 1000.
                    )))
                }
                cards = cards.child(
                    card()
                        .p_3()
                        .gap_2()
                        .flex()
                        .flex_col()
                        .child(
                            row()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .child(g.model.clone().unwrap_or_else(|| g.card.clone())),
                                )
                                .child(muted(format!(
                                    "{} · {}",
                                    g.card,
                                    g.driver.as_deref().unwrap_or("unknown driver")
                                ))),
                        )
                        .child(
                            row()
                                .justify_between()
                                .child(muted("GPU utilization"))
                                .child(pct(g.busy_percent.map(|v| v as f64))),
                        )
                        .child(progress_bar(
                            g.busy_percent.map_or(0., |v| v as f32 / 100.),
                            Role::Series3,
                        ))
                        .child(row().justify_between().child(muted("VRAM")).child(format!(
                            "{} / {}",
                            used.map_or("—".into(), bytes),
                            total.map_or("—".into(), bytes)
                        )))
                        .child(progress_bar(fraction, Role::Series2))
                        .child(temperatures),
                );
            }
        } else {
            cards = cards.child(muted("GPU readings unavailable"))
        }
        let mem = s.hardware.memory.as_ref();
        let cpu_panel = col()
            .gap_2()
            .flex_1()
            .min_w(px(0.))
            .child(
                row()
                    .justify_between()
                    .child(section_label(
                        s.hardware
                            .cpu
                            .as_ref()
                            .map(|c| c.models.join(" / "))
                            .unwrap_or_else(|| "CPU".into()),
                    ))
                    .child(muted(format!("{} logical cores", visible.len()))),
            )
            .child(cores);
        let hardware = col()
            .gap_2()
            .flex_1()
            .min_w(px(0.))
            .child(section_label("Graphics"))
            .child(cards)
            .child(section_label("Memory capacity"))
            .child(
                card()
                    .p_3()
                    .child(row().justify_between().child("Used / total").child(format!(
                            "{} / {}",
                            mem.and_then(|m| m.used_estimate_bytes)
                                .map_or("—".into(), bytes),
                            mem.and_then(|m| m.total_bytes).map_or("—".into(), bytes)
                        )))
                    .child(
                        row().justify_between().child(muted("Available")).child(
                            mem.and_then(|m| m.available_bytes)
                                .map_or("—".into(), bytes),
                        ),
                    )
                    .child(
                        row()
                            .justify_between()
                            .child(muted("Swap used / total"))
                            .child(format!(
                                "{} / {}",
                                mem.and_then(|m| m.swap_total_bytes.zip(m.swap_free_bytes))
                                    .and_then(|(t, f)| t.checked_sub(f))
                                    .map_or("—".into(), bytes),
                                mem.and_then(|m| m.swap_total_bytes)
                                    .map_or("—".into(), bytes)
                            )),
                    ),
            );
        let panels = if wide {
            row().items_start().gap_3().child(cpu_panel).child(hardware)
        } else {
            col().gap_3().child(hardware).child(cpu_panel)
        };
        col()
            .gap_3()
            .child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(metric("CPU", pct(cpu), &self.cpu_history, Role::Accent))
                    .child(metric(
                        "Memory",
                        pct(memory),
                        &self.memory_history,
                        Role::Series2,
                    ))
                    .child(metric(
                        "Primary GPU",
                        pct(gpu),
                        &self.gpu_history,
                        Role::Series3,
                    )),
            )
            .child(panels)
    }
    fn processes(&self, cx: &mut Context<Self>) -> Div {
        let host = cx.entity();
        let selected = self.selected;
        let list = bd_gui::interaction::virtual_list(
            "process-list",
            self.visible.len(),
            &self.scroll,
            move |i, _, cx| {
                let v = host.read(cx);
                let Some(&(index, depth)) = v.visible.get(i) else {
                    return div().h(px(32.)).into_any_element();
                };
                let Some(p) = v
                    .sample
                    .as_ref()
                    .and_then(|s| s.processes.as_ref())
                    .and_then(|r| r.rows.get(index))
                else {
                    return div().h(px(32.)).into_any_element();
                };
                let id = (p.identity.pid, p.identity.start_ticks);
                let entity = host.clone();
                bd_gui::list_row(("process", i), selected == Some(id))
                    .w_full()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(80.)).child(p.identity.pid.to_string()))
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .pl(px(depth as f32 * 12.))
                            .child(p.identity.name.clone()),
                    )
                    .child(
                        div()
                            .w(px(85.))
                            .text_color(color(Role::Accent))
                            .child(pct(p.cpu_percent)),
                    )
                    .child(
                        div().w(px(100.)).child(
                            p.rss_kib
                                .map_or("—".into(), |n| bytes(n.saturating_mul(1024))),
                        ),
                    )
                    .child(div().w(px(65.)).child(p.threads.to_string()))
                    .child(div().w(px(75.)).child(p.identity.parent.to_string()))
                    .on_click(move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            v.selected = Some(id);
                            cx.notify();
                        })
                    })
                    .into_any_element()
            },
        );
        let count = self
            .sample
            .as_ref()
            .and_then(|s| s.processes.as_ref())
            .map_or("Waiting for process sample".into(), |r| {
                format!(
                    "{} visible · {} sampled · {} matched · {} unreadable/changed",
                    self.visible.len(),
                    r.examined,
                    r.matched,
                    r.skipped
                )
            });
        col()
            .size_full()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(div().flex_1().child(self.filter.clone()))
                    .child(action_button(
                        "tree",
                        "Tree view",
                        if self.sort == ProcessSort::Tree {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        ActionAvailability::Ready,
                        cx.listener(|v, _, _, cx| {
                            v.set_sort(
                                if v.sort == ProcessSort::Tree {
                                    ProcessSort::Cpu
                                } else {
                                    ProcessSort::Tree
                                },
                                cx,
                            )
                        }),
                    ))
                    .child(action_button(
                        "term",
                        "Terminate…",
                        ButtonVariant::Secondary,
                        if !self.fixture && self.selected.is_some() {
                            ActionAvailability::Ready
                        } else {
                            ActionAvailability::Disabled
                        },
                        cx.listener(|v, _, w, cx| v.request_terminate(w, cx)),
                    )),
            )
            .when_some(self.error.as_ref(), |d, e| {
                d.child(bd_gui::banner(e.clone(), Role::Error))
            })
            .child(
                row()
                    .px_2()
                    .gap_2()
                    .child(
                        div()
                            .id("pid-sort")
                            .w(px(80.))
                            .cursor_pointer()
                            .child("PID")
                            .on_click(cx.listener(|v, _, _, cx| v.set_sort(ProcessSort::Pid, cx))),
                    )
                    .child(
                        div()
                            .id("name-sort")
                            .flex_1()
                            .cursor_pointer()
                            .child("Process")
                            .on_click(cx.listener(|v, _, _, cx| v.set_sort(ProcessSort::Name, cx))),
                    )
                    .child(
                        div()
                            .id("cpu-sort")
                            .w(px(85.))
                            .cursor_pointer()
                            .child("CPU ↓")
                            .on_click(cx.listener(|v, _, _, cx| v.set_sort(ProcessSort::Cpu, cx))),
                    )
                    .child(
                        div()
                            .id("mem-sort")
                            .w(px(100.))
                            .cursor_pointer()
                            .child("Memory")
                            .on_click(
                                cx.listener(|v, _, _, cx| v.set_sort(ProcessSort::Memory, cx)),
                            ),
                    )
                    .child(div().w(px(65.)).child("Threads"))
                    .child(div().w(px(75.)).child("Parent")),
            )
            .child(divider_h())
            .child(div().flex_1().min_h(px(0.)).child(list.size_full()))
            .child(muted(count))
            .child(muted(
                "CPU is percent of one logical processor; multithreaded processes may exceed 100%.",
            ))
    }
    fn io_view(&self) -> Div {
        let Some(s) = &self.sample else {
            return col().child("Waiting for counters…");
        };
        let table = |name: &str,
                     items: &[(String, Option<bd_monitor::counters::Rates>)],
                     a: &str,
                     b: &str| {
            let mut result = col().gap_2().child(section_label(name.to_owned())).child(
                row()
                    .px_3()
                    .child(div().flex_1().child("Device"))
                    .child(div().w(px(180.)).child(a.to_owned()))
                    .child(div().w(px(180.)).child(b.to_owned())),
            );
            for (name, rate_value) in items {
                result = result.child(
                    card().p_3().child(
                        row()
                            .child(div().flex_1().child(name.clone()))
                            .child(
                                div()
                                    .w(px(180.))
                                    .child(rate_value.map_or("—".into(), |r| rate(r.received))),
                            )
                            .child(
                                div()
                                    .w(px(180.))
                                    .child(rate_value.map_or("—".into(), |r| rate(r.sent))),
                            ),
                    ),
                );
            }
            result
        };
        col().gap_4().child(table("Block devices",&s.disks,"Read","Write"))
            .child(muted("Partitions excluded. Devices are reported individually; layered devices may overlap."))
            .child(table("Network interfaces",&s.networks,"Receive","Transmit"))
            .child(muted("Rate uses elapsed time between samples. No addresses collected."))
    }
    fn dialog(&self, cx: &mut Context<Self>) -> Div {
        let id = self
            .termination
            .as_ref()
            .map(|p| format!("{} · PID {}", p.identity().name, p.identity().pid))
            .unwrap_or_default();
        self.modal.dialog("Terminate process?",480.,col().gap_3().child(id)
            .child("Request SIGTERM for this exact process? Unsaved work may be lost. No forced kill or PID reuse fallback.")
            .child(row().justify_end()
                .child(action_button("cancel","Cancel",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.cancel(w,cx))))
                .child(action_button("send-term","Send SIGTERM",ButtonVariant::Primary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.terminate(w,cx))))),
            cx.listener(|v,_,w,cx|v.cancel(w,cx)))
    }
}
impl gpui::Render for Monitor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.modal.is_open() {
            return div()
                .relative()
                .size_full()
                .bg(bd_gui::canvas_bg())
                .child(self.dialog(cx))
                .children(resize_grips(w))
                .into_any_element();
        }
        let page = self.page;
        let mut tabs = row().gap_2().p_2().bg(color(Role::Panel));
        for (name, id, p) in [
            ("Overview", "overview", Page::Overview),
            ("Processes", "processes", Page::Processes),
            ("Disk & Network", "io", Page::Io),
        ] {
            tabs = tabs.child(
                bd_gui::button_variant(
                    id,
                    name,
                    if page == p {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                )
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.page = p;
                    cx.notify()
                })),
            );
        }
        tabs = tabs
            .child(div().flex_1())
            .child(muted(if self.fixture {
                "Synthetic fixture"
            } else {
                if self.paused {
                    "Paused"
                } else {
                    "Live · 1 second"
                }
            }))
            .child(
                bd_gui::button_variant(
                    "pause",
                    if self.paused { "Resume" } else { "Pause" },
                    ButtonVariant::Secondary,
                )
                .on_click(cx.listener(|v, _, _, cx| {
                    v.paused = !v.paused;
                    cx.notify()
                })),
            );
        let body = match page {
            Page::Overview => div()
                .id("overview-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(self.overview(w.viewport_size().width >= px(980.)))
                .into_any_element(),
            Page::Processes => self.processes(cx).into_any_element(),
            Page::Io => div()
                .id("io-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(self.io_view())
                .into_any_element(),
        };
        keyboard_group(div().relative())
            .size_full()
            .flex()
            .flex_col()
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .child(self.chrome(w))
            .child(tabs)
            .child(divider_h())
            .child(div().flex_1().min_h(px(0.)).p_3().child(body))
            .child(divider_h())
            .child(
                row()
                    .px_3()
                    .py_1()
                    .child(div().flex_1().child(muted(if self.status.is_empty() {
                        "Read-only sampling · deliberate process actions only".into()
                    } else {
                        self.status.clone()
                    })))
                    .child(muted("Baby Dragon")),
            )
            .children(resize_grips(w))
            .into_any_element()
    }
}

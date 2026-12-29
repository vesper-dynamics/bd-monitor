//! Native monitor, with explicit synthetic and aggregate-only test entry points.
mod view;
use gpui::{App, AppContext};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut fixture = None;
    let mut headless = false;
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!(
                "bd-monitor [--fixture FOLDER]\nLive Linux monitor: per-core CPU, memory, GPUs, I/O and processes."
            );
            return;
        }
        if arg == "--sample-check" {
            let mut sampler = bd_monitor::sampler::Sampler::default();
            let _ = sampler.sample();
            std::thread::sleep(std::time::Duration::from_millis(250));
            let result = sampler.sample();
            assert!(
                result
                    .cpu
                    .iter()
                    .any(|(name, v)| name == "cpu" && v.is_some())
            );
            assert!(
                result
                    .hardware
                    .memory
                    .as_ref()
                    .is_some_and(|m| m.total_bytes.is_some())
            );
            println!(
                "PASS actual CPU deltas, memory, {} GPU cards, {} disk rows, {} network rows, {} process rows (no identifiers)",
                result.hardware.gpu.as_ref().map_or(0, Vec::len),
                result.disks.len(),
                result.networks.len(),
                result.processes.as_ref().map_or(0, |p| p.rows.len())
            );
            return;
        }
        if arg == "--headless-check" || arg == "--fixture" {
            headless = arg == "--headless-check";
            fixture = args.next().map(PathBuf::from);
            if fixture.is_none() {
                eprintln!("A synthetic fixture folder is required");
                std::process::exit(2)
            }
        } else {
            eprintln!("Unknown argument");
            std::process::exit(2)
        }
    }
    let application = if headless {
        gpui_platform::headless()
    } else {
        bd_gui::application()
    };
    let passed = std::rc::Rc::new(std::cell::Cell::new(false));
    let done = passed.clone();
    application.run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        bd_gui::start_theme_sync(cx, bd_gui::DesktopTheme::Vesper, None);
        let Ok(spec) = bd_gui::AppWindowSpec::standard("org.babydragon.monitor") else {
            cx.quit();
            return;
        };
        let mut options = spec.options(cx, None);
        #[cfg(target_os = "linux")]
        {
            options.window_background = gpui::WindowBackgroundAppearance::Transparent;
        }
        let opening = cx.open_window(options, move |w, cx| {
            w.set_window_title("Baby Dragon Monitor");
            cx.new(|cx| view::Monitor::new(fixture, cx))
        });
        cx.spawn(async move |cx| match opening.await {
            Ok(_) => {
                cx.update(|cx| cx.activate(true));
                if headless {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(200))
                        .await;
                    done.set(true);
                    cx.update(|cx| cx.quit())
                }
            }
            Err(e) => {
                eprintln!("Cannot open Monitor: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    if headless && !passed.get() {
        std::process::exit(1)
    }
    if headless {
        println!("PASS synthetic headless monitor window");
    }
}

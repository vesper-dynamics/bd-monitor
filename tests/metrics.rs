use bd_monitor::{
    counters::{self, CpuTicks, IoTicks},
    processes::{self, Identity},
    terminate::TerminatePlan,
};
use std::time::Duration;

#[test]
fn cpu_usage_uses_intervals_not_guest_double_counting() {
    let a = counters::cpu(
        "cpu 10 2 8 70 10 2 3 5 100 100\ncpu0 5 1 4 35 5 1 1 2\ncpu1 5 1 bad 35 5 1 2 3",
    );
    assert_eq!(
        a["cpu"],
        CpuTicks {
            total: 110,
            idle: 80
        }
    );
    assert!(!a.contains_key("cpu1"));
    assert_eq!(
        counters::busy(
            CpuTicks {
                total: 100,
                idle: 70
            },
            CpuTicks {
                total: 200,
                idle: 130
            }
        ),
        Some(40.)
    );
    assert_eq!(
        counters::busy(
            CpuTicks {
                total: 200,
                idle: 130
            },
            CpuTicks {
                total: 100,
                idle: 70
            }
        ),
        None
    );
    assert_eq!(counters::busy(a["cpu"], a["cpu"]), None);
}
#[test]
fn disk_sector_units_network_and_counter_resets() {
    let disk = counters::disk("8 0 sda 10 0 40 1 20 0 100 2 0 0 0\n");
    assert_eq!(
        disk["sda"],
        IoTicks {
            received: 20480,
            sent: 51200
        }
    );
    let net = counters::network("eth0: 1000 1 2 3 4 5 6 7 2500 9 10 11 12 13 14 15");
    assert_eq!(
        net["eth0"],
        IoTicks {
            received: 1000,
            sent: 2500
        }
    );
    let result = counters::rate(
        IoTicks {
            received: 100,
            sent: 200,
        },
        IoTicks {
            received: 1100,
            sent: 600,
        },
        Duration::from_millis(500),
    )
    .unwrap();
    assert_eq!(result.received, 2000.);
    assert_eq!(result.sent, 800.);
    assert!(
        counters::rate(
            net["eth0"],
            IoTicks {
                received: 0,
                sent: 0
            },
            Duration::from_secs(1)
        )
        .is_none()
    );
}
#[test]
fn process_identity_handles_spaces_parentheses_and_pid_reuse() {
    let stat = "42 (name ) with space) S 7 0 0 0 0 0 0 0 0 0 100 20 0 0 0 0 1 0 900";
    let p = processes::parse_stat(42, stat).unwrap();
    assert_eq!(p.name, "name ) with space");
    assert_eq!(p.parent, 7);
    assert_eq!(p.start_ticks, 900);
    assert_eq!(p.ticks, 120);
    let mut next = p.clone();
    next.ticks += 200;
    assert_eq!(
        processes::cpu_percent(&p, &next, Duration::from_secs(1), 100),
        Some(200.)
    );
    next.start_ticks += 1;
    assert!(processes::cpu_percent(&p, &next, Duration::from_secs(1), 100).is_none());
}
#[test]
fn protected_pids_are_never_signal_targets() {
    let root = Identity {
        pid: 1,
        start_ticks: 1,
        name: "init".into(),
        parent: 0,
        ticks: 0,
    };
    assert!(TerminatePlan::prepare(&root).is_err());
}
#[test]
fn pidfd_terminates_only_our_explicit_synthetic_child() -> Result<(), Box<dyn std::error::Error>> {
    if rustix::process::geteuid().as_raw() == 0 {
        return Ok(());
    }
    struct Child(std::process::Child);
    impl Drop for Child {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Child(
        std::process::Command::new("/usr/bin/sleep")
            .arg("20")
            .spawn()?,
    );
    let id = processes::identity(std::path::Path::new("/"), child.0.id())
        .ok_or("fixture child identity")?;
    let mut wrong = id.clone();
    wrong.start_ticks += 1;
    assert!(TerminatePlan::prepare(&wrong).is_err());
    let plan = TerminatePlan::prepare(&id)?;
    assert_eq!(plan.identity().pid, id.pid);
    assert_eq!(plan.identity().start_ticks, id.start_ticks);
    assert!(child.0.try_wait()?.is_none()); // preparing has no effect.
    plan.apply()?;
    let status = child.0.wait()?;
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(status.signal(), Some(15));
    Ok(())
}

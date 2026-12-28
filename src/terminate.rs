//! Explicit TERM request bound to one live process via pidfd. No hard kill,
//! PID-only fallback, escalation, process group or unattended action.
use crate::processes::{self, Identity};
use rustix::process::{
    Pid, PidfdFlags, Signal, geteuid, getpid, getsid, pidfd_open, pidfd_send_signal,
};
use std::{io, os::unix::fs::MetadataExt, path::Path};
pub struct TerminatePlan {
    identity: Identity,
    fd: rustix::fd::OwnedFd,
}
fn fail(msg: &str) -> io::Error {
    io::Error::other(msg)
}
impl TerminatePlan {
    /// Read the exact identity bound to the pidfd; callers cannot replace it.
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    pub fn prepare(observed: &Identity) -> io::Result<Self> {
        let pid = Pid::from_raw(i32::try_from(observed.pid).map_err(|_| fail("Invalid PID"))?)
            .ok_or_else(|| fail("Invalid PID"))?;
        if observed.pid <= 1 || pid == getpid() || geteuid().as_raw() == 0 {
            return Err(fail("Protected process or root session"));
        }
        // The monitor never signals its own session leader, even on explicit click.
        if getsid(None).is_ok_and(|id| id == pid) {
            return Err(fail("Protected session leader"));
        }
        let root = Path::new("/");
        let check = || -> io::Result<()> {
            let live =
                processes::identity(root, observed.pid).ok_or_else(|| fail("Process vanished"))?;
            if live.start_ticks != observed.start_ticks || live.name != observed.name {
                return Err(fail("Process identity changed"));
            }
            if std::fs::metadata(format!("/proc/{}", observed.pid))?.uid() != geteuid().as_raw() {
                return Err(fail("Only own processes can be terminated"));
            }
            Ok(())
        };
        check()?;
        let fd = pidfd_open(pid, PidfdFlags::empty())?;
        check()?;
        Ok(Self {
            identity: observed.clone(),
            fd,
        })
    }
    pub fn apply(self) -> io::Result<()> {
        let live = processes::identity(Path::new("/"), self.identity.pid)
            .ok_or_else(|| fail("Process vanished"))?;
        if live.start_ticks != self.identity.start_ticks
            || live.name != self.identity.name
            || std::fs::metadata(format!("/proc/{}", self.identity.pid))?.uid()
                != geteuid().as_raw()
        {
            return Err(fail("Process identity or owner changed"));
        }
        // The pidfd is never rebound to a replacement numeric PID.
        pidfd_send_signal(&self.fd, Signal::TERM).map_err(io::Error::from)
    }
}

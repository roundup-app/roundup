//! AMG9: the platform's notices of a change the guard reads on: a process starting or ending in an
//! Agent's tree, and the memory pressure level changing.

use std::collections::HashSet;

/// Tells `notify` of each change in the trees under the pids given to `track`.
pub struct Notifier {
    #[cfg(target_vendor = "apple")]
    kq: std::sync::Arc<std::os::fd::OwnedFd>,
}

#[cfg(target_vendor = "apple")]
mod kq {
    use super::*;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::sync::Arc;

    fn event(ident: usize, filter: i16, fflags: u32) -> libc::kevent {
        libc::kevent {
            ident,
            filter,
            flags: libc::EV_ADD | libc::EV_CLEAR,
            fflags,
            data: 0,
            udata: std::ptr::null_mut(),
        }
    }

    fn register(kq: &OwnedFd, events: &[libc::kevent]) {
        // A pid that already exited fails with ESRCH; that exit is itself a change.
        for e in events {
            unsafe {
                libc::kevent(
                    kq.as_raw_fd(),
                    e,
                    1,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                );
            }
        }
    }

    fn proc_event(pid: u32) -> libc::kevent {
        event(
            pid as usize,
            libc::EVFILT_PROC,
            libc::NOTE_FORK | libc::NOTE_EXEC | libc::NOTE_EXIT,
        )
    }

    pub fn start(notify: impl Fn() + Send + 'static) -> std::io::Result<Notifier> {
        let fd = unsafe { libc::kqueue() };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let kq = Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
        register(&kq, &[event(0, libc::EVFILT_VM, libc::NOTE_VM_PRESSURE)]);
        let waiting = Arc::clone(&kq);
        std::thread::Builder::new()
            .name("guard-notices".into())
            .spawn(move || {
                let mut out = [event(0, 0, 0)];
                loop {
                    let n = unsafe {
                        libc::kevent(
                            waiting.as_raw_fd(),
                            std::ptr::null(),
                            0,
                            out.as_mut_ptr(),
                            1,
                            std::ptr::null(),
                        )
                    };
                    if n < 0
                        && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                    {
                        break;
                    }
                    if n == 1 {
                        if out[0].filter == libc::EVFILT_PROC
                            && out[0].fflags & libc::NOTE_EXIT == 0
                        {
                            // A fork or exec: the new children are in the tree now.
                            let mut seen = HashSet::new();
                            watch_tree(&waiting, out[0].ident as u32, &mut seen);
                        }
                        notify();
                    }
                }
            })?;
        Ok(Notifier { kq })
    }

    pub fn watch_tree(kq: &OwnedFd, pid: u32, seen: &mut HashSet<u32>) {
        if !seen.insert(pid) {
            return;
        }
        register(kq, &[proc_event(pid)]);
        for child in crate::guard::children_of(pid) {
            watch_tree(kq, child, seen);
        }
    }

    impl Notifier {
        pub fn track(&self, roots: &HashSet<u32>) {
            let mut seen = HashSet::new();
            for &pid in roots {
                watch_tree(&self.kq, pid, &mut seen);
            }
        }
    }
}

#[cfg(not(target_vendor = "apple"))]
impl Notifier {
    /// Linux has no notice for a process in a tree starting or ending; the 30 s repair timer reads.
    pub fn track(&self, _roots: &HashSet<u32>) {}
}

/// Start the platform's notices; `notify` runs on a thread of its own at each one.
pub fn notices(notify: impl Fn() + Send + 'static) -> std::io::Result<Notifier> {
    #[cfg(target_vendor = "apple")]
    return kq::start(notify);
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = notify;
        Ok(Notifier {})
    }
}

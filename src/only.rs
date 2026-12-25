use std::time::Duration;

const NAME: &str = "PlasticBattalion";
const TRIES: u32 = 50;
const GAP: Duration = Duration::from_millis(100);

pub enum Claim {
    Mine(Only),
    Shown,
    Stuck,
}

pub struct Only(Option<own::Hold>);

impl Only {
    pub fn called(&self) -> bool {
        self.0.as_ref().is_some_and(|h| h.called())
    }
}

pub fn claim() -> Claim {
    if cfg!(feature = "official") { ask(NAME, TRIES) } else { Claim::Mine(Only(None)) }
}

fn ask(name: &str, tries: u32) -> Claim {
    for _ in 0..tries {
        match own::take(name) {
            own::Take::Mine(hold) => return Claim::Mine(Only(hold)),
            own::Take::Heard => return Claim::Shown,
            own::Take::Waiting => std::thread::sleep(GAP),
        }
    }
    Claim::Stuck
}

#[cfg(windows)]
mod own {
    use std::ffi::c_void;

    const EXISTS: u32 = 183;
    const DENIED: u32 = 5;
    const SIGNALLED: u32 = 0;
    const ANYONE: u32 = u32::MAX;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(security: *const c_void, manual: i32, state: i32, name: *const u16) -> *mut c_void;
        fn SetEvent(event: *mut c_void) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process: u32) -> i32;
    }

    pub enum Take {
        Mine(Option<Hold>),
        Heard,
        Waiting,
    }

    pub struct Hold(*mut c_void);

    impl Hold {
        pub fn called(&self) -> bool {
            unsafe { WaitForSingleObject(self.0, 0) == SIGNALLED }
        }
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    pub fn take(name: &str) -> Take {
        let name: Vec<u16> = format!("Local\\{name}").encode_utf16().chain([0]).collect();
        unsafe {
            let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            let why = GetLastError();
            if event.is_null() {
                return if why == DENIED { Take::Waiting } else { Take::Mine(None) };
            }
            let hold = Hold(event);
            if why != EXISTS {
                return Take::Mine(Some(hold));
            }
            AllowSetForegroundWindow(ANYONE);
            SetEvent(event);
            std::thread::sleep(super::GAP);
            if hold.called() { Take::Waiting } else { Take::Heard }
        }
    }
}

#[cfg(target_os = "linux")]
mod own {
    use std::io::ErrorKind;
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixDatagram};

    unsafe extern "C" {
        fn getuid() -> u32;
    }

    pub enum Take {
        Mine(Option<Hold>),
        Heard,
        Waiting,
    }

    pub struct Hold(UnixDatagram);

    impl Hold {
        pub fn called(&self) -> bool {
            let mut called = false;
            while let Ok((_, from)) = self.0.recv_from(&mut [0; 8]) {
                called = true;
                let _ = self.0.send_to_addr(b"here", &from);
            }
            called
        }
    }

    fn call(to: &SocketAddr, name: &str) -> std::io::Result<()> {
        let back = SocketAddr::from_abstract_name(format!("{name}-{}", std::process::id()))?;
        let socket = UnixDatagram::bind_addr(&back)?;
        socket.set_read_timeout(Some(super::GAP))?;
        socket.send_to_addr(b"show", to)?;
        socket.recv(&mut [0; 8]).map(|_| ())
    }

    pub fn take(name: &str) -> Take {
        let name = format!("{name}-{}", unsafe { getuid() });
        let Ok(address) = SocketAddr::from_abstract_name(&name) else { return Take::Mine(None) };
        match UnixDatagram::bind_addr(&address) {
            Ok(socket) => Take::Mine(socket.set_nonblocking(true).is_ok().then_some(Hold(socket))),
            Err(e) if e.kind() == ErrorKind::AddrInUse => if call(&address, &name).is_ok() { Take::Heard } else { Take::Waiting },
            Err(_) => Take::Mine(None),
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod own {
    pub enum Take {
        Mine(Option<Hold>),
        Heard,
        Waiting,
    }

    pub struct Hold;

    impl Hold {
        pub fn called(&self) -> bool {
            false
        }
    }

    pub fn take(_: &str) -> Take {
        Take::Mine(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_only_shows_the_first() {
        let name = format!("PlasticBattalionTest{}", std::process::id());
        let Claim::Mine(first) = ask(&name, 1) else { panic!("nobody had it") };
        assert!(first.0.is_some() && !first.called());
        assert!(matches!(ask(&name, 2), Claim::Stuck), "the first copy isn't answering");
        while first.called() {}
        let other = name.clone();
        let second = std::thread::spawn(move || matches!(ask(&other, 50), Claim::Shown));
        let mut calls = 0;
        while !second.is_finished() {
            calls += first.called() as u32;
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(second.join().unwrap() && calls > 0 && !first.called());
        drop(first);
        assert!(matches!(ask(&name, 1), Claim::Mine(_)), "free again once closed");
    }
}

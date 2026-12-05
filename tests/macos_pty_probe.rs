#![cfg(all(target_os = "macos", feature = "use-dev-tty"))]

use std::{fs::File, io::Write, os::fd::AsRawFd, time::Duration};

use filedescriptor::{POLLIN, poll, pollfd};
use mio::{Events, Interest, Poll, Token, unix::SourceFd};
use rustix::{io::{ioctl_fionbio, read}, termios::{LocalModes, OptionalActions, SpecialCodeIndex, isatty, tcgetattr, tcsetattr}};
use rustix_openpty::openpty;

#[test]
fn compare_readiness() {
    let pty = openpty(None, None).unwrap();
    let mut termios = tcgetattr(&pty.user).unwrap();
    termios.local_modes.insert(LocalModes::ICANON);
    termios.special_codes[SpecialCodeIndex::VEOF] = 4;
    tcsetattr(&pty.user, OptionalActions::Now, &termios).unwrap();
    ioctl_fionbio(&pty.user, true).unwrap();
    let fd = pty.user.as_raw_fd();
    let mut selector = Poll::new().unwrap();
    selector.registry().register(&mut SourceFd(&fd), Token(0), Interest::READABLE).unwrap();
    let mut events = Events::with_capacity(2);
    let mut descriptors = [pollfd { fd, events: POLLIN, revents: 0 }];
    let mut master = File::from(pty.controller);
    master.write_all(b"\x04").unwrap();
    for stage in ["Ctrl-D", "hangup"] {
        if stage == "hangup" {
            drop(std::mem::replace(&mut master, File::open("/dev/null").unwrap()));
        }
        let result = poll(&mut descriptors, Some(Duration::from_millis(100)));
        selector.poll(&mut events, Some(Duration::from_millis(100))).unwrap();
        let bytes = read(&pty.user, &mut [0_u8; 64]);
        eprintln!("{stage}: select={result:?} revents={} kqueue={events:?} read={bytes:?} isatty={}", descriptors[0].revents, isatty(&pty.user));
    }
}

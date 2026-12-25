/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Inside of a Flatpak: runs terminals on the host and asks about processes there.
//!
//! Needs `--talk-name=org.freedesktop.Flatpak`. Tilix brings a program of its own to
//! the host to ask questions and starts it each time. Here one shell on the host
//! answers all of them, since we ask often.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Duration;

use glib::variant::{Handle, ToVariant};

use crate::vte_info;

const BUS_NAME: &str = "org.freedesktop.Flatpak";
const PATH: &str = "/org/freedesktop/Flatpak/Development";
const INTERFACE: &str = "org.freedesktop.Flatpak.Development";

/// Answers each line with one line. Uses what the shell has built in where it can,
/// because starting programs is slow.
const HELPER: &str = r#"while IFS= read -r question; do
answer=
case $question in
passwd) answer=$(getent passwd "$(id -u)") ;;
*/cmdline) answer=$(tr '\0\n' '  ' < "/proc/$question") ;;
*) IFS= read -r answer < "/proc/$question" ;;
esac 2>/dev/null
printf '%s\n' "$answer"
done"#;
/// The window stands still while we wait.
const PATIENCE: Duration = Duration::from_secs(1);
const HELPER_STARTS: u32 = 3;

pub fn is_sandboxed() -> bool {
    static SANDBOXED: LazyLock<bool> = LazyLock::new(|| Path::new("/.flatpak-info").exists());
    *SANDBOXED
}

/// Whether the host has such a directory. The sandbox has its own /usr, for example.
pub fn is_dir(path: &Path) -> bool {
    path.is_dir() || (is_sandboxed() && on_host(path).is_some_and(|p| p.is_dir()))
}

/// Whether the host has such a file, no matter what the sandbox has.
pub fn is_file(path: &Path) -> bool {
    if is_sandboxed() {
        return on_host(path).is_some_and(|p| p.is_file());
    }
    path.is_file()
}

/// Where the sandbox sees a path of the host.
fn on_host(path: &Path) -> Option<PathBuf> {
    let path = path.strip_prefix("/").ok()?;
    Some(Path::new("/run/host").join(path))
}

/// The arguments of the HostCommand method. `files` go to the file descriptors 0, 1
/// and so on, and are given as positions in the list that goes with the call.
fn call_arguments(
    directory: &Path,
    argv: &[String],
    environment: &[String],
    files: u32,
) -> glib::Variant {
    let files: HashMap<u32, Handle> = (0..files).map(|n| (n, Handle(n as i32))).collect();
    // A value can contain more of these signs.
    let environment: HashMap<&str, &str> = environment
        .iter()
        .filter_map(|e| e.split_once('='))
        .collect();
    // D-Bus byte strings end with a zero.
    let bytes = |text: &[u8]| -> Vec<u8> { text.iter().copied().chain([0]).collect() };
    let argv: Vec<Vec<u8>> = argv.iter().map(|a| bytes(a.as_bytes())).collect();
    // Without the flag that clears it, the command gets the environment of the
    // user's session, and not the one of the sandbox.
    let flags = 0u32;
    (
        bytes(directory.as_os_str().as_encoded_bytes()),
        argv,
        files,
        environment,
        flags,
    )
        .to_variant()
}

fn reply_pid(reply: &glib::Variant) -> i32 {
    reply.get::<(u32,)>().map_or(0, |(pid,)| pid as i32)
}

#[derive(Default)]
struct Child {
    pid: Cell<Option<i32>>,
    /// Those that ended before we knew our number.
    ended: RefCell<Vec<(i32, i32)>>,
    subscription: RefCell<Option<gio::SignalSubscription>>,
}

/// Runs a command in a terminal on the host. `started` gets its process number
/// there, and `ended` its wait status.
pub fn spawn(
    pty: &vte4::Pty,
    directory: &Path,
    argv: &[String],
    environment: &[String],
    started: impl FnOnce(Result<i32, glib::Error>) + 'static,
    ended: impl FnOnce(i32) + 'static,
) {
    let prepared = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .and_then(|bus| Ok((bus, terminal_files(pty)?)));
    let (bus, files) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => return started(Err(error)),
    };
    let (major, minor, micro) = vte_info::version();
    let mut environment = environment.to_vec();
    environment.extend([
        "TERM=xterm-256color".to_owned(),
        "COLORTERM=truecolor".to_owned(),
        format!("VTE_VERSION={}", major * 10000 + minor * 100 + micro),
    ]);
    let arguments = call_arguments(directory, argv, &environment, 3);

    let child = Rc::new(Child::default());
    let ended = Rc::new(Cell::new(Some(ended)));
    let subscription = bus.subscribe_to_signal(
        Some(BUS_NAME),
        Some(INTERFACE),
        Some("HostCommandExited"),
        Some(PATH),
        None,
        gio::DBusSignalFlags::NONE,
        glib::clone!(
            #[weak]
            child,
            #[strong]
            ended,
            move |signal| {
                let Some((pid, status)) = signal.parameters.get::<(u32, u32)>() else {
                    return;
                };
                let (pid, status) = (pid as i32, status as i32);
                match child.pid.get() {
                    None => child.ended.borrow_mut().push((pid, status)),
                    Some(ours) if ours == pid => finish(&child, &ended, status),
                    Some(_) => {}
                }
            }
        ),
    );
    child.subscription.replace(Some(subscription));

    bus.call_with_unix_fd_list(
        Some(BUS_NAME),
        PATH,
        INTERFACE,
        "HostCommand",
        Some(&arguments),
        Some(glib::VariantTy::new("(u)").expect("this is a type")),
        gio::DBusCallFlags::NONE,
        -1,
        Some(&files),
        gio::Cancellable::NONE,
        // Keeps the child until the reply is here. From then on the list of children
        // does.
        move |result| match result {
            Ok((reply, _)) => {
                let pid = reply_pid(&reply);
                child.pid.set(Some(pid));
                started(Ok(pid));
                let early = child
                    .ended
                    .take()
                    .into_iter()
                    .find(|(ended, _)| *ended == pid);
                match early {
                    Some((_, status)) => finish(&child, &ended, status),
                    None => CHILDREN.with_borrow_mut(|children| children.push(child)),
                }
            }
            Err(error) => {
                child.subscription.take();
                started(Err(error));
            }
        },
    );
}

thread_local! {
    /// The children that run, for as long as we wait for their end.
    static CHILDREN: RefCell<Vec<Rc<Child>>> = const { RefCell::new(Vec::new()) };
    static HELPER_STATE: RefCell<Helper> = const { RefCell::new(Helper { connection: None, starts: 0 }) };
}

fn finish<F: FnOnce(i32)>(child: &Rc<Child>, ended: &Cell<Option<F>>, status: i32) {
    CHILDREN.with_borrow_mut(|children| children.retain(|c| !Rc::ptr_eq(c, child)));
    // Not from within its own signal.
    let subscription = child.subscription.take();
    glib::idle_add_local_once(move || drop(subscription));
    if let Some(ended) = ended.take() {
        ended(status);
    }
}

/// The side of the terminal that a program uses, as its input, output and errors.
fn terminal_files(pty: &vte4::Pty) -> Result<gio::UnixFDList, glib::Error> {
    use rustix::pty::{OpenptFlags, ioctl_tiocgptpeer};
    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
    let side = ioctl_tiocgptpeer(pty.fd(), flags).map_err(io::Error::from);
    file_list(side.map_err(to_glib)?.as_fd(), 3)
}

fn file_list(file: std::os::fd::BorrowedFd, copies: u32) -> Result<gio::UnixFDList, glib::Error> {
    let files: io::Result<Vec<OwnedFd>> = (0..copies).map(|_| file.try_clone_to_owned()).collect();
    Ok(gio::UnixFDList::from_array(files.map_err(to_glib)?))
}

fn to_glib(error: io::Error) -> glib::Error {
    glib::Error::new(gio::IOErrorEnum::Failed, &error.to_string())
}

/// The shell on the host that answers questions.
struct Helper {
    connection: Option<BufReader<UnixStream>>,
    starts: u32,
}

impl Helper {
    fn ask(&mut self, question: &str) -> Option<String> {
        if self.connection.is_none() {
            // It may have been killed, but do not try forever.
            if self.starts == HELPER_STARTS {
                return None;
            }
            self.starts += 1;
            match start_helper() {
                Ok(connection) => self.connection = Some(connection),
                Err(error) => {
                    glib::g_warning!("tilix-rs", "Cannot run commands on the host: {error}");
                    return None;
                }
            }
        }
        let answer = exchange(self.connection.as_mut()?, question);
        if let Err(error) = &answer {
            // A late answer would be taken for that to the next question.
            self.connection = None;
            glib::g_warning!("tilix-rs", "The host does not answer: {error}");
        }
        answer.ok().filter(|answer| !answer.is_empty())
    }
}

fn exchange(connection: &mut BufReader<UnixStream>, question: &str) -> io::Result<String> {
    connection
        .get_mut()
        .write_all(format!("{question}\n").as_bytes())?;
    let mut answer = Vec::new();
    connection.read_until(b'\n', &mut answer)?;
    if answer.pop() != Some(b'\n') {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

fn start_helper() -> Result<BufReader<UnixStream>, glib::Error> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    let (ours, theirs) = UnixStream::pair().map_err(to_glib)?;
    ours.set_read_timeout(Some(PATIENCE)).map_err(to_glib)?;
    let argv = ["/bin/sh", "-c", HELPER].map(str::to_owned);
    let arguments = call_arguments(Path::new("/"), &argv, &[], 2);
    bus.call_with_unix_fd_list_sync(
        Some(BUS_NAME),
        PATH,
        INTERFACE,
        "HostCommand",
        Some(&arguments),
        None,
        gio::DBusCallFlags::NONE,
        -1,
        Some(&file_list(theirs.as_fd(), 2)?),
        gio::Cancellable::NONE,
    )?;
    Ok(BufReader::new(ours))
}

/// First line of a file in the host's /proc, where zeros are spaces.
pub fn read_proc(name: &str) -> Option<String> {
    HELPER_STATE.with_borrow_mut(|helper| helper.ask(name))
}

/// The user's shell on the host. The one in the sandbox says nothing about it.
pub fn user_shell() -> Option<String> {
    let entry = HELPER_STATE.with_borrow_mut(|helper| helper.ask("passwd"))?;
    shell_from_passwd(&entry).map(str::to_owned)
}

fn shell_from_passwd(entry: &str) -> Option<&str> {
    entry.split(':').nth(6).filter(|shell| !shell.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_have_the_type_of_the_method() {
        let argv = ["ls".to_owned(), "a b".to_owned()];
        let environment = ["A=b=c".to_owned(), "EMPTY=".to_owned()];
        let arguments = call_arguments(Path::new("/x"), &argv, &environment, 3);
        assert_eq!(arguments.type_().as_str(), "(ayaaya{uh}a{ss}u)");
        assert_eq!(arguments.child_value(0).get(), Some(b"/x\0".to_vec()));
        let environment: HashMap<String, String> = arguments.child_value(3).get().unwrap();
        assert_eq!(environment["A"], "b=c");
        assert_eq!(environment["EMPTY"], "");
        assert_eq!(arguments.child_value(2).n_children(), 3);
    }

    #[test]
    fn shells() {
        assert_eq!(
            shell_from_passwd("me:x:1000:1000:Me,,,:/home/me:/bin/zsh"),
            Some("/bin/zsh")
        );
        assert_eq!(shell_from_passwd("me:x:1000:1000::/home/me:"), None);
        assert_eq!(shell_from_passwd(""), None);
    }

    /// Runs the helper here instead of on the host.
    #[test]
    fn helper_answers() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let output: OwnedFd = theirs.try_clone().unwrap().into();
        let mut shell = std::process::Command::new("/bin/sh")
            .args(["-c", HELPER])
            .stdin(OwnedFd::from(theirs))
            .stdout(output)
            .spawn()
            .unwrap();
        let mut connection = BufReader::new(ours);
        let mut ask = |question: &str| exchange(&mut connection, question).unwrap();
        let pid = std::process::id();
        assert!(ask(&format!("{pid}/stat")).starts_with(&format!("{pid} (")));
        assert!(ask(&format!("{pid}/cmdline")).contains("tilix"));
        assert_eq!(ask("none/stat"), "");
        assert_eq!(ask("none/cmdline"), "");
        assert!(ask("passwd").split(':').count() >= 7);
        assert!(ask(&format!("{pid}/stat")).starts_with(&format!("{pid} (")));
        // It must not stay behind on the host.
        drop(connection);
        assert!(shell.wait().unwrap().success());
    }
}

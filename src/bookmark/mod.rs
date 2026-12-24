/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Bookmarks: places and commands to type into a terminal, arranged in folders.
//! The file has the format of Tilix.

pub mod dialogs;
mod list;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

pub use self::list::{BookmarkList, Show, report};
use crate::shell;

const FILE: &str = "tilix-rs/bookmarks.json";
const TILIX_FILE: &str = "tilix/bookmarks.json";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Protocol {
    #[default]
    Ssh,
    Telnet,
    Ftp,
    Sftp,
}

impl Protocol {
    pub const ALL: [Self; 4] = [Self::Ssh, Self::Telnet, Self::Ftp, Self::Sftp];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ssh => "SSH",
            Self::Telnet => "TELNET",
            Self::Ftp => "FTP",
            Self::Sftp => "SFTP",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remote {
    pub protocol: Protocol,
    pub host: String,
    /// 0 stands for the usual port of the protocol.
    pub port: u16,
    pub user: String,
    pub parameters: String,
    pub command: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Folder(Vec<Bookmark>),
    Path(String),
    Remote(Remote),
    Command(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    /// Only valid while the program runs.
    pub id: u64,
    pub name: String,
    pub kind: Kind,
}

/// Where to put a bookmark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// At the end of a folder, or of the top level.
    Into(Option<u64>),
    Before(u64),
    After(u64),
}

impl Bookmark {
    pub fn new(name: &str, kind: Kind) -> Self {
        Self {
            id: next_id(),
            name: name.to_owned(),
            kind,
        }
    }

    pub fn children(&self) -> Option<&[Bookmark]> {
        match &self.kind {
            Kind::Folder(children) => Some(children),
            _ => None,
        }
    }

    pub fn icon(&self) -> &'static str {
        match self.kind {
            Kind::Folder(_) => "folder-symbolic",
            Kind::Path(_) => "mark-location-symbolic",
            Kind::Remote(_) => "folder-remote-symbolic",
            Kind::Command(_) => "application-x-executable-symbolic",
        }
    }

    /// What to type into the terminal.
    pub fn terminal_command(&self) -> String {
        match &self.kind {
            Kind::Folder(_) => String::new(),
            Kind::Path(path) => format!("cd {}", shell::quote_path(path)),
            Kind::Command(command) => command.clone(),
            Kind::Remote(remote) => remote.terminal_command(),
        }
    }

    fn parse(value: &Value) -> Result<Self, String> {
        let text = |key: &str| {
            let text = value.get(key).and_then(Value::as_str);
            text.map(str::to_owned)
                .ok_or(format!("'{key}' is missing or not a text"))
        };
        let optional = |key: &str| text(key).unwrap_or_default();
        let name = text("name")?;
        let kind = match text("type")?.as_str() {
            "FOLDER" => return Err("a folder in the wrong place".into()),
            "PATH" => Kind::Path(text("path")?),
            "COMMAND" => Kind::Command(text("command")?),
            "REMOTE" => {
                let protocol = text("protocolType")?;
                let known = Protocol::ALL.into_iter().find(|p| p.name() == protocol);
                let port = value.get("port").and_then(Value::as_u64).unwrap_or(0);
                Kind::Remote(Remote {
                    protocol: known.ok_or(format!("unknown protocol '{protocol}'"))?,
                    host: text("host")?,
                    port: u16::try_from(port).map_err(|_| format!("wrong port {port}"))?,
                    user: optional("user"),
                    parameters: optional("params"),
                    command: optional("command"),
                })
            }
            other => return Err(format!("unknown type '{other}'")),
        };
        Ok(Self::new(&name, kind))
    }

    fn to_json(&self) -> Value {
        let mut fields = Map::new();
        let mut set = |key: &str, value: Value| fields.insert(key.to_owned(), value);
        set("name", json!(self.name));
        match &self.kind {
            Kind::Folder(children) => {
                set("type", json!("FOLDER"));
                set("list", children.iter().map(Self::to_json).collect());
            }
            Kind::Path(path) => {
                set("type", json!("PATH"));
                set("path", json!(path));
            }
            Kind::Command(command) => {
                set("type", json!("COMMAND"));
                set("command", json!(command));
            }
            Kind::Remote(remote) => {
                set("type", json!("REMOTE"));
                set("protocolType", json!(remote.protocol.name()));
                set("host", json!(remote.host));
                set("port", json!(remote.port));
                set("user", json!(remote.user));
                set("params", json!(remote.parameters));
                set("command", json!(remote.command));
            }
        }
        Value::Object(fields)
    }
}

impl Remote {
    fn terminal_command(&self) -> String {
        let login = match self.user.as_str() {
            "" => self.host.clone(),
            user => format!("{user}@{}", self.host),
        };
        let port = self.port;
        let mut words = Vec::new();
        let program = match self.protocol {
            Protocol::Ssh => "ssh",
            Protocol::Telnet => "telnet",
            Protocol::Ftp => "ftp",
            Protocol::Sftp => "sftp",
        };
        words.push(program.to_owned());
        if !self.parameters.is_empty() {
            words.push(self.parameters.clone());
        }
        match self.protocol {
            Protocol::Ssh => {
                words.push(login);
                if port > 0 {
                    words.push(format!("-p {port}"));
                }
                if !self.command.is_empty() {
                    words.push(format!("\"{}\"", self.command));
                }
            }
            // Unlike ftp it takes a second word for a file.
            Protocol::Sftp => {
                if port > 0 {
                    words.push(format!("-P {port}"));
                }
                words.push(login);
            }
            Protocol::Telnet | Protocol::Ftp => {
                let telnet = self.protocol == Protocol::Telnet;
                words.push(if telnet { self.host.clone() } else { login });
                if port > 0 {
                    words.push(port.to_string());
                }
            }
        }
        words.join(" ")
    }
}

// Trees

/// Reads a list of bookmarks. What makes no sense is left out and reported.
fn parse_list(value: &Value, problems: &mut Vec<String>) -> Vec<Bookmark> {
    let Some(items) = value.get("list").and_then(Value::as_array) else {
        problems.push("a folder without a list".into());
        return Vec::new();
    };
    let mut bookmarks = Vec::new();
    for item in items {
        if item.get("type").and_then(Value::as_str) == Some("FOLDER") {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("");
            let children = parse_list(item, problems);
            bookmarks.push(Bookmark::new(name, Kind::Folder(children)));
            continue;
        }
        match Bookmark::parse(item) {
            Ok(bookmark) => bookmarks.push(bookmark),
            Err(problem) => problems.push(problem),
        }
    }
    bookmarks
}

fn parse_file(text: &str) -> (Vec<Bookmark>, Vec<String>) {
    let mut problems = Vec::new();
    let bookmarks = match serde_json::from_str(text) {
        Ok(value) => parse_list(&value, &mut problems),
        Err(error) => {
            problems.push(error.to_string());
            Vec::new()
        }
    };
    (bookmarks, problems)
}

fn to_file(bookmarks: &[Bookmark]) -> String {
    let list: Value = bookmarks.iter().map(Bookmark::to_json).collect();
    let root = json!({ "type": "FOLDER", "name": "Root", "list": list });
    format!("{root:#}\n")
}

fn find(list: &[Bookmark], id: u64) -> Option<&Bookmark> {
    list.iter().find_map(|bookmark| {
        if bookmark.id == id {
            return Some(bookmark);
        }
        find(bookmark.children()?, id)
    })
}

/// The list that has a bookmark, and its index there.
fn locate(list: &mut Vec<Bookmark>, id: u64) -> Option<(&mut Vec<Bookmark>, usize)> {
    if let Some(index) = list.iter().position(|b| b.id == id) {
        return Some((list, index));
    }
    list.iter_mut()
        .find_map(|bookmark| match &mut bookmark.kind {
            Kind::Folder(children) => locate(children, id),
            _ => None,
        })
}

fn take(list: &mut Vec<Bookmark>, id: u64) -> Option<Bookmark> {
    let (list, index) = locate(list, id)?;
    Some(list.remove(index))
}

/// Returns false if there is no such place. Then the bookmark is at the end.
fn insert(list: &mut Vec<Bookmark>, place: Place, bookmark: Bookmark) -> bool {
    let found = match place {
        Place::Into(None) => {
            list.push(bookmark);
            return true;
        }
        Place::Into(Some(id)) => locate(list, id).and_then(|(list, index)| {
            let Kind::Folder(children) = &mut list[index].kind else {
                return None;
            };
            let end = children.len();
            Some((children, end))
        }),
        Place::Before(id) => locate(list, id),
        Place::After(id) => locate(list, id).map(|(list, index)| (list, index + 1)),
    };
    match found {
        Some((list, index)) => list.insert(index, bookmark),
        None => {
            list.push(bookmark);
            return false;
        }
    }
    true
}

/// Moves a bookmark, unless that would put a folder into itself.
fn move_in(list: &mut Vec<Bookmark>, id: u64, place: Place) -> bool {
    let target = match place {
        Place::Into(target) => target,
        Place::Before(target) | Place::After(target) => Some(target),
    };
    let Some(bookmark) = find(list, id) else {
        return false;
    };
    if let Some(target) = target {
        let inside = target == id
            || bookmark
                .children()
                .is_some_and(|c| find(c, target).is_some());
        let valid = match (find(list, target), place) {
            (None, _) => false,
            (Some(folder), Place::Into(_)) => folder.children().is_some(),
            _ => true,
        };
        if inside || !valid {
            return false;
        }
    }
    let bookmark = take(list, id).expect("found above");
    insert(list, place, bookmark)
}

// The bookmarks of the user

/// Returns false when it is no longer needed.
type Listener = Box<dyn Fn() -> bool>;

thread_local! {
    static BOOKMARKS: RefCell<Option<Vec<Bookmark>>> = const { RefCell::new(None) };
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

fn next_id() -> u64 {
    NEXT_ID.replace(NEXT_ID.get() + 1)
}

fn load(path: &Path) -> Vec<Bookmark> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            glib::g_warning!("tilix-rs", "{}: {error}", path.display());
            keep_copy(path);
            return Vec::new();
        }
    };
    let (bookmarks, problems) = parse_file(&text);
    for problem in &problems {
        glib::g_warning!("tilix-rs", "{}: {problem}", path.display());
    }
    if !problems.is_empty() {
        keep_copy(path);
    }
    bookmarks
}

/// Saving would lose what we could not read.
fn keep_copy(path: &Path) {
    let copy = path.with_extension("json.bad");
    match std::fs::copy(path, &copy) {
        Ok(_) => glib::g_warning!("tilix-rs", "The file is kept as {}", copy.display()),
        Err(error) => glib::g_warning!("tilix-rs", "{}: {error}", copy.display()),
    }
}

fn path() -> PathBuf {
    glib::user_config_dir().join(FILE)
}

/// Gives access to all bookmarks.
pub fn with<T>(run: impl FnOnce(&[Bookmark]) -> T) -> T {
    BOOKMARKS.with_borrow_mut(|all| run(all.get_or_insert_with(|| load(&path()))))
}

/// Changes the bookmarks, saves them and tells everyone who shows them.
fn change<T>(run: impl FnOnce(&mut Vec<Bookmark>) -> T) -> Result<T, glib::Error> {
    let (result, text) = BOOKMARKS.with_borrow_mut(|all| {
        let all = all.get_or_insert_with(|| load(&path()));
        let result = run(all);
        (result, to_file(all))
    });
    let listeners = LISTENERS.take();
    let mut listeners: Vec<_> = listeners.into_iter().filter(|run| run()).collect();
    LISTENERS.with_borrow_mut(|new| new.append(&mut listeners));
    let path = path();
    if let Some(folder) = path.parent()
        && let Err(error) = std::fs::create_dir_all(folder)
    {
        return Err(glib::Error::new(
            glib::FileError::Failed,
            &format!("{}: {error}", folder.display()),
        ));
    }
    // Replaces the file in one step. It can hold commands with secrets.
    glib::file_set_contents_full(
        &path,
        text.as_bytes(),
        glib::FileSetContentsFlags::CONSISTENT,
        0o600,
    )?;
    Ok(result)
}

/// Calls something after each change until it returns false.
pub fn on_change(run: impl Fn() -> bool + 'static) {
    LISTENERS.with_borrow_mut(|all| all.push(Box::new(run)));
}

pub fn get(id: u64) -> Option<Bookmark> {
    with(|all| find(all, id).cloned())
}

pub fn add(place: Place, bookmark: Bookmark) -> Result<(), glib::Error> {
    change(|all| {
        insert(all, place, bookmark);
    })
}

/// Changes name and content. A folder keeps what is in it.
pub fn update(id: u64, name: &str, kind: Kind) -> Result<(), glib::Error> {
    change(|all| {
        if let Some((list, index)) = locate(all, id) {
            let bookmark = &mut list[index];
            bookmark.name = name.to_owned();
            if bookmark.children().is_none() {
                bookmark.kind = kind;
            }
        }
    })
}

pub fn remove(id: u64) -> Result<(), glib::Error> {
    change(|all| {
        take(all, id);
    })
}

pub fn move_to(id: u64, place: Place) -> Result<bool, glib::Error> {
    change(|all| move_in(all, id, place))
}

// Tilix

/// Whether Tilix has bookmarks while there are none here.
pub fn can_import() -> bool {
    with(<[Bookmark]>::is_empty) && !tilix_bookmarks().is_empty()
}

fn tilix_bookmarks() -> Vec<Bookmark> {
    let text = std::fs::read_to_string(glib::user_config_dir().join(TILIX_FILE));
    parse_file(&text.unwrap_or_default()).0
}

/// Copies the bookmarks of Tilix, which keeps its own.
pub fn import() -> Result<(), glib::Error> {
    if can_import() {
        change(|all| *all = tilix_bookmarks())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Tilix 1.9 writes it.
    const TILIX: &str = r#"{
        "list": [
            {"name": "Home", "path": "\/home\/me", "type": "PATH"},
            {"name": "Work", "type": "FOLDER", "list": [
                {"command": "uptime", "host": "far", "name": "Far", "params": "-v", "port": 2222,
                 "protocolType": "SSH", "type": "REMOTE", "user": "me"},
                {"command": "make", "name": "Build", "type": "COMMAND"}
            ]}
        ],
        "name": "Root",
        "type": "FOLDER"
    }"#;

    fn names(list: &[Bookmark]) -> String {
        let name = |b: &Bookmark| match b.children() {
            Some(children) => format!("{}({})", b.name, names(children)),
            None => b.name.clone(),
        };
        list.iter().map(name).collect::<Vec<_>>().join(" ")
    }

    fn id(list: &[Bookmark], name: &str) -> u64 {
        fn search(list: &[Bookmark], name: &str) -> Option<u64> {
            list.iter().find_map(|b| {
                let own = (b.name == name).then_some(b.id);
                own.or_else(|| search(b.children()?, name))
            })
        }
        search(list, name).unwrap()
    }

    #[test]
    fn file_round_trip() {
        let (all, problems) = parse_file(TILIX);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(names(&all), "Home Work(Far Build)");
        let ours: Value = serde_json::from_str(&to_file(&all)).unwrap();
        assert_eq!(ours, serde_json::from_str::<Value>(TILIX).unwrap());
    }

    #[test]
    fn bad_entries_are_left_out() {
        let text = r#"{"list": [{"type": "NEW", "name": "a"}, {"type": "COMMAND", "name": "b"},
            {"type": "COMMAND", "name": "c", "command": "ls"}]}"#;
        let (all, problems) = parse_file(text);
        assert_eq!((names(&all).as_str(), problems.len()), ("c", 2));
        assert_eq!(parse_file("{").1.len(), 1);
        assert_eq!(parse_file("[]").1.len(), 1);
    }

    #[test]
    fn moving() {
        let mut all = parse_file(TILIX).0;
        let (home, work) = (id(&all, "Home"), id(&all, "Work"));
        let (far, build) = (id(&all, "Far"), id(&all, "Build"));
        assert!(move_in(&mut all, home, Place::After(far)));
        assert_eq!(names(&all), "Work(Far Home Build)");
        assert!(move_in(&mut all, build, Place::Before(far)));
        assert_eq!(names(&all), "Work(Build Far Home)");
        assert!(move_in(&mut all, far, Place::Into(None)));
        assert!(move_in(&mut all, home, Place::Into(None)));
        assert!(move_in(&mut all, home, Place::Into(Some(work))));
        assert_eq!(names(&all), "Work(Build Home) Far");
        // Not into itself, beside itself, into what is no folder or is gone.
        for (what, place) in [
            (work, Place::Into(Some(work))),
            (work, Place::Before(home)),
            (work, Place::After(work)),
            (home, Place::Into(Some(far))),
            (home, Place::Into(Some(0))),
            (0, Place::Into(None)),
        ] {
            assert!(!move_in(&mut all, what, place), "{place:?}");
        }
        assert_eq!(names(&all), "Work(Build Home) Far");
    }

    #[test]
    fn commands() {
        let command = |kind| Bookmark::new("", kind).terminal_command();
        assert_eq!(command(Kind::Path("/a b/$c".into())), "cd '/a b/$c'");
        assert_eq!(command(Kind::Path("/srv/x-1".into())), "cd /srv/x-1");
        let remote = |protocol, port| {
            command(Kind::Remote(Remote {
                protocol,
                port,
                host: "far".into(),
                user: "me".into(),
                parameters: "-v".into(),
                command: "top".into(),
            }))
        };
        assert_eq!(remote(Protocol::Ssh, 0), "ssh -v me@far \"top\"");
        assert_eq!(remote(Protocol::Ssh, 22), "ssh -v me@far -p 22 \"top\"");
        assert_eq!(remote(Protocol::Telnet, 23), "telnet -v far 23");
        assert_eq!(remote(Protocol::Ftp, 21), "ftp -v me@far 21");
        assert_eq!(remote(Protocol::Sftp, 22), "sftp -v -P 22 me@far");
    }
}

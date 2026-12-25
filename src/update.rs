/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Tells the user about a newer release. Not in Tilix. Only looks if the user agreed,
//! and never downloads or installs anything.
//!
//! Packages that get their updates in another way can leave this out:
//! `cargo build --release --no-default-features`.

use std::time::Duration;

use gtk::prelude::*;
use soup::prelude::*;

use crate::settings;
use crate::window::Window;

/// Leaves out drafts and pre-releases.
const LATEST_URL: &str = "https://api.github.com/repos/alexblaeuer/tilix-rs/releases/latest";
const DOWNLOAD_PAGE: &str = "https://github.com/alexblaeuer/tilix-rs/releases/latest";
const NOTIFICATION: &str = "update";
const FIRST_CHECK: Duration = Duration::from_secs(5);
/// How often to see whether a day has passed. Terminals can stay open for weeks.
const INTERVAL: Duration = Duration::from_secs(60 * 60);
const DAY: i64 = 24 * 60 * 60;

/// Major, minor and patch number, and whether it is final: 1.0.0-rc1 is older than 1.0.0.
type Version = (u64, u64, u64, bool);

fn parse_version(text: &str) -> Option<Version> {
    let text = text.strip_prefix('v').unwrap_or(text);
    // Without build metadata, which says nothing about the age.
    let text = text.split('+').next()?;
    let (numbers, is_final) = match text.split_once('-') {
        Some((numbers, _)) => (numbers, false),
        None => (text, true),
    };
    let mut parts = numbers.split('.').map(|part| part.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??, is_final);
    parts.next().is_none().then_some(version)
}

/// The version in GitHub's answer, if it is newer than the current one.
fn newer_version(answer: &[u8], current: &str) -> Result<Option<String>, String> {
    let release: serde_json::Value =
        serde_json::from_slice(answer).map_err(|error| error.to_string())?;
    let tag = release["tag_name"].as_str().ok_or("no version found")?;
    let latest = parse_version(tag).ok_or("the version is not readable")?;
    let current = parse_version(current).ok_or("our version is not readable")?;
    let name = tag.strip_prefix('v').unwrap_or(tag);
    Ok((latest > current).then(|| name.to_owned()))
}

/// Whether a day has passed, or the clock was set back.
fn is_due(last: i64, now: i64) -> bool {
    now < last || now - last >= DAY
}

/// Asks GitHub for a newer version than this one.
async fn find_newer() -> Result<Option<String>, String> {
    let mut url = LATEST_URL.to_owned();
    // For tests with a server of their own.
    if cfg!(debug_assertions)
        && let Ok(other) = std::env::var("TILIX_RS_UPDATE_URL")
    {
        url = other;
    }
    // GitHub wants a user agent. The version is nobody's business.
    let session = soup::Session::builder()
        .user_agent("tilix-rs")
        .timeout(20)
        .build();
    let message = soup::Message::new("GET", &url).map_err(|error| error.to_string())?;
    if let Some(headers) = message.request_headers() {
        headers.append("Accept", "application/vnd.github+json");
    }
    let answer = session
        .send_and_read_future(&message, glib::Priority::LOW)
        .await
        .map_err(|error| error.to_string())?;
    match message.status() {
        soup::Status::Ok => newer_version(&answer, env!("CARGO_PKG_VERSION")),
        // There is no release yet.
        soup::Status::NotFound => Ok(None),
        status => Err(format!("the server answered {status:?}")),
    }
}

/// Adds the action of the notification and starts to look regularly.
pub fn start(app: &gtk::Application) {
    let show = gio::ActionEntry::builder("show-download-page")
        .activate(|app: &gtk::Application, _, _| show_download_page(app))
        .build();
    app.add_action_entries([show]);
    for (delay, repeat) in [(FIRST_CHECK, false), (INTERVAL, true)] {
        let app = app.downgrade();
        glib::timeout_add_local(delay, move || {
            let Some(app) = app.upgrade() else {
                return glib::ControlFlow::Break;
            };
            glib::spawn_future_local(check_if_due(app));
            if repeat {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

async fn check_if_due(app: gtk::Application) {
    let global = settings::global();
    let now = glib::real_time() / 1_000_000;
    if !global.boolean("update-check") || !is_due(global.int64("update-last-check"), now) {
        return;
    }
    let newer = match find_newer().await {
        Ok(newer) => newer,
        // Such as without a connection. The next hour tries again.
        Err(error) => {
            glib::g_debug!("tilix-rs", "Could not look for updates: {error}");
            return;
        }
    };
    report(global.set_int64("update-last-check", now));
    if let Some(version) = newer
        && global.string("update-notified-version") != version
        && global.boolean("update-check")
    {
        report(global.set_string("update-notified-version", &version));
        notify(&app, &version);
    }
}

fn notify(app: &gtk::Application, version: &str) {
    let notification = gio::Notification::new(&format!("Tilix-rs {version} is available"));
    let current = env!("CARGO_PKG_VERSION");
    notification.set_body(Some(&format!("You have version {current}.")));
    notification.set_default_action("app.show-download-page");
    notification.add_button("Open Download Page", "app.show-download-page");
    app.send_notification(Some(NOTIFICATION), &notification);
}

fn show_download_page(app: &gtk::Application) {
    // A click on the notification can start the app, which has no window then.
    let hold = app.hold();
    gtk::UriLauncher::new(DOWNLOAD_PAGE).launch(
        app.active_window().as_ref(),
        gio::Cancellable::NONE,
        move |result| {
            if let Err(error) = result {
                glib::g_warning!("tilix-rs", "Could not open the download page: {error}");
            }
            drop(hold);
        },
    );
}

/// Asks once whether to look for updates.
pub fn offer(app: &gtk::Application, parent: &Window) {
    let global = settings::global();
    if global.boolean("update-check-offered") {
        return;
    }
    let alert = gtk::AlertDialog::builder()
        .modal(true)
        .message("Look for new versions?")
        .detail(
            "Tilix-rs can ask GitHub once a day whether there is a newer version, and notify you. \
             It does not install anything. You can change this in the preferences.",
        )
        .buttons(["Don't Look", "Look for Updates"])
        .cancel_button(0)
        .default_button(1)
        .build();
    let app = app.clone();
    alert.choose(Some(parent), gio::Cancellable::NONE, move |answer| {
        // An error means the window went away; the next start asks again.
        if let Ok(button) = answer {
            report(global.set_boolean("update-check", button == 1));
            report(global.set_boolean("update-check-offered", true));
            glib::spawn_future_local(check_if_due(app));
        }
    });
}

/// A button for the preferences that looks right away and shows the result.
pub fn check_now_row() -> gtk::Box {
    let button = gtk::Button::with_label("Check Now");
    let result = gtk::Label::new(None);
    let link = gtk::LinkButton::with_label(DOWNLOAD_PAGE, "Open Download Page");
    link.set_visible(false);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.append(&button);
    row.append(&result);
    row.append(&link);
    button.connect_clicked(move |button| {
        button.set_sensitive(false);
        link.set_visible(false);
        result.set_label("Checking…");
        let (button, result, link) = (button.clone(), result.clone(), link.clone());
        glib::spawn_future_local(async move {
            let newer = find_newer().await;
            link.set_visible(matches!(newer, Ok(Some(_))));
            result.set_label(&match newer {
                Ok(Some(version)) => format!("Version {version} is available"),
                Ok(None) => "You have the latest version".to_owned(),
                Err(error) => {
                    glib::g_message!("tilix-rs", "Could not look for updates: {error}");
                    "Could not reach GitHub".to_owned()
                }
            });
            button.set_sensitive(true);
        });
    });
    row
}

fn report(result: Result<(), glib::BoolError>) {
    if let Err(error) = result {
        glib::g_warning!("tilix-rs", "Could not save a setting: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn newer(tag: &str, current: &str) -> Option<String> {
        newer_version(format!(r#"{{"tag_name": "{tag}"}}"#).as_bytes(), current).unwrap()
    }

    #[test]
    fn only_newer_versions_count() {
        assert_eq!(newer("v0.2.0", "0.1.0").as_deref(), Some("0.2.0"));
        assert_eq!(newer("0.10.0", "0.9.9").as_deref(), Some("0.10.0"));
        assert_eq!(newer("v1.0.0", "1.0.0-rc1").as_deref(), Some("1.0.0"));
        assert_eq!(newer("v0.1.0", "0.1.0"), None);
        assert_eq!(newer("v0.1.0", "0.2.0"), None);
        assert_eq!(newer("v1.0.0-rc1", "1.0.0"), None);
        assert_eq!(newer("v0.1.0+build", "0.1.0"), None);
    }

    #[test]
    fn strange_answers_are_errors() {
        for answer in [
            "",
            "<html>",
            "[]",
            "{}",
            r#"{"tag_name": 1}"#,
            r#"{"tag_name": "nightly"}"#,
            r#"{"tag_name": "v1.0"}"#,
            r#"{"tag_name": "v1.0.0.0"}"#,
        ] {
            assert!(
                newer_version(answer.as_bytes(), "0.1.0").is_err(),
                "{answer}"
            );
        }
    }

    #[test]
    fn checks_are_a_day_apart() {
        let now = 1_800_000_000;
        assert!(is_due(0, now));
        assert!(!is_due(now - DAY + 1, now));
        assert!(is_due(now - DAY, now));
        assert!(is_due(now + 60, now));
    }
}

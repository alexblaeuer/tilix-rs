/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! `${...}` variables in terminal titles.

/// Values a title can refer to.
#[derive(Debug, Default, Clone)]
pub struct Values {
    pub title: String,
    pub icon_title: String,
    pub id: usize,
    pub directory: String,
    pub hostname: String,
    pub username: String,
    pub columns: i64,
    pub rows: i64,
}

impl Values {
    fn get(&self, name: &str) -> Option<String> {
        Some(match name {
            "title" => self.title.clone(),
            "iconTitle" => self.icon_title.clone(),
            "id" => self.id.to_string(),
            "directory" => self.directory.clone(),
            "hostname" => self.hostname.clone(),
            "username" => self.username.clone(),
            "columns" => self.columns.to_string(),
            "rows" => self.rows.to_string(),
            _ => return None,
        })
    }

    pub fn expand(&self, template: &str) -> String {
        expand(template, |name| self.get(name))
    }

    /// Like `expand`, for templates that hold Pango markup.
    pub fn expand_markup(&self, template: &str) -> String {
        expand(template, |name| {
            self.get(name)
                .map(|value| glib::markup_escape_text(&value).to_string())
        })
    }
}

/// Replaces known variables in one pass, so that values are never expanded again.
fn expand(template: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        let value = rest[at..]
            .find('}')
            .and_then(|len| Some((lookup(&rest[at + 2..at + len])?, len + 1)));
        match value {
            Some((value, len)) => {
                out.push_str(&value);
                rest = &rest[at + len..];
            }
            None => {
                out.push_str("${");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> Values {
        Values {
            title: "a <b> ${id}".into(),
            id: 2,
            ..Values::default()
        }
    }

    #[test]
    fn expands_once() {
        assert_eq!(values().expand("${id}: ${title}"), "2: a <b> ${id}");
    }

    #[test]
    fn unknown_variables_stay() {
        assert_eq!(values().expand("${x} ${ ${id} ${"), "${x} ${ 2 ${");
    }

    #[test]
    fn markup_escapes_values_only() {
        assert_eq!(
            values().expand_markup("<b>${title}</b>"),
            "<b>a &lt;b&gt; ${id}</b>"
        );
    }
}

/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! `${...}` variables in titles of terminals, sessions and windows.

/// Replaces known variables in one pass, so that values are never expanded again.
pub fn expand(template: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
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

/// Like `expand`, for templates that hold Pango markup.
pub fn expand_markup(template: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    expand(template, |name| {
        lookup(name).map(|value| glib::markup_escape_text(&value).to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(name: &str) -> Option<String> {
        Some(match name {
            "title" => "a <b> ${id}".to_owned(),
            "id" => "2".to_owned(),
            _ => return None,
        })
    }

    #[test]
    fn expands_once() {
        assert_eq!(expand("${id}: ${title}", lookup), "2: a <b> ${id}");
    }

    #[test]
    fn unknown_variables_stay() {
        assert_eq!(expand("${x} ${ ${id} ${", lookup), "${x} ${ 2 ${");
    }

    #[test]
    fn markup_escapes_values_only() {
        assert_eq!(
            expand_markup("<b>${title}</b>", lookup),
            "<b>a &lt;b&gt; ${id}</b>"
        );
    }
}

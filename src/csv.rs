/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The comma-separated values that hold custom links and triggers.

/// Quotes a value where needed, like Tilix does.
fn escape(value: &str) -> String {
    if value.contains(['"', ',', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

pub fn join(values: &[String]) -> String {
    let values: Vec<String> = values.iter().map(|v| escape(v)).collect();
    values.join(",")
}

pub fn split(line: &str) -> Vec<String> {
    let mut values = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let value = values.last_mut().expect("starts with one value");
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                value.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if value.is_empty() => quoted = true,
            ',' if !quoted => values.push(String::new()),
            _ => value.push(c),
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases from Tilix's own test.
    #[test]
    fn escapes_like_tilix() {
        assert_eq!(escape("test"), "test");
        assert_eq!(escape("gedit \"test\""), "\"gedit \"\"test\"\"\"");
        assert_eq!(escape("test,this is"), "\"test,this is\"");
    }

    #[test]
    fn round_trip() {
        let values = ["a,\"b\"\n", "", "\"", "x y", "true"].map(str::to_owned);
        assert_eq!(split(&join(&values)), values);
    }

    #[test]
    fn plain_values() {
        assert_eq!(split("(\\d+),xdg-open $1,false").len(), 3);
        assert_eq!(split("a,,"), ["a", "", ""]);
    }
}

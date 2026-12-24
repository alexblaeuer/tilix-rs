/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The patterns that find links in a terminal, as in Tilix, which has them from
//! GNOME Terminal's `terminal-regex.h`.
//!
//! Repeated fragments use `(?(DEFINE)(?<NAME>(...)))` and `(?&NAME)`, which keeps
//! the compiled pattern small.

/// Compile flags of PCRE2, which the vte4 crate does not name.
pub const PCRE2_CASELESS: u32 = 0x0000_0008;
pub const PCRE2_MULTILINE: u32 = 0x0000_0400;
const PCRE2_UTF: u32 = 0x0008_0000;
const PCRE2_NO_UTF_CHECK: u32 = 0x4000_0000;
/// What VTE wants for every pattern.
pub const PCRE2_BASE: u32 = PCRE2_UTF | PCRE2_NO_UTF_CHECK | PCRE2_MULTILINE;

const SCHEME: &str = "(?ix: news | telnet | nntp | https? | ftps? | sftp | webcal )";

const USER_CHARS: &str = "-+.[:alnum:]";
const PASS_CHARS: &str = r##"[-[:alnum:]\Q,?;.:/!%$^*&~"#'\E]"##;

/// Number between 0 and 255. The lookahead avoids finding "25" in "256".
const S4_DEF: &str = "(?(DEFINE)(?<S4>(?x: (?: [0-9] | [1-9][0-9] | 1[0-9]{2} | 2[0-4][0-9] | 25[0-5] ) (?! [0-9] ) )))";
const IPV4_DEF: &str = r"(?(DEFINE)(?<IPV4>(?x: (?: (?&S4) \. ){3} (?&S4) )))";

/// S6: a segment, CS6: colon and segment, S6C: segment and colon.
const S6_DEF: &str = "(?(DEFINE)(?<S6>[[:xdigit:]]{1,4})(?<CS6>:(?&S6))(?<S6C>(?&S6):))";
/// The places where `::` can be: nowhere, at the start, inside, at the end, alone.
const IPV6_FULL: &str = "(?x: (?&S6C){7} (?&S6) )";
const IPV6_LEFT: &str = "(?x: : (?&CS6){1,7} )";
const IPV6_MID: &str = "(?x: (?! (?: [[:xdigit:]]*: ){8} ) (?&S6C){1,6} (?&CS6){1,6} )";
const IPV6_RIGHT: &str = "(?x: (?&S6C){1,7} : )";
const IPV6_NULL: &str = "(?x: :: )";
/// The same with an IPv4 address at the end, which is not part of these.
const IPV6V4_FULL: &str = "(?x: (?&S6C){6} )";
const IPV6V4_LEFT: &str = "(?x: :: (?&S6C){0,5} )";
const IPV6V4_MID: &str = "(?x: (?! (?: [[:xdigit:]]*: ){7} ) (?&S6C){1,4} (?&CS6){1,4} ) :";
const IPV6V4_RIGHT: &str = "(?x: (?&S6C){1,5} : )";

/// A letter, digit or dash, or any visible character outside of ASCII.
const HOST_CHARS: &str = "(?x: [-[:alnum:]] | (?! [[:ascii:]] ) [[:graph:]] )";

/// Port number, with a lookahead that avoids finding "6789" in "67890".
const N_1_65535: &str = "(?x: (?: [1-9][0-9]{0,3} | [1-5][0-9]{4} | 6[0-4][0-9]{3} | 65[0-4][0-9]{2} | 655[0-2][0-9] | 6553[0-5] ) (?! [0-9] ) )";

const PATH_CHARS: &str = r"[-[:alnum:]\Q_$.+!*,:;@&=?/~#|%\E]";
/// Characters a link does not end with.
const PATH_NOT_LAST: &str = r"[\Q.!,?\E]";

fn user() -> String {
    format!("[{USER_CHARS}]+")
}

/// Optional password with its colon.
fn pass() -> String {
    format!("(?x: :{PASS_CHARS}* )?")
}

/// Optional user, perhaps with a password, up to the at sign.
fn user_pass() -> String {
    format!("(?:{}{}@)?", user(), pass())
}

fn with_defs(pattern: &str) -> String {
    let ipv6 = format!(
        "(?(DEFINE)(?<IPV6>(?x: (?: {IPV6_NULL} | {IPV6_LEFT} | {IPV6_MID} | {IPV6_RIGHT} | {IPV6_FULL} \
         | (?: {IPV6V4_FULL} | {IPV6V4_LEFT} | {IPV6V4_MID} | {IPV6V4_RIGHT} ) (?&IPV4) ) (?! [.:[:xdigit:]] ) )))"
    );
    [S4_DEF, IPV4_DEF, S6_DEF, &ipv6, pattern].concat()
}

/// At least one component. The last one is not only digits.
fn hostname1() -> String {
    format!(r"(?x: (?: {HOST_CHARS}+ \. )* {HOST_CHARS}* (?! [0-9] ) {HOST_CHARS}+ )")
}

/// At least two components.
fn hostname2() -> String {
    format!(r"(?x: (?: {HOST_CHARS}+ \.)+ {} )", hostname1())
}

fn url_host() -> String {
    format!(r"(?x: {} | (?&IPV4) | \[ (?&IPV6) \] )", hostname1())
}

/// One component would be valid too, but shell prompts look like that.
fn email_host() -> String {
    format!(r"(?x: {} | \[ (?: (?&IPV4) | (?&IPV6) ) \] )", hostname2())
}

/// Optional port with its colon.
fn port() -> String {
    format!(r"(?x: \:{N_1_65535} )?")
}

fn url_path() -> String {
    format!("(?x: /{PATH_CHARS}* (?<! {PATH_NOT_LAST} ) )?")
}

pub fn url_as_is() -> String {
    let rest = [user_pass(), url_host(), port(), url_path()].concat();
    with_defs(&format!("{SCHEME}://{rest}"))
}

pub fn url_file() -> String {
    with_defs(&format!(
        "(?ix: file:/ (?: / (?: {} )? / )? (?! / ) )(?x: {PATH_CHARS}+ (?<! {PATH_NOT_LAST} ) )?",
        hostname1()
    ))
}

/// Without a scheme, but starting with www or ftp.
pub fn url_http() -> String {
    let rest = [hostname1(), port(), url_path()].concat();
    with_defs(&format!("(?<!(?:{HOST_CHARS}|[.]))(?=(?i:www|ftp)){rest}"))
}

pub fn url_voip() -> String {
    let rest = [user_pass(), url_host(), port()].concat();
    with_defs(&format!(
        "(?i:h323:|sips?:){rest}(?x: [;?]{PATH_CHARS}* (?<! {PATH_NOT_LAST} ) )?"
    ))
}

pub fn email() -> String {
    with_defs(&format!("(?i:mailto:)?{}@{}", user(), email_host()))
}

pub const NEWS_MAN: &str = r##"(?i:news:|man:|info:)[-[:alnum:]\Q^_{|}~!"#$%&'()*+,./;:=?`\E]+"##;

#[cfg(test)]
mod tests {
    use glib::{Regex, RegexCompileFlags, RegexMatchFlags};

    use super::*;

    /// Stands for the whole text in the tables below.
    const ENTIRE: Option<&str> = Some("ENTIRE");

    type Rows = [(&'static str, Option<&'static str>)];

    fn check_with(pattern: &str, flags: RegexCompileFlags, rows: &Rows) {
        let regex = Regex::new(pattern, flags, RegexMatchFlags::DEFAULT);
        let regex = regex.unwrap().unwrap();
        for (text, expected) in rows {
            let text = glib::GString::from(*text);
            let found = regex.match_(text.as_gstr(), RegexMatchFlags::DEFAULT);
            // More than one group would mean that a definition matched by itself.
            let found = found.ok().filter(|m| m.matches() && m.match_count() == 1);
            let found = found.and_then(|m| m.fetch(0));
            let expected = if *expected == ENTIRE {
                Some(text.as_str())
            } else {
                *expected
            };
            assert_eq!(found.as_deref(), expected, "in '{text}'");
        }
    }

    fn check(pattern: &str, rows: &Rows) {
        check_with(pattern, RegexCompileFlags::DEFAULT, rows);
    }

    fn check_anchored(pattern: &str, rows: &Rows) {
        check_with(pattern, RegexCompileFlags::ANCHORED, rows);
    }

    /// The table from Tilix.
    #[test]
    fn finds_what_tilix_finds() {
        check_anchored(SCHEME, &[("http", ENTIRE), ("HTTPS", ENTIRE)]);
        check_anchored(
            &user(),
            &[
                ("", None),
                ("dr.john-smith", ENTIRE),
                ("abc+def@ghi", Some("abc+def")),
            ],
        );
        check_anchored(
            &pass(),
            &[
                ("", ENTIRE),
                ("nocolon", Some("")),
                (":s3cr3T", ENTIRE),
                (":$?#@host", Some(":$?#")),
            ],
        );
        check_anchored(
            &hostname1(),
            &[
                ("example.com", ENTIRE),
                ("a-b.c-d", ENTIRE),
                ("a_b", Some("a")),
                ("déjà-vu.com", ENTIRE),
                ("➡.ws", ENTIRE),
                ("cömbining-áccents", ENTIRE),
                ("12", None),
                ("12.34", None),
                ("12.ab", ENTIRE),
            ],
        );
        check_anchored(
            &hostname2(),
            &[
                ("example.com", ENTIRE),
                ("example", None),
                ("12", None),
                ("12.34", None),
                ("12.ab", ENTIRE),
                ("ab.12", None),
            ],
        );
        check_anchored(
            &with_defs("(?&S4)"),
            &[
                ("0", ENTIRE),
                ("1", ENTIRE),
                ("9", ENTIRE),
                ("10", ENTIRE),
                ("99", ENTIRE),
                ("100", ENTIRE),
                ("200", ENTIRE),
                ("250", ENTIRE),
                ("255", ENTIRE),
                ("256", None),
                ("260", None),
                ("300", None),
                ("1000", None),
                ("", None),
                ("a1b", None),
            ],
        );
        check_anchored(
            &with_defs("(?&IPV4)"),
            &[
                ("11.22.33.44", ENTIRE),
                ("0.1.254.255", ENTIRE),
                ("75.150.225.300", None),
                ("1.2.3.4.5", Some("1.2.3.4")),
            ],
        );
        check_anchored(
            &with_defs("(?&IPV6)"),
            &[
                ("11:::22", None),
                ("11:22::33:44::55:66", None),
                ("dead::beef", ENTIRE),
                ("faded::bee", None),
                ("live::pork", None),
                ("::1", ENTIRE),
                ("11::22:33::44", None),
                ("11:22:::33", None),
                ("dead:beef::192.168.1.1", ENTIRE),
                ("192.168.1.1", None),
                ("11:22:33:44:55:66:77:87654", None),
                ("11:22::33:45678", None),
                ("11:22:33:44:55:66:192.168.1.12345", None),
                ("11:22:33:44:55:66:77", None),
                ("11:22:33:44:55:66:77:88", ENTIRE),
                ("11:22:33:44:55:66:77:88:99", None),
                ("::11:22:33:44:55:66:77", ENTIRE),
                ("::11:22:33:44:55:66:77:88", None),
                ("11:22:33::44:55:66:77", ENTIRE),
                ("11:22:33::44:55:66:77:88", None),
                ("11:22:33:44:55:66:77::", ENTIRE),
                ("11:22:33:44:55:66:77:88::", None),
                ("::", ENTIRE),
                ("11:22:33:44:55:192.168.1.1", None),
                ("11:22:33:44:55:66:192.168.1.1", ENTIRE),
                ("11:22:33:44:55:66:77:192.168.1.1", None),
                ("::11:22:33:44:55:192.168.1.1", ENTIRE),
                ("::11:22:33:44:55:66:192.168.1.1", None),
                ("11:22:33::44:55:192.168.1.1", ENTIRE),
                ("11:22:33::44:55:66:192.168.1.1", None),
                ("11:22:33:44:55::192.168.1.1", ENTIRE),
                ("11:22:33:44:55:66::192.168.1.1", None),
                ("::192.168.1.1", ENTIRE),
            ],
        );
        check_anchored(
            &with_defs(&url_host()),
            &[
                ("example", ENTIRE),
                ("example.com", ENTIRE),
                ("11.22.33.44", ENTIRE),
                ("[11.22.33.44]", None),
                ("dead::be:ef", Some("dead")),
                ("[dead::be:ef]", ENTIRE),
            ],
        );
        check_anchored(
            &with_defs(&email_host()),
            &[
                ("example", None),
                ("example.com", ENTIRE),
                ("11.22.33.44", None),
                ("[11.22.33.44]", ENTIRE),
                ("[11.22.33.456]", None),
                ("dead::be:ef", None),
                ("[dead::be:ef]", ENTIRE),
            ],
        );
        check_anchored(
            N_1_65535,
            &[
                ("0", None),
                ("1", ENTIRE),
                ("10", ENTIRE),
                ("100", ENTIRE),
                ("1000", ENTIRE),
                ("10000", ENTIRE),
                ("60000", ENTIRE),
                ("65000", ENTIRE),
                ("65500", ENTIRE),
                ("65530", ENTIRE),
                ("65535", ENTIRE),
                ("65536", None),
                ("65540", None),
                ("65600", None),
                ("66000", None),
                ("70000", None),
                ("100000", None),
                ("", None),
                ("a1b", None),
            ],
        );
        check_anchored(
            &port(),
            &[
                ("", ENTIRE),
                (":1", ENTIRE),
                (":65535", ENTIRE),
                (":65536", Some("")),
            ],
        );
        check_anchored(
            &url_path(),
            &[("/ab/cd", ENTIRE), ("/ab/cd.html.", Some("/ab/cd.html"))],
        );
        check(
            &url_as_is(),
            &[
                ("There's no URL here http:/foo", None),
                (
                    "Visit http://example.com for details",
                    Some("http://example.com"),
                ),
                (
                    "Trailing dot http://foo/bar.html.",
                    Some("http://foo/bar.html"),
                ),
                (
                    "Trailing ellipsis http://foo/bar.html...",
                    Some("http://foo/bar.html"),
                ),
                ("See <http://foo/bar>", Some("http://foo/bar")),
                (
                    "<http://foo.bar/asdf.qwer.html>",
                    Some("http://foo.bar/asdf.qwer.html"),
                ),
                ("Go to http://192.168.1.1.", Some("http://192.168.1.1")),
                (
                    "If not, see <http://www.gnu.org/licenses/>.",
                    Some("http://www.gnu.org/licenses/"),
                ),
                ("<a href=\"http://foo/bar\">foo</a>", Some("http://foo/bar")),
                ("<a href='http://foo/bar'>foo</a>", Some("http://foo/bar")),
                ("<url>http://foo/bar</url>", Some("http://foo/bar")),
                ("http://", None),
                ("http://a", ENTIRE),
                ("http://aa.", Some("http://aa")),
                ("http://aa.b", ENTIRE),
                ("http://aa.bb", ENTIRE),
                ("http://aa.bb/c", ENTIRE),
                ("http://aa.bb/cc", ENTIRE),
                ("http://aa.bb/cc/", ENTIRE),
                ("HtTp://déjà-vu.com:10000/déjà/vu", ENTIRE),
                ("HTTP://joe:sEcReT@➡.ws:1080", ENTIRE),
                ("https://cömbining-áccents", ENTIRE),
                ("http://111.222.33.44", ENTIRE),
                ("http://111.222.33.44/", ENTIRE),
                ("http://111.222.33.44/foo", ENTIRE),
                ("http://1.2.3.4:5555/xyz", ENTIRE),
                ("https://[dead::beef]:12345/ipv6", ENTIRE),
                ("https://[dead::beef:11.22.33.44]", ENTIRE),
                ("http://1.2.3.4:", Some("http://1.2.3.4")),
                ("https://dead::beef/no-brackets-ipv6", Some("https://dead")),
                ("http://111.222.333.444/", None),
                ("http://1.2.3.4:70000", Some("http://1.2.3.4")),
                ("http://[dead::beef:111.222.333.444]", None),
                ("http://joe@example.com", ENTIRE),
                ("http://user.name:sec.ret@host.name", ENTIRE),
                ("http://joe:secret@[::1]", ENTIRE),
                ("http://dudewithnopassword:@example.com", ENTIRE),
                ("http://safeguy:!#$%^&*@host", ENTIRE),
                (
                    "http://invalidusername!@host",
                    Some("http://invalidusername"),
                ),
                ("http://ab.cd/ef?g=h&i=j|k=l#m=n:o=p", ENTIRE),
                ("http:///foo", None),
            ],
        );
        check(
            &url_http(),
            &[
                ("www.foo.bar/baz", ENTIRE),
                ("WWW3.foo.bar/baz", ENTIRE),
                ("FTP.FOO.BAR/BAZ", ENTIRE),
                ("ftpxy.foo.bar/baz", ENTIRE),
                ("foo.bar/baz", None),
                ("abc.www.foo.bar/baz", None),
                ("uvwww.foo.bar/baz", None),
                ("xftp.foo.bar/baz", None),
            ],
        );
        check(
            &url_file(),
            &[
                ("file:", None),
                ("file:/", ENTIRE),
                ("file://", None),
                ("file:///", ENTIRE),
                ("file:////", None),
                ("file:etc/passwd", None),
                ("File:/etc/passwd", ENTIRE),
                ("FILE:///etc/passwd", ENTIRE),
                ("file:////etc/passwd", None),
                ("file://host.name", None),
                ("file://host.name/", ENTIRE),
                ("file://host.name/etc", ENTIRE),
                ("See file:/.", Some("file:/")),
                ("See file:///.", Some("file:///")),
                ("See file:/lost+found.", Some("file:/lost+found")),
                ("See file:///lost+found.", Some("file:///lost+found")),
            ],
        );
        check(
            &email(),
            &[
                ("Write to foo@bar.com.", Some("foo@bar.com")),
                ("Write to <foo@bar.com>", Some("foo@bar.com")),
                ("Write to mailto:foo@bar.com.", Some("mailto:foo@bar.com")),
                ("Write to MAILTO:FOO@BAR.COM.", Some("MAILTO:FOO@BAR.COM")),
                ("Write to foo@[1.2.3.4]", Some("foo@[1.2.3.4]")),
                ("Write to foo@[1.2.3.456]", None),
                ("Write to foo@[1::2345]", Some("foo@[1::2345]")),
                ("Write to foo@[dead::beef]", Some("foo@[dead::beef]")),
                ("Write to foo@1.2.3.4", None),
                ("Write to foo@1.2.3.456", None),
                ("Write to foo@1::2345", None),
                ("Write to foo@dead::beef", None),
                ("<baz email=\"foo@bar.com\"/>", Some("foo@bar.com")),
                ("<baz email='foo@bar.com'/>", Some("foo@bar.com")),
                ("<email>foo@bar.com</email>", Some("foo@bar.com")),
            ],
        );
        check(
            &url_voip(),
            &[
                ("sip:alice@atlanta.com;maddr=239.255.255.1;ttl=15", ENTIRE),
                ("sip:alice@atlanta.com", ENTIRE),
                ("sip:alice:secretword@atlanta.com;transport=tcp", ENTIRE),
                (
                    "sips:alice@atlanta.com?subject=project%20x&priority=urgent",
                    ENTIRE,
                ),
                ("sip:+1-212-555-1212:1234@gateway.com;user=phone", ENTIRE),
                ("sips:1212@gateway.com", ENTIRE),
                ("sip:alice@192.0.2.4", ENTIRE),
                (
                    "sip:atlanta.com;method=REGISTER?to=alice%40atlanta.com",
                    ENTIRE,
                ),
                ("SIP:alice;day=tuesday@atlanta.com", ENTIRE),
                ("Dial sip:alice@192.0.2.4.", Some("sip:alice@192.0.2.4")),
            ],
        );
    }

    #[test]
    fn news_and_manuals() {
        check(
            NEWS_MAN,
            &[
                ("see man:ls(1) for", Some("man:ls(1)")),
                ("no manual", None),
            ],
        );
    }

    /// Longer than what older libraries could match.
    #[test]
    fn long_links() {
        let link = format!("http://www.example.com/{}", "1234567890".repeat(110));
        let link: &'static str = link.leak();
        check(&url_as_is(), &[(link, ENTIRE)]);
    }
}

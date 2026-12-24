# Port of Tilix (D/GTK 3) to Rust/GTK 4
- Original source is in reference/. Read-only. Read the matching D file before porting.
- Stack: gtk4 and vte4 crates. No GTK 3. No unsafe without a comment explaining why.
- Use our own app ID and GSettings schema ID, so it installs beside Tilix.
- Keep Tilix's session JSON and color scheme formats compatible.
- Keep MPL-2.0 headers on ported files.
- Track every feature in PARITY.md: done / partial / dropped, with the reason.
- Before each commit: cargo fmt, cargo clippy -- -D warnings, cargo test.
- Never claim UI behavior works unless it was run. List what I must check by hand.

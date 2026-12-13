//! `SHA256SUMS` files: one `<hex>  <file>` line per release file.

/// The SHA-256 (lower-case hex) listed for `file`, if exactly one line names it.
pub fn find(sums: &str, file: &str) -> Option<String> {
    let mut found = None;
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let (Some(hash), Some(name)) = (fields.next(), fields.next()) else {
            continue;
        };
        // `sha256sum -b` marks binary files with a leading `*`.
        let name = name.strip_prefix('*').unwrap_or(name);
        if name != file {
            continue;
        }
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        if found.is_some() {
            return None;
        }
        found = Some(hash.to_ascii_lowercase());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn finds_the_named_file() {
        let sums = format!(
            "{A}  TruongCam.ipa\n{}  TruongCam.dSYM.zip\n",
            "f".repeat(64)
        );
        assert_eq!(find(&sums, "TruongCam.ipa").as_deref(), Some(A));
        assert_eq!(find(&format!("{A} *x.zip"), "x.zip").as_deref(), Some(A));
        assert_eq!(find(&sums, "Other.ipa"), None);
    }

    #[test]
    fn rejects_bad_or_repeated_lines() {
        assert_eq!(find("abc  x.zip", "x.zip"), None);
        assert_eq!(find(&format!("{A}  x.zip\n{A}  x.zip"), "x.zip"), None);
    }
}

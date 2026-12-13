//! Version numbers: `1.0.27`, `v0.1.124` and `build-56` all compare as numbers, part by part.
use std::cmp::Ordering;

/// The numeric parts of a version, ignoring a leading `v` and anything after `-` or `+`.
pub fn parts(version: &str) -> Option<Vec<u64>> {
    let core = version.trim();
    let core = core.strip_prefix(['v', 'V']).unwrap_or(core);
    let core = core.split(['-', '+']).next().unwrap_or_default();
    if core.is_empty() {
        return None;
    }
    core.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// `Greater` when `a` is newer than `b`. Missing parts count as zero, so `1.2` equals `1.2.0`.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    let (a, b) = (parts(a)?, parts(b)?);
    let len = a.len().max(b.len());
    for i in 0..len {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        match x.cmp(&y) {
            Ordering::Equal => {}
            other => return Some(other),
        }
    }
    Some(Ordering::Equal)
}

/// True when `latest` is newer than `installed`. An unreadable number is never "newer", so a
/// strange tag can't make the launcher reinstall an app over and over.
pub fn is_newer(latest: &str, installed: &str) -> bool {
    compare(latest, installed) == Some(Ordering::Greater)
}

/// The number in a `build-N` tag.
pub fn build_number(tag: &str) -> Option<u64> {
    tag.strip_prefix("build-")?.parse().ok()
}

/// A tag is used in download addresses, so only plain characters are accepted.
pub fn is_safe_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        && !tag.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_by_number() {
        assert!(is_newer("0.1.124", "0.1.99"));
        assert!(is_newer("v1.0.51", "1.0.36"));
        assert!(!is_newer("1.0.36", "1.0.36"));
        assert!(!is_newer("1.2", "1.2.0"));
        assert!(is_newer("2.0.0", "1.99.99"));
        assert!(!is_newer("garbage", "1.0.0"));
        assert!(!is_newer("1.0.0", "garbage"));
        assert!(is_newer("1.0.1-beta", "1.0.0"));
    }

    #[test]
    fn reads_build_tags() {
        assert_eq!(build_number("build-56"), Some(56));
        assert_eq!(build_number("model-assets-v1"), None);
        assert_eq!(build_number("build-"), None);
    }

    #[test]
    fn tags_are_plain() {
        assert!(is_safe_tag("v0.1.124"));
        assert!(is_safe_tag("build-8"));
        assert!(!is_safe_tag("../x"));
        assert!(!is_safe_tag("a/b"));
        assert!(!is_safe_tag(""));
        assert!(!is_safe_tag("a%2f"));
    }
}

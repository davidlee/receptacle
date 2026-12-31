//! The names the store keeps for itself inside `.receptacle/`, and the rule for a
//! basename anything else may use (§4.1).
//!
//! Every reserved name is declared here once. Nothing here touches the disk.

/// The permanent lock inode: created once, never replaced, renamed or unlinked.
pub const LOCK_BASENAME: &str = "lock";

/// The committed index, the only entry that explains an entity file.
pub const INDEX_BASENAME: &str = "index.json";

/// A journal state's manifest, named inside the state directory.
pub const MANIFEST_BASENAME: &str = "manifest.json";

/// The three journal states; the state is the directory name (DEC-003).
pub const JOURNAL_STATES: [&str; 3] = ["journal.prepare", "journal.commit", "journal.done"];

/// The store's own files, each with why no entity file may take its name.
const STORE_FILES: [(&str, &str); 3] = [
    (LOCK_BASENAME, "the store's lock is a reserved name"),
    (INDEX_BASENAME, "the store index is a reserved name"),
    (MANIFEST_BASENAME, "a journal manifest is a reserved name"),
];

/// The suffix of every temporary the protocol writes.
const TEMPORARY_SUFFIX: &str = ".tmp";

/// The names of the store's own files.
pub fn store_files() -> impl Iterator<Item = &'static str> {
    STORE_FILES.into_iter().map(|(name, _)| name)
}

/// Why `basename` cannot name an entity file inside `.receptacle/`, if it cannot.
///
/// A safe basename is a single path component, not `.` or `..`, not one of the
/// store's own names, and not in the temporary namespace. That namespace is
/// reserved whole, and so is wider than [`is_protocol_temporary`].
pub fn unsafe_basename(basename: &str) -> Option<&'static str> {
    if basename.is_empty() {
        return Some("a basename cannot be empty");
    }
    if basename.contains(['/', '\\']) {
        return Some("a basename cannot hold a path separator");
    }
    if basename == "." || basename == ".." {
        return Some("a basename cannot be `.` or `..`");
    }
    if let Some((_, reason)) = STORE_FILES.iter().find(|(name, _)| *name == basename) {
        return Some(reason);
    }
    if JOURNAL_STATES.contains(&basename) {
        return Some("a journal state is a reserved name");
    }
    if basename.ends_with(TEMPORARY_SUFFIX) {
        return Some("the protocol's temporary namespace is reserved");
    }

    None
}

/// The temporary name the protocol writes for `basename`: `<basename>.tmp`.
pub fn temporary_name(basename: &str) -> String {
    format!("{basename}{TEMPORARY_SUFFIX}")
}

/// Whether `name` is a temporary the protocol can have written: a single path
/// component ending in `.tmp` whose stem is not itself a temporary.
///
/// Recovery deletes exactly these, and never an arbitrary `*.tmp` file.
pub fn is_protocol_temporary(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(TEMPORARY_SUFFIX) else {
        return false;
    };

    !stem.is_empty()
        && stem != "."
        && stem != ".."
        && !stem.ends_with(TEMPORARY_SUFFIX)
        && !stem.contains(['/', '\\'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_temporary_namespace_is_narrow() {
        for name in [
            temporary_name("Ab3.json").as_str(),
            "index.json.tmp",
            "manifest.json.tmp",
        ] {
            assert!(is_protocol_temporary(name), "{name} is protocol-owned");
        }

        for name in [
            ".tmp",
            "..tmp",
            "a/b.tmp",
            "Ab3.json",
            "Ab3.json.tmp.tmp",
            "",
        ] {
            assert!(!is_protocol_temporary(name), "{name} is not protocol-owned");
        }
    }

    #[test]
    fn the_ordinary_uid_shape_is_a_safe_basename() {
        for basename in ["Ab3xK.json", "a.json", "_we-ird.json"] {
            assert_eq!(unsafe_basename(basename), None, "{basename}");
        }
    }
}

//! Identity of a repo folder, shared by window labels and tmux session names.

/// FNV-1a: stable across builds, unlike `DefaultHasher`.
pub fn path_hash(path: &str) -> u64 {
    path.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn canonical(path: &str) -> String {
    std::fs::canonicalize(path.trim())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.trim().to_string())
}

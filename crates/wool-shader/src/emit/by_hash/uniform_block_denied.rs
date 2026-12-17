// The entries of `by_hash::UNIFORM_BLOCK_DENIED`: data only, read by the code there (which
// says what an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
&[
    // ps_srgb_write: measured slower with a uniform block on an RTX 4080 SUPER, 0.757 ms a
    // frame without it and 0.826 ms with it (same scene, alternating runs), where every
    // other heavy pixel program measured was faster. Its block would be one dword: it samples
    // one texture (table 0, entry 1) and reads nothing else of its tables. Without the block
    // that is one user-data dword (a root constant) and one read of its list; with it, one
    // read of a constant buffer in the list's upload memory, with the root constants gone.
    // Why that is slower on the card was not found.
    0xf9bf_13c6_c099_ccec,
]

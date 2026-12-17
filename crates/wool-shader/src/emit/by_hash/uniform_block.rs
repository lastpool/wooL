// The entries of `by_hash::UNIFORM_BLOCK`: data only, read by the code there (which says what
// an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
&[
    // PS_CompositeNMB: one full-screen draw a frame, the heaviest pixel program on the card
    // (0.86 ms of a 25 ms frame at 1080p internal). Without the block every pixel makes 34
    // reads of its lists and 4 of the table of shifts for 27 places of its two tables, and
    // 57 rows of raw loads from three constant views (table 1, entries 40 to 42; its reads
    // there end at bytes 64, 72 and 1352, far below the 64 KiB a root constant view shows).
    // Every place is fixed in its code: no descriptor is picked by an index it computes.
    0x6318_f669_e4f1_7d65,
]

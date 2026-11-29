//! Where the reader's clock stands — the one C ABI call behind every "today".
//!
//! The shells send UTC instants, and the core dates each on the reader's own
//! calendar day (`plumbline_core::civil`). For that it has to be told the
//! reader's offset from UTC; this is how.

/// Set the reader's offset from UTC, in minutes EAST of it (−360 for UTC−6;
/// JavaScript's `-new Date().getTimezoneOffset()`). Process-wide, not per
/// engine: every engine in the process serves the one reader. Call it at boot,
/// before the first read, and again whenever the offset changes — a daylight
/// saving switch moves it while the app is open. Until it is called the offset
/// is zero and every day is the UTC day. Values beyond ±14 hours are clamped.
#[no_mangle]
pub extern "C" fn plumbline_set_utc_offset_minutes(minutes: i32) {
    plumbline_core::civil::set_utc_offset_minutes(minutes);
}

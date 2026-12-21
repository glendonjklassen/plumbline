#[no_mangle]
pub extern "C" fn plumbline_set_utc_offset_minutes(minutes: i32) {
    plumbline_core::civil::set_utc_offset_minutes(minutes);
}

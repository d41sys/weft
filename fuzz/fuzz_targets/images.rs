#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_core::Picture;

fuzz_target!(|data: &[u8]| {
    let _ = Picture::validate_bytes(data);
});

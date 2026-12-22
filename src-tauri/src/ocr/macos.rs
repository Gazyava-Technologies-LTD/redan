use super::*;
use std::ffi::{c_char, CStr};
extern "C" {
    fn recognize_rgba(bytes: *const u8, w: i32, h: i32) -> *mut c_char;
    fn release_result(ptr: *mut c_char);
}
impl OcrProvider for Local {
    fn recognize(&self, image: &RgbaImage) -> Result<Vec<OcrLine>, String> {
        // Swift copies the pixels synchronously and returns a strdup-owned JSON buffer.
        unsafe {
            let ptr = recognize_rgba(image.as_ptr(), image.width() as i32, image.height() as i32);
            if ptr.is_null() {
                return Err("Vision OCR failed".into());
            }
            let result = serde_json::from_slice(CStr::from_ptr(ptr).to_bytes());
            release_result(ptr);
            result.map_err(|_| "Invalid Vision output".into())
        }
    }
}

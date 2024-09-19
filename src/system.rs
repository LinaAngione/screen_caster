extern crate winapi;

use std::ffi::OsStr;
use std::iter::once;
use std::ptr::null_mut;
use std::os::windows::ffi::OsStrExt;
use egui::{pos2, Pos2};
use winapi::shared::windef::RECT;
use winapi::um::winuser::{FindWindowW, GetWindowRect};

// Utility function to convert &str to wide string
fn to_wstring(str: &str) -> Vec<u16> {
    OsStr::new(str).encode_wide().chain(once(0)).collect()
}

// Function to find the window by title and get its (top/left) position
pub fn get_window_position(window_title: &str) -> Option<Pos2> {
    unsafe {
        // Convert the window title to a wide string
        let wide_title = to_wstring(window_title);

        // Find the window by its title
        let hwnd = FindWindowW(null_mut(), wide_title.as_ptr());

        if hwnd.is_null() {
            println!("Window not found!");
            return None;
        }

        // Get the window's position (RECT)
        let mut rect: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            println!("Failed to get window rect!");
            return None;
        }

        Some(pos2(rect.left as f32, rect.top as f32))
    }
}
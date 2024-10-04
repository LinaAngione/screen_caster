#![allow(dead_code)]
pub mod capture {

    use egui::{pos2};
    use xcap::image::{RgbaImage};
    use xcap::{Window, XCapError};
    use xcap::Monitor;

    pub fn primary_monitor() -> Result<Monitor, XCapError>{
        match Monitor::all() {
            Ok(ms) => {
                for m in ms {
                    if m.is_primary() {
                        return Ok(m);
                    }
                }
                Err(XCapError::new("No primary monitor found"))
            }
            Err(e) => {
                Err(e)
            }
        }
    }

    pub fn capture(monitor: &Monitor) -> Result<RgbaImage, XCapError> {
        match monitor.capture_image() {
            Ok(img) => {
                Ok(img)
            }
            Err(e) => {
                println!("Failed to capture screenshot: {}", e);
                Err(e)
            }
        }
    }


    pub fn capture_window(window: &Window) -> Result<RgbaImage, XCapError> {
        match window.capture_image() {
            Ok(img) => {
                Ok(img)
            }
            Err(e) => {
                println!("Failed to capture screenshot of window {}: {}", window.title(), e);
                Err(e)
            }
        }
    }

    pub fn windows_list() -> Vec<String> {
        let windows = Window::all().unwrap().into_iter();
        let mut v = Vec::new();
        for w in windows {
            v.push(String::from(w.title()));
        }
        v
    }

    pub fn get_window(name: &str) -> Option<Window> {
        let list = Window::all();
        match list {
            Ok(list) => {
                list.into_iter().find(|w| {w.title() == name})
            }
            Err(e) => {
                eprintln!("{}", e);
                None
            }
        }
    }

    pub fn windows_pos() -> Option<egui::Pos2> {
        let windows = Window::all().unwrap().into_iter().nth(1);
        match windows {
            None => {
                None
            }
            Some(w) => {
                Some(pos2(w.x() as f32, w.y() as f32))
            }
        }


    }

    pub fn crop_rgba_image(img: &RgbaImage, x: u32, y: u32, width: u32, height: u32) -> RgbaImage {

        let mut cropped_img = RgbaImage::new(width, height);

        for j in 0..height {
            for i in 0..width {
                let orig_x = x + i;
                let orig_y = y + j;

                if orig_x < img.width() && orig_y < img.height() {
                    let pixel = img.get_pixel(orig_x, orig_y);
                    cropped_img.put_pixel(i, j, *pixel);
                }
            }
        }

        cropped_img
    }

}


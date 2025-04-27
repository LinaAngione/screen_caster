pub mod capture {
    use std::io::Cursor;
    use egui::{pos2, ColorImage};
    use image::{imageops, DynamicImage, ExtendedColorType, GenericImageView, ImageFormat, RgbImage, Rgba};
    use image::codecs::jpeg::JpegEncoder;
    use image::ImageFormat::Jpeg;
    use xcap::image::{RgbaImage};
    use xcap::{Window, XCapError};
    use xcap::Monitor;

    pub fn primary_monitor() -> Result<Monitor, XCapError> {
        match Monitor::all() {
            Ok(ms) => {
                for m in ms {
                    if m.is_primary()? {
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

    pub fn get_monitors() -> Vec<Monitor> {
        if let Ok(m) = Monitor::all() {
            m
        }
        else {
            Vec::new()
        }
    }

    fn remove_alpha(rgba_image: RgbaImage) -> RgbImage {
        assert_eq!(rgba_image.len() % 4, 0);
        let mut rgb_image = Vec::with_capacity(rgba_image.len() * 3 / 4);
        for (r,g,b,_a) in rgba_image.as_raw().chunks(4).map(|p|{(p[0], p[1], p[2], p[3])}) {
            rgb_image.push(r);
            rgb_image.push(g);
            rgb_image.push(b);
            //alpha is discarded
        }
        assert_eq!(rgba_image.len(), (rgba_image.height() * rgba_image.width() * 4) as usize);
        assert_eq!(rgb_image.len(), (rgba_image.height() * rgba_image.width() * 3) as usize);
        RgbImage::from_vec(rgba_image.width(), rgba_image.height(), rgb_image).unwrap()
    }

    pub fn capture(monitor: &Monitor) -> Result<RgbImage, XCapError> {
        match monitor.capture_image() {
            Ok(img) => {
                //conversion in rgb (we don't need alpha channel)
                Ok(remove_alpha(img))
            },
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
                println!("Failed to capture screenshot of window {:?}: {}", window.title(), e);
                Err(e)
            }
        }
    }

    pub fn windows_list() -> Vec<String> {
        let windows = Window::all().unwrap().into_iter();
        let mut v = Vec::new();
        for w in windows {
            v.push(w.title().unwrap());
        }
        v
    }

    pub fn get_window(name: &str) -> Option<Window> {
        let list = Window::all();
        match list {
            Ok(list) => {
                list.into_iter().find(|w| { w.title().unwrap() == name})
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
                Some(pos2(w.x().unwrap() as f32, w.y().unwrap() as f32))
            }
        }


    }

    pub fn crop_image(img: &RgbImage, x: u32, y: u32, width: u32, height: u32) -> RgbImage {

        let mut cropped_pixels = Vec::with_capacity((width * height) as usize);

        for j in 0..height {
            for i in 0..width {
                let orig_x = x + i;
                let orig_y = y + j;

                let pixel_index = (orig_y * img.width() + orig_x) as usize;
                let pixel_slice = img.pixels().nth(pixel_index).unwrap().0.as_slice();   //todo check if work correctly
                for p in pixel_slice {
                    cropped_pixels.push(*p);
                }
            }
        }

        RgbImage::from_raw(width, height, cropped_pixels).expect("Failed to crop image")
    }
    pub fn safe_crop_image(img: &RgbImage, x: u32, y: u32, w: u32, h: u32) -> RgbImage {
        let img_w = img.width();
        let img_h = img.height();

        let w = w.min(img_w.saturating_sub(x));
        let h = h.min(img_h.saturating_sub(y));

        imageops::crop_imm(img, x, y, w, h).to_image()
    }

    pub fn image_from_path(path: &str) -> Option<ColorImage>{
        if let Ok(image) = image::open(path) {
            let size = [image.width() as usize, image.height() as usize];
            let image_buffer = image.to_rgba8(); // Convert to RGBA8 format
            let pixels = image_buffer.as_flat_samples(); // Flatten the pixel data
            return Some(ColorImage::from_rgba_unmultiplied(size, pixels.as_slice()))
        }
        None
    }

    pub fn screenshot_monitors() -> Vec<ColorImage> {
        let mut screenshots = Vec::new();
        for m in get_monitors() {
            if let Ok(preview) = capture(&m) {
                screenshots.push(ColorImage::from_rgb(
                    [preview.width() as usize, preview.height() as usize], preview.as_raw()));
            }
        }
        screenshots
    }

     pub fn resize_rgba_image(image: &ColorImage, quality: f32) -> RgbaImage {
         let old_w = image.size[0];
         let old_h = image.size[1];
         let new_w = ((old_w as f32) * quality).round() as u32;
         let new_h = ((old_h as f32) * quality).round() as u32;
         let mut new_image = RgbaImage::new(new_w, new_h);
         for y in 0..new_h {
             for x in 0..new_w {
                 // Map the coordinate in the new image back to the original image using nearest neighbor.
                 let orig_x = (((x as f32) / quality).floor() as usize).min(old_w - 1);
                 let orig_y = (((y as f32) / quality).floor() as usize).min(old_h - 1);
                 let index = orig_y * old_w + orig_x;
                 let color32 = image.pixels[index];
                 let pixel = Rgba(color32.to_array());
                 new_image.put_pixel(x, y, pixel);
             }
         }
         new_image
     }

    pub fn as_color_image(img: RgbImage) -> ColorImage {
        let size = [img.width() as usize, img.height() as usize];
        ColorImage::from_rgb(size, img.as_flat_samples().as_slice())
    }

    pub fn compress_image(img: &RgbImage, quality: u8) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut cursor = Cursor::new(&mut buf);

        // Create a JPEG encoder with specified quality
        let mut encoder = JpegEncoder::new_with_quality(&mut cursor, quality);

        // Encode the image
        encoder.encode(
            img.as_raw(),
            img.width(),
            img.height(),
            ExtendedColorType::from(image::ColorType::Rgb8)
        ).expect("Failed to encode image");

        buf
    }

    pub fn decompress_image(jpeg_data: &[u8]) -> RgbImage {
        let cursor = Cursor::new(jpeg_data);
        let dynamic_img = image::load(cursor, Jpeg).expect("Failed to decode image");
        dynamic_img.into_rgb8()
    }


}


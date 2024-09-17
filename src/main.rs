mod filesystem;
mod capture;


use egui::ViewportInfo;
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame};
use std::path::Path;
use egui::{Image, TextureOptions, Vec2};
use egui::load::SizedTexture;
use image::GenericImageView;

fn main() -> Result<(), eframe::Error> {
    // Configure the native window options
    let options = eframe::NativeOptions::default();
    // Run the app
    eframe::run_native(
        "Screen Caster",    // Window title
        options,
        Box::new(|_cc| Ok(Box::new(MyApp::default()))),
    )
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
}

impl Default for MyApp {
    fn default() -> Self {
        Self { texture: None }
    }
}


impl App for MyApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
        // Load the image file once if the texture is not set
        if self.texture.is_none() {
            let image_path = Path::new("assets/no_signal.jpg");

            // Load the image using the `image` crate
            if let Ok(image) = image::open(image_path) {
                let size = [image.width() as usize, image.height() as usize];
                let image_buffer = image.to_rgba8(); // Convert to RGBA8 format
                let pixels = image_buffer.as_flat_samples(); // Flatten the pixel data

                // Create a ColorImage from the pixel data
                let color_image = ColorImage::from_rgba_unmultiplied(size, pixels.as_slice());

                // Upload the image as a texture to egui's context
                self.texture = Some(ctx.load_texture("image_texture", color_image, TextureOptions::LINEAR));
            }
        }

        egui::SidePanel::left("stream control")
            .show(ctx, |ui| {
                ui.heading("Stream control");
                ui.label("we will add here input to control the stream");
            });

        /*
        egui::CentralPanel::new(egui::Id::new("my_area"))
            .show(ctx, |ui| {
                ui.heading("screen capture");
                if let Some(texture) = &self.texture {
                    // Draw the image as a texture
                    ui.image(texture);
                } else {
                    ui.label("Failed to load image.");
                }
            });

         */


        // Display the image in the UI
        egui::CentralPanel::default().show(ctx, |ui| {
            let tex_size = (self.texture.as_ref().unwrap().size()[0] as f32,self.texture.as_ref().unwrap().size()[1] as f32);
            let monitor_size:(f32,f32) = (1920.0, 1080.0); /*TODO: dynamically get screen size*/
            let window_size = (ctx.input(|i: &egui::InputState| i.screen_rect()).width(),
                                        ctx.input(|i: &egui::InputState| i.screen_rect()).height());

            let monitor_size = ctx.input(|i: &egui::InputState| i.viewport().clone()).monitor_size.unwrap().clone();
            println!("{}", monitor_size);
            ui.add_sized(ui.available_size(), Image::from_texture(
                SizedTexture::new(self.texture.as_ref().unwrap().id(),
                                  Vec2::new(tex_size.0 * ctx.used_size().x / monitor_size.0,
                                            tex_size.1 / (monitor_size.1 - ctx.used_size().y) / monitor_size.1)))
                                  /*{
                if let Some(texture) = &self.texture {
                    // Draw the image as a texture
                    ui.image(texture);
                } else {
                    ui.label("Failed to load image.");
                }
            }*/)

        });

    }
}




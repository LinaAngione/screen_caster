mod filesystem;
mod capture;

use std::any::{Any, TypeId};
use crate::capture::capture::{capture, primary_monitor};
use std::collections::VecDeque;
use std::fmt::Debug;
use egui::{ViewportBuilder};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame, HardwareAcceleration, Theme};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use egui::{Image, TextureOptions, Vec2};
use egui::load::SizedTexture;
use image::{GenericImageView, RgbaImage};

const BUFF_SIZE : usize = 6;  // better if even
const FRAMERATE : usize = 60;
const FRAMEPERIOD: f64 = 1.0/(FRAMERATE as f64);
const WAIT_FRAME : Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);


fn main() -> Result<(), eframe::Error> {

    // Configure the native window options
    let vpb = ViewportBuilder{
        title: None,
        app_id: None,
        position: None,
        inner_size: None,
        min_inner_size: Some(Vec2::new(450.0, 200.0)),
        max_inner_size: None,
        clamp_size_to_monitor_size: Some(true),
        fullscreen: None,
        maximized: None,
        resizable: None,
        transparent: None,
        decorations: None,
        icon: None,
        active: None,
        visible: None,
        fullsize_content_view: None,
        title_shown: None,
        titlebar_buttons_shown: None,
        titlebar_shown: None,
        drag_and_drop: None,
        taskbar: None,
        close_button: None,
        minimize_button: None,
        maximize_button: None,
        window_level: None,
        mouse_passthrough: None,
        window_type: None,
    };
    let options = eframe::NativeOptions{
        viewport: vpb,
        vsync: false,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: HardwareAcceleration::Required,
        renderer: Default::default(),
        follow_system_theme: false,
        default_theme: Theme::Dark,
        run_and_return: false,
        event_loop_builder: None,
        window_builder: None,
        shader_version: None,
        centered: false,
        persist_window: false,
        persistence_path: None,
    };

    let arc = Arc::new(Mutex::new(VecDeque::new()));
    let arc_clone = arc.clone();
    let delay = Duration::from_micros(400);
    /* thread that capture the screen and saves it in a buffer*/
    thread::spawn(move ||{
        let mut wait_time = Duration::from_micros(0);
        loop {
            let frame;
            frame = match capture(primary_monitor().expect("no primary monitor found")) {
                Ok(frame) => { frame },
                Err(_) => {
                    eprint!("failed to capture frame");
                    continue;
                }
            };

            let mut buff = (*arc).lock().unwrap();

            //if buffer is full delete the oldest frame
            if buff.len() == BUFF_SIZE {
                buff.pop_front();
            }

            //change sleep time based on buffer size
            if buff.len() >= BUFF_SIZE / 2 {
                wait_time =  match wait_time.checked_add(delay) {
                    None => { wait_time }
                    Some(d) => { d }
                }
            }
            else {
                wait_time =  match wait_time.checked_sub(delay * 5) {
                    None => { Duration::from_micros(0) }
                    Some(d) => { d }
                }
            }
            buff.push_back(frame);
            //println!("thread is sleeping for {} microseconds \n buff_len: {}", wait_time.as_micros(), buff.len());
            drop(buff);
            thread::sleep(wait_time);
        }
    });

    // Run the app
    eframe::run_native(
        "Screen Caster",    // Window title
        options,
        Box::new(|_cc| Ok(Box::new(MyApp::new(arc_clone)))),
    )
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    image_buffer: Option<Arc<Mutex<VecDeque<RgbaImage>>>>,
    next_frame: Option<RgbaImage>,
    wait_frame: Duration,
    timer: Instant,

}

impl MyApp{
    fn new(buffer_arc: Arc<Mutex<VecDeque<RgbaImage>>>) -> Self {
        MyApp {
            texture: None,
            image_buffer: Some(buffer_arc),
            next_frame: None,
            wait_frame: WAIT_FRAME,
            timer: Instant::now(),
        }
    }
}

impl App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {

        //load default image
        if self.next_frame.is_none() && self.texture.is_none(){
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

        //every 1/FRAMERATE secs a new frame is taken from buffer and used as texture
        if self.timer.elapsed() >= self.wait_frame {
            //println!("{}  ||  {}", self.timer.elapsed().as_micros(), self.wait_frame.as_micros());
            let mut buff = self.image_buffer.as_ref().unwrap().lock().unwrap();
            let image = buff.pop_front();
            match image {
                None => { println!("no frame available") }
                Some(image) => {
                    let color_image = ColorImage::
                    from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image.to_vec());
                    self.texture = Some(ctx.load_texture("image_texture", color_image, TextureOptions::LINEAR));
                }
            }
            self.timer = Instant::now();
        }

        egui::SidePanel::left("stream control")
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("Stream control");
                ui.label("we will add here input to control the stream");
            });

        // Display the image in the UI
        egui::CentralPanel::default().show(ctx, |ui| {
            let tex_size = (self.texture.as_ref().unwrap().size()[0] as f32,self.texture.as_ref().unwrap().size()[1] as f32);
            let window_size = Vec2::new(ctx.input(|i: &egui::InputState| i.screen_rect()).width(),
                                              ctx.input(|i: &egui::InputState| i.screen_rect()).height());
            let monitor_size = ctx.input(|i: &egui::InputState| i.viewport().clone()).monitor_size.unwrap().clone();
            let resize_factor = (window_size[0] / monitor_size[0]).min(window_size[1] / monitor_size[1]) * 0.6;
            ui.add_sized(ui.available_size(), Image::from_texture(
                SizedTexture::new(self.texture.as_ref().unwrap().id(),
                                  (tex_size.0 * resize_factor,
                                        tex_size.1 * resize_factor))
            ))
        });


        ctx.viewport().
        //read request_repaint_after docs to understand the division by 2
        ctx.request_repaint_after(self.wait_frame / 2);
    }
}




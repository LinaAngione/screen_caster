mod filesystem;
mod capture;
mod system;

use crate::system::get_window_position;
use crate::capture::capture::{capture, primary_monitor, windows_list};
use std::collections::VecDeque;
use egui::{Color32, Rect, ViewportBuilder};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame, HardwareAcceleration, Theme};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use eframe::emath::Pos2;
use egui::{Image, TextureOptions, Vec2};
use egui::load::SizedTexture;
use image::{RgbaImage};

const BUFF_SIZE : usize = 4;  // better if even
const FRAMERATE : usize = 30;
const FRAMEPERIOD: f64 = 1.0/(FRAMERATE as f64);
const WAIT_FRAME : Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);
const WINDOW_NAME : &str = "Screen Caster";
const SIDE_PANEL_PERC_WIDTH: f32 = 0.25;

fn main() -> Result<(), eframe::Error> {

    // Configure the native window options
    let vpb = ViewportBuilder{
        title: Some(WINDOW_NAME.to_string()),
        app_id: Some("Window id".to_string()),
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
        active: Some(true),
        visible: Some(true),
        fullsize_content_view: None,
        title_shown: Some(true),
        titlebar_buttons_shown: None,
        titlebar_shown: None,
        drag_and_drop: Some(true),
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
        "Screen Caster App",    // Window title
        options,
        Box::new(|_cc| Ok(Box::new(MyApp::new(arc_clone)))),
    )
}

#[derive(PartialEq, Debug)]
enum Stream {
    None,
    Screen,
    Window,
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    image_buffer: Option<Arc<Mutex<VecDeque<RgbaImage>>>>,
    next_frame: Option<RgbaImage>,
    wait_frame: Duration,
    timer: Instant,
    stream: Stream,
}

const FRAME_DELAY_ON_WINDOW_MODIFICATION : usize = 60;
impl MyApp{
    fn new(buffer_arc: Arc<Mutex<VecDeque<RgbaImage>>>) -> Self {
        MyApp {
            texture: None,
            image_buffer: Some(buffer_arc),
            next_frame: None,
            wait_frame: WAIT_FRAME,
            timer: Instant::now(),
            stream: Stream::None,
        }
    }
}

impl App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {

        //let window_new_pos = get_window_position(WINDOW_NAME).unwrap_or_else(||{self.window_pos});

        //load default image
        if self.stream == Stream::None && self.texture == None {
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
        if self.timer.elapsed() >= self.wait_frame
            //&& !self.window_is_resizing(window_new_size)  // in this piece of code there are blocking operation so
            //&& !self.window_is_moving(window_new_pos)     // when we move or resize the window they cause some lag
            //&& self.frame_to_skip == 0                    // solution: skip when the window is moved or resized
            && self.stream == Stream::Screen
        {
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

        //update state of window
        //self.window_size = window_new_size;
        //self.window_pos = window_new_pos;
        //self.frame_to_skip = self.frame_to_skip.checked_sub(1).unwrap_or_else(||{ 0usize });

        let window_size = ctx.input(|i: &egui::InputState| i.screen_rect());

        if self.stream != Stream::Window {
            egui::SidePanel::left("STREAM CONTROL")
                .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                .resizable(false)
                .show(ctx, |ui| {
                    ui. add_space(5.0);
                    ui.heading("STREAM CONTROL");
                    ui. add_space(10.0);
                    if self.stream != Stream::Screen && ui.add(egui::Button::new("Stream screen")).clicked() {
                        self.stream = Stream::Screen;
                    }
                    else if self.stream == Stream::Screen && ui.add(egui::Button::new("Stop")).clicked() {
                        self.stream = Stream::None;
                    }
                    ui. add_space(10.0);
                    if self.stream != Stream::Window && ui.add(egui::Button::new("Stream window")).clicked() {
                        self.stream = Stream::Window;
                    }
                    else if self.stream == Stream::Window && ui.add(egui::Button::new("Stop")).clicked() {
                        self.stream = Stream::None;
                    }
                });
        }
        else {
            let windows_name = windows_list();
            egui::SidePanel::left("WINDOWS AVAILABLE")
                .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                .resizable(false)
                .show(ctx, |ui| {
                    ui. add_space(5.0);
                    ui.heading("AVAILABLE WINDOWS");
                    ui. add_space(10.0);
                    for n in windows_name {
                        if n.len() == 0 { continue }
                        ui.add(egui::Button::new(n));
                        ui.add_space(10.0);
                    }
                });
        }

        // Display the image in the UI
        egui::CentralPanel::default().show(ctx, |ui| {
            let tex_size = (self.texture.as_ref().unwrap().size()[0] as f32,self.texture.as_ref().unwrap().size()[1] as f32);
            let monitor_size = ctx.input(|i: &egui::InputState| i.viewport().clone()).monitor_size.unwrap().clone();
            let resize_factor = (window_size.width() / monitor_size[0]).min(window_size.height() / monitor_size[1]) * 0.6;
            ui.add_sized(ui.available_size(), Image::from_texture(
                SizedTexture::new(self.texture.as_ref().unwrap().id(),
                                  (tex_size.0 * resize_factor,
                                        tex_size.1 * resize_factor))
            ))
        });

        //read request_repaint_after docs to understand the division by 2
        ctx.request_repaint_after(self.wait_frame / 2);
    }
}





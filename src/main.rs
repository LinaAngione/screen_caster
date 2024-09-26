mod filesystem;
mod capture;
mod system;
mod double_buffer;

use std::ops::Deref;
use crate::capture::capture::{capture, capture_window, get_window, primary_monitor, windows_list};
use egui::{Color32, ViewportBuilder};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame, HardwareAcceleration, Theme};
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{Duration, Instant};
use egui::{Image, TextureOptions, Vec2};
use egui::load::SizedTexture;
use image::{RgbaImage};
use crate::double_buffer::DoubleBuffer;

const BUFF_SIZE : usize = 10;
const FRAMERATE : usize = 60;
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

    let state = Arc::new(RwLock::new(State::None));
    let state_cpy = state.clone();
    let buf = DoubleBuffer::new(BUFF_SIZE);
    let buf_cpy = buf.clone();

    /* thread that capture the screen and saves it in a buffer*/
    thread::spawn(move ||{

        loop {

            /*reading frame*/
            match state.read().unwrap().clone() {

                State::None => {
                },

                State::Screen => {

                    match primary_monitor() {
                        Ok(m) => {
                            match capture(m) {
                                Ok(image) => {buf.produce(image);}
                                Err(e) => { eprintln!("Cannot capture screen: {}", e); }
                            }
                        }
                        Err(e) => {
                            *(state.write().unwrap()) = State::None;
                            eprintln!("No primary monitor found: {}", e);
                            continue;
                        }
                    };
                }

                State::Window(name) => {
                    match get_window(name.as_str()) {
                        None => { eprintln!("Window not found"); }
                        Some(w) => {
                            match capture_window(w) {
                                Ok(image) => { buf.produce(image); }
                                Err(e) => { eprintln!("Cannot capture window: {}", e); }
                            }
                        }
                    }
                },

                State::ChooseWindow => {
                }

            };
        }
    });

    // Run the app
    eframe::run_native(
        "Screen Caster App",    // Window title
        options,
        Box::new(|_cc| Ok(Box::new(MyApp::new(buf_cpy, state_cpy)))),
    )
}

#[derive(PartialEq, Debug, Clone)]
enum State {
    None,
    ChooseWindow,
    Screen,
    Window(String),
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    image_buffer: DoubleBuffer<RgbaImage>,
    next_frame: Option<RgbaImage>,
    wait_frame: Duration,
    timer: Instant,
    stream: Arc<RwLock<State>>,
}

impl MyApp{
    fn new(buf: DoubleBuffer<RgbaImage>, state: Arc<RwLock<State>>) -> Self {
        MyApp {
            texture: None,
            image_buffer: buf,
            next_frame: None,
            wait_frame: WAIT_FRAME,
            timer: Instant::now(),
            stream: state,
        }
    }
}

//windopos
//let window_new_pos = get_window_position(WINDOW_NAME).unwrap_or_else(||{self.window_pos});

impl App for MyApp {

    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {

        let stream_state = self.stream.read().unwrap().clone();
        let window_size = ctx.input(|i: &egui::InputState| i.screen_rect());

        //load default image
        if stream_state == State::None && self.texture == None {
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
        if self.timer.elapsed() >= self.wait_frame &&
            stream_state != State::None &&
            stream_state != State::ChooseWindow
        {
            match self.image_buffer.consume() {
                None => {
                    //println!("no frame available")
                }
                Some(image) => {
                    let color_image = ColorImage::
                    from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image.to_vec());
                    self.texture = Some(ctx.load_texture("image_texture", color_image, TextureOptions::LINEAR));
                }
            }
            self.timer = Instant::now();
        }

        match stream_state {

            State::None => {
                egui::SidePanel::left("STREAM CONTROL")
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui. add_space(5.0);
                        ui.heading("STREAM CONTROL");
                        ui. add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                        if ui.add(egui::Button::new("Stream screen")).clicked() {
                            *(self.stream.write().unwrap()) = State::Screen;
                        }
                        ui. add_space(10.0);
                        if ui.add(egui::Button::new("Stream window")).clicked() {
                            *(self.stream.write().unwrap()) = State::ChooseWindow;
                        }
                    });
            }

            State::Screen => {
                egui::SidePanel::left("STREAMING PRIMARY MONITOR")
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui. add_space(5.0);
                        ui.heading("STREAMING PRIMARY MONITOR");
                        ui. add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::RED;
                        if ui.add(egui::Button::new("Stop")).clicked() {
                            *(self.stream.write().unwrap()) = State::None;
                        }
                    });
            }

            State::Window(ref n) => {
                egui::SidePanel::left(format!("STREAMING {}", n.to_uppercase()))
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui. add_space(5.0);
                        ui.heading(format!("STREAMING {}", n.to_uppercase()));
                        ui. add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::RED;
                        if ui.add(egui::Button::new("Stop")).clicked() {
                            *(self.stream.write().unwrap()) = State::None;
                        }
                    });
            }

            State::ChooseWindow => {
                let windows_name = windows_list();
                egui::SidePanel::left("CHOOSE WINDOW TO STREAM")
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui. add_space(5.0);
                        ui.heading("CHOOSE WINDOW TO STREAM");
                        ui. add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                        for n in windows_name {
                            if n.len() == 0 { continue }
                            if ui.add(egui::Button::new(n.clone())).clicked() {
                                *(self.stream.write().unwrap()) = State::Window(n);
                            };
                            ui.add_space(10.0);
                        }
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::RED;
                        if ui.add(egui::Button::new("Back")).clicked() {
                            *(self.stream.write().unwrap()) = State::None;
                        };
                    });
            }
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

        if stream_state != *self.stream.read().unwrap() {
            println!("resetting buffer");
            self.image_buffer.reset();
        }

        //read request_repaint_after docs to understand the division by 2
        ctx.request_repaint_after(self.wait_frame / 2);
    }
}





mod capture;

use crate::capture::capture::{capture, primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame, HardwareAcceleration};
use egui::load::SizedTexture;
use egui::{Color32, ViewportBuilder, Visuals};
use egui::{Image, TextureOptions, Vec2};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};
use std::{thread};
use std::time::{Duration, Instant};
use image::RgbaImage;
use xcap::Monitor;

const FRAME_TRANSFER_QNT: usize = 20;
const FRAMERATE: usize = 60;
const FRAMEPERIOD: f64 = 1.0 / (FRAMERATE as f64);
const WAIT_FRAME: Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);
const WINDOW_NAME: &str = "Screen Caster";
const SIDE_PANEL_PERC_WIDTH: f32 = 0.25;
const CHECK_STATE_DELAY: usize = FRAMERATE / 2;

fn main() -> Result<(), eframe::Error> {
    //configure the native window options
    let vpb = ViewportBuilder {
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
    let options = eframe::NativeOptions {
        viewport: vpb,
        vsync: false,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: HardwareAcceleration::Required,
        renderer: Default::default(),
        run_and_return: false,
        event_loop_builder: None,
        window_builder: None,
        shader_version: None,
        centered: false,
        persist_window: false,
        persistence_path: None,
        dithering: false,
    };

    //state of the application:
    // is it recording or not ?
    let state = Arc::new(RwLock::new(false));
    let state_cpy = state.clone();

    //buffer containing screenshots yet to be displayed
    let buf = Arc::new(Mutex::new(VecDeque::new()));
    let buf_cpy = buf.clone();

    //thread that capture the screen and saves it in buf
    thread::spawn(move || {

        let mut local_state = *state.read().unwrap();
        let mut count: usize = 0;

        let mut monitor: Option<Monitor> = None;
        let mut local_buf = VecDeque::new();
        let mut timer: Instant = Instant::now();

        loop {
            match local_state {
                // Recording paused
                false => {
                    if monitor.is_some() {
                        monitor = None;
                        thread::sleep(WAIT_FRAME);
                    }
                }
                // Recording screen
                true => {
                    if monitor.is_none() {
                        monitor = match primary_monitor() {
                            Ok(m) => {
                                Some(m)
                            }
                            Err(e) => {
                                local_state = false;
                                eprintln!("No primary monitor found: {}", e);
                                None
                            }
                        };
                        timer = Instant::now();
                    } else if timer.elapsed() >= WAIT_FRAME {
                        match capture(monitor.as_ref().unwrap()) {
                            Ok(image) => {
                                timer = Instant::now();
                                local_buf.push_back(image);
                            }
                            Err(e) => {
                                eprintln!("Cannot capture monitor: {}", e);
                            }
                        }
                    }

                    // Move frame from local buffer to multi-thread buffer
                    if local_buf.len() > FRAME_TRANSFER_QNT {
                        buf.lock().unwrap().append(&mut local_buf);
                    }
                }
            };

            count += 1;
            if count == CHECK_STATE_DELAY {
                count = 0;
                local_state = *state.read().unwrap();
            }
        }
    });

    // Run the app
    eframe::run_native(
        "Screen Caster App",    // Window title
        options,
        Box::new(|_cc| {
            Ok(Box::new(MyApp::new(buf_cpy, state_cpy)))
        }),
    )
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    image_buffer: Arc<Mutex<VecDeque<RgbaImage>>>,
    timer: Instant,
    streaming: Arc<RwLock<bool>>,
    local_vec: VecDeque<RgbaImage>,
}

impl MyApp {
    fn new(buf: Arc<Mutex<VecDeque<RgbaImage>>>, state: Arc<RwLock<bool>>) -> Self {
        MyApp {
            texture: None,
            image_buffer: buf,
            timer: Instant::now(),
            streaming: state,
            local_vec: VecDeque::new(),
        }
    }
}

impl App for MyApp {
    //application main loop
    // updated every WAIT_FRAME microseconds
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {

        ctx.set_visuals(Visuals::dark());

        //read once at the start to reduce blocking op
        let stream_state = self.streaming.read().unwrap().clone();

        //load default image
        if stream_state == false && self.texture == None {
            let image_path = Path::new("assets/no_signal.jpg");
            // load the image using the `image` crate
            if let Ok(image) = image::open(image_path) {
                let size = [image.width() as usize, image.height() as usize];
                let image_buffer = image.to_rgba8(); // Convert to RGBA8 format
                let pixels = image_buffer.as_flat_samples(); // Flatten the pixel data
                let color_image = ColorImage::from_rgba_unmultiplied(size, pixels.as_slice());
                self.texture = Some(ctx.load_texture("image_texture", color_image, TextureOptions::LINEAR));
            }
        }

        //every 1/FRAMERATE secs a new frame is taken from buffer and used as texture
        if stream_state != false
            && self.timer.elapsed() >= WAIT_FRAME
        {
            match self.local_vec.pop_front() {
                None => {
                    eprintln!("frame unavailable");
                    self.timer = Instant::now();
                }
                Some(image) => {
                    self.timer = Instant::now();
                    self.texture = Some(ctx.load_texture("image_texture",
                                                         ColorImage::from_rgba_premultiplied([image.width() as usize, image.height() as usize], image.as_raw()),
                                                         TextureOptions::default()));
                }
            }
        }

        //used for UI scaling operations
        let window_size = ctx.input(|i: &egui::InputState| i.screen_rect());

        match stream_state {
            false => {
                egui::SidePanel::left("STREAM CONTROL")
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.add_space(5.0);
                        ui.heading("STREAM CONTROL");
                        ui.add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                        if ui.add(egui::Button::new("Stream screen")).clicked() {
                            *(self.streaming.write().unwrap()) = true;
                        }
                    });

                if self.local_vec.is_empty() {
                    self.local_vec.clear();
                }
            }

            true => {
                egui::SidePanel::left("STREAMING PRIMARY MONITOR")
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.add_space(5.0);
                        ui.heading("STREAMING PRIMARY MONITOR");
                        ui.add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::RED;
                        if ui.add(egui::Button::new("Stop")).clicked() {
                            *(self.streaming.write().unwrap()) = false;
                        }
                    });
            }
        }

        // Display the image in the UI
        egui::CentralPanel::default().show(ctx, |ui| {
            let tex_size = (self.texture.as_ref().unwrap().size()[0] as f32, self.texture.as_ref().unwrap().size()[1] as f32);
            let monitor_size = ctx.input(|i: &egui::InputState| i.viewport().clone()).monitor_size.unwrap().clone();
            let resize_factor = (window_size.width() / monitor_size[0]).min(window_size.height() / monitor_size[1]) * 0.6;
            ui.add_sized(ui.available_size(), Image::from_texture(
                SizedTexture::new(self.texture.as_ref().unwrap().id(),
                                  (tex_size.0 * resize_factor,
                                   tex_size.1 * resize_factor))
            ))
        });


        //transfer frames from global buffer to the local one
        if self.local_vec.len() > 0 {
            match self.image_buffer.try_lock() {
                Ok(mut l) => {
                    self.local_vec.append(&mut l);
                }
                Err(_) => {}
            }
        }
        else {
            self.local_vec.append(&mut self.image_buffer.lock().unwrap());
        }


        ctx.request_repaint_after(WAIT_FRAME);
    }
}






/*
                State::Window(n) => {
                    match window {
                        None => {
                            thread::sleep(Duration::from_millis(100));
                            window = get_window(n.as_str());
                            thread::sleep(Duration::from_millis(100));
                        }
                        Some(ref w) => {
                            println!("{}", w.title());
                            match capture_window(w) {
                                Ok(image) => { buf.produce(image); }
                                Err(e) => { eprintln!("Cannot capture window: {}", e); }
                            }
                        }
                    }
                },

                State::ChooseWindow => {
                }

 */

/*
            State::Window(ref n) => {
                println!("entered in window state with {}", n);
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
                let windows_list = windows_list();
                egui::SidePanel::left("CHOOSE WINDOW TO STREAM")
                    .exact_width(window_size.width() * SIDE_PANEL_PERC_WIDTH)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui. add_space(5.0);
                        ui.heading("CHOOSE WINDOW TO STREAM");
                        ui. add_space(10.0);
                        let visual = ui.visuals_mut();
                        visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                        for w in windows_list {
                            if w.len() == 0 { continue }
                            if ui.add(egui::Button::new(w.clone())).clicked() {
                                *(self.stream.write().unwrap()) = State::Window(w.clone());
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

 */

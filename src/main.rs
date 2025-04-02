mod capture;
mod ui;
mod state_handler;
mod key_handler;
mod network;
mod quality;

use std::env;
use crate::capture::capture::{primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::emath::Pos2;
use eframe::{App, Frame, HardwareAcceleration};
use egui::Vec2;
use egui::{Key, Rect, ViewportBuilder, Visuals};
use std::time::{Duration, Instant};
use xcap::Monitor;

use crate::key_handler::key::KeyHandler;
use crate::state_handler::state::StateHandler;

const FRAMERATE: usize = 30;
const FRAMEPERIOD: f64 = 1.0 / (FRAMERATE as f64);
const WAIT_FRAME: Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);
const WINDOW_NAME: &str = "Ez Stream";

struct MouseDragHandler {
    start_pos: Pos2,
    end_pos: Pos2,
    pressed: bool,
}

impl Default for MouseDragHandler {
    fn default() -> Self {
        MouseDragHandler {
            start_pos: Pos2::default(),
            end_pos: Pos2::default(),
            pressed: false,
        }
    }
}

fn main() -> eframe::Result {

    //todo remove
    //env::set_var("RUST_BACKTRACE", "1");

    //configure the native window options
    let vpb = ViewportBuilder {
        title: Some("Ez Stream".into()),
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

    let app = MyApp::new(primary_monitor().unwrap());
    eframe::run_native("Screen Caster App", options, Box::new(|_cc| Ok(Box::new(app))))

}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    timer: Instant,
    monitor: Monitor,
    drag: MouseDragHandler,
    monitor_preview: Vec<ColorImage>,
    crop: Option<Rect>,
    keys: KeyHandler,
    changing_keys: Option<(String, Key)>,
    state_handler: StateHandler,
}

impl MyApp {
    fn new(monitor: Monitor) -> Self {
        let mut keys = KeyHandler::new();
        keys.add_key(Key::Space, "PAUSE".to_string(), false);
        keys.add_key(Key::H, "HIDE".to_string(), false);
        keys.add_key(Key::Escape, "TERMINATE".to_string(), false);
        keys.add_key(Key::F, "FULLSCREEN".to_string(), false);

        MyApp {
            texture: None,
            timer: Instant::now(),
            monitor,
            drag: MouseDragHandler::default(),
            monitor_preview: Vec::new(),
            crop: None,
            keys,
            changing_keys: None,
            state_handler: StateHandler::new(),
        }
    }
}


impl App for MyApp {

    //application main loop
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame){
        //set theme for the window
        ctx.set_visuals(Visuals::dark());

        //run current state routine
        let mut state_machine = std::mem::replace(&mut self.state_handler, /*dummy SH*/ StateHandler::new());
        state_machine.run(ctx, self);
        self.state_handler = state_machine;

        //call update every WAIT_FRAME s
        let t = self.timer.elapsed();
        ctx.request_repaint_after(WAIT_FRAME.saturating_sub(t));

    }
}

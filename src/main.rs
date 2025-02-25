mod capture;
mod ui;
mod state_machine;
mod key_handler;

use crate::capture::capture::{image_from_path, primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::emath::Pos2;
use eframe::{App, Frame, HardwareAcceleration};
use egui::Vec2;
use egui::{Key, Rect, ViewportBuilder, Visuals};
use std::env;
use std::sync::Arc;
use std::time::{Duration, Instant};
use xcap::Monitor;

use crate::key_handler::key::KeyHandler;
use crate::state_machine::state::StateMachine;
use tokio::net::TcpStream;
use tokio::sync::Mutex;

use local_ip_address::local_ip;

const FRAMERATE: usize = 60;
const FRAMEPERIOD: f64 = 1.0 / (FRAMERATE as f64);
const WAIT_FRAME: Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);
const WINDOW_NAME: &str = "Screen Caster";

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


    let args: Vec<String> = env::args().collect();
    let name =
    if args.len() !=  2 {
        "test"
    }
    else {
        let mode: u8 = args[1].parse().unwrap();
        println!("Mode: {}", mode);
        if mode ==  0 {
            "server"
        }
        else {
            "client"
        }
    };
    /////

    //configure the native window options
    let vpb = ViewportBuilder {
        title: Some(name.to_string()),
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
    main_menu_img: Option<ColorImage>,
    drag: MouseDragHandler,
    monitor_preview: Vec<ColorImage>,
    crop: Option<Rect>,
    keys: KeyHandler,
    changing_keys: Option<(String, Key)>,
    socket: Option<Arc<Mutex<TcpStream>>>,
    state_machine: StateMachine,
    ip: (String,String,String,String),
    port: u16,
    port_str: String,
}

impl MyApp {

    fn new(monitor: Monitor) -> Self {

        let mut keys = KeyHandler::new();
        keys.add_key(Key::Space, "PAUSE".to_string(), false);
        keys.add_key(Key::H, "HIDE".to_string(), false);
        keys.add_key(Key::Escape, "TERMINATE".to_string(), false);

        //load image for main menu
        let main_menu_img = image_from_path("assets/no_signal.jpg");

        MyApp {
            texture: None,
            timer: Instant::now(),
            monitor,
            main_menu_img,
            drag: MouseDragHandler::default(),
            monitor_preview: Vec::new(),
            crop: None,
            keys,
            changing_keys: None,
            socket: None,
            state_machine: StateMachine::new(),
            ip: (String::default(), String::default(), String::default(), String::default()),
            port: 0,
            port_str: String::default(),
        }
    }

    pub fn formatted_ip(&self) -> String {
        let mut ip = String::new();
        ip.push_str(self.ip.0.as_str());
        ip.push_str(".");
        ip.push_str(self.ip.1.as_str());
        ip.push_str(".");
        ip.push_str(self.ip.2.as_str());
        ip.push_str(".");
        ip.push_str(self.ip.3.as_str());
        ip
    }
}


impl App for MyApp {

    //application main loop
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame){
        //set theme for the window
        ctx.set_visuals(Visuals::dark());

        //run current state routine
        let mut state_machine = std::mem::replace(&mut self.state_machine, StateMachine::new());
        state_machine.run(ctx, self);

        self.state_machine = state_machine;

        //call update every WAIT_FRAME s
        let t = self.timer.elapsed();
        ctx.request_repaint_after(WAIT_FRAME.saturating_sub(t));
    }
}

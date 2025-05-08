mod capture;
mod ui;
mod state_handler;
mod key_handler;
mod network;

use std::{env, thread};
use std::collections::HashMap;
use std::sync::Arc;
use crate::capture::capture::{primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::emath::Pos2;
use eframe::{App, Frame, HardwareAcceleration};
use egui::{Vec2, ViewportCommand};
use egui::{Key, Rect, ViewportBuilder, Visuals};
use std::time::{Duration, Instant};
use crossbeam_channel::{bounded, Receiver, Sender};
use device_query::{DeviceQuery, DeviceState, Keycode};
use image::RgbImage;
use std::sync::Mutex;
use xcap::Monitor;

use crate::key_handler::key::KeyHandler;
use crate::state_handler::state::State::{MainMenu, Sending};
use crate::state_handler::state::StateHandler;

const FRAMERATE: usize = 30;
const FRAMEPERIOD: f64 = 1.0 / (FRAMERATE as f64);
const WAIT_FRAME: Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);

struct MouseDragHandler {
    start_pos: Pos2,
    end_pos: Pos2,
    pressed: bool,
}
#[derive(Debug, Clone, Default,PartialEq)]
pub enum GlobalHotkey {
    #[default]
    Pause,
    WhiteMonitor,
    Escape,
    Fullscreen,
    Resize,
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
    shared_map: Arc<Mutex<HashMap<Keycode, GlobalHotkey>>>,
    changing_keys: Option<(String, GlobalHotkey)>,
    state_handler: StateHandler,
    hotkey_receiver: Receiver<GlobalHotkey>, // Ricevitore degli eventi hotkey
    show_white_screen: bool,                 // Per attivare lo schermo bianco
    fullscreen: bool,
    paused: bool,
    escape:bool,
    resize:bool,
    accept_once_flag: bool,

}

impl MyApp {
    fn new(monitor: Monitor) -> Self {
        let mut keys = KeyHandler::new();
       keys.add_key(GlobalHotkey::Pause,      "Pause".into(),      false);
        keys.add_key(GlobalHotkey::WhiteMonitor, "WhiteMonitor".into(), false);
        keys.add_key(GlobalHotkey::Escape,     "Escape".into(),     false);
        keys.add_key(GlobalHotkey::Fullscreen, "Fullscreen".into(), false);
        keys.add_key(GlobalHotkey::Resize,     "Resize".into(),     false);

        // 2) Prepara mappa condivisa
        let shared_map = Arc::new(Mutex::new(keys.key_map.clone()));

        // 3) Avvia thread di polling
        let (hotkey_sender, hotkey_receiver) = bounded(10);
        start_device_query_thread(hotkey_sender, shared_map.clone());

        MyApp {
            texture: None,
            timer: Instant::now(),
            monitor,
            drag: MouseDragHandler::default(),
            monitor_preview: Vec::new(),
            crop: None,
            keys,
            shared_map,
            changing_keys: None,
            state_handler: StateHandler::new(),
            hotkey_receiver,
            show_white_screen: false,
            fullscreen:false,
            paused: false,
            escape:false,
            resize:false,
            accept_once_flag: true,

        }
    }

}


impl App for MyApp {
    //application main loop
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        // Gestione degli eventi hotkey ricevuti
        while let Ok(hotkey) = self.hotkey_receiver.try_recv() {

            match hotkey {
                GlobalHotkey::Pause => {
                    self.paused = !self.paused;
                    println!("Hotkey PAUSE attivato!");
                }
                GlobalHotkey::WhiteMonitor => {
                    self.show_white_screen = !self.show_white_screen; // Toggle dello schermo bianco
                    println!("Hotkey WHITE MONITOR toggled: {}", self.show_white_screen);
                }
                GlobalHotkey::Escape => {
                    self.escape = !self.escape; // Toggle dello schermo bianco
                    println!("Hotkey Escape {}!",self.escape);
                }
                GlobalHotkey::Resize => {
                    self.resize=!self.resize;
                    println!("Hotkey Fullscreen attivato!");
                }
                GlobalHotkey::Fullscreen => {
                    self.crop = None;
                    self.fullscreen = !self.fullscreen;
                    println!("Hotkey Fullscreen {}", self.fullscreen);

                }
            }}

        if(self.escape==true && self.state_handler.state==MainMenu){
            std::process::exit(0);
        }

        if(self.state_handler.state!=Sending){
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        }
        else if(self.fullscreen==true){
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            self.fullscreen=false;
        }


        //set theme for the window
        ctx.set_visuals(Visuals::dark());
        //run current state routine

        let mut state_handler = std::mem::replace(&mut self.state_handler, /*dummy SH*/ StateHandler::new());
        state_handler.run(ctx, self);
        self.state_handler = state_handler;

        self.escape = false;
       // self.resize = false; non monouso

        //call update every WAIT_FRAME s
        if self.state_handler.state == Sending {
            let t = self.timer.elapsed();
            ctx.request_repaint_after(WAIT_FRAME.saturating_sub(t));
        }
    }
}
    /// Avvia un thread di polling per rilevare gli hotkey tramite device_query.
    /// Viene controllato lo stato dei tasti e inviato un evento solo quando il tasto passa da non premuto a premuto.
    fn start_device_query_thread(
        hotkey_sender: Sender<GlobalHotkey>,
        key_map: Arc<Mutex<HashMap<Keycode, GlobalHotkey>>>,
    ) {
        thread::spawn(move || {
            let device_state = DeviceState::new();
            let mut was_down: HashMap<Keycode, bool> = HashMap::new();

            loop {
                let pressed = device_state.get_keys();
                let km = key_map.lock().unwrap();

                let ctrl_pressed = pressed.contains(&Keycode::LControl) || pressed.contains(&Keycode::RControl);
                let alt_pressed = pressed.contains(&Keycode::LAlt) || pressed.contains(&Keycode::RAlt);

                for (&kc, hk) in km.iter() {
                    let key_pressed = pressed.contains(&kc);
                    let now = key_pressed && ctrl_pressed && alt_pressed;
                    let prev = *was_down.get(&kc).unwrap_or(&false);

                    if now && !prev {
                        let _ = hotkey_sender.send(hk.clone());
                    }
                    was_down.insert(kc, now);
                }

                drop(km);
                thread::sleep(Duration::from_millis(50));
            }
        });
    }

mod capture;
mod ui;
mod state_handler;
mod key_handler;
mod network;
mod quality;

use std::{env, thread};
use crate::capture::capture::{primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::emath::Pos2;
use eframe::{App, Frame, HardwareAcceleration};
use egui::Vec2;
use egui::{Key, Rect, ViewportBuilder, Visuals};
use std::time::{Duration, Instant};
use crossbeam_channel::{bounded, Receiver, Sender};
use device_query::{DeviceQuery, DeviceState, Keycode};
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
#[derive(Debug, Clone, Default)]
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
    changing_keys: Option<(String, GlobalHotkey)>,
    state_handler: StateHandler,
    hotkey_receiver: Receiver<GlobalHotkey>, // Ricevitore degli eventi hotkey
    show_white_screen: bool,                 // Per attivare lo schermo bianco
    fullscreen: bool,
    paused: bool,
    escape:bool,
    resize:bool,
}

impl MyApp {
    fn new(monitor: Monitor) -> Self {
        let mut keys = KeyHandler::new();
        /*keys.add_key(Key::Space, "PAUSE".to_string(), false);
        keys.add_key(Key::H, "HIDE".to_string(), false);
        keys.add_key(Key::Escape, "TERMINATE".to_string(), false);
        keys.add_key(Key::F, "FULLSCREEN".to_string(), false);*/

        let (hotkey_sender, hotkey_receiver) = bounded(10);

        keys.add_key(GlobalHotkey::Pause,"PAUSE".to_string(),false);
        keys.add_key(GlobalHotkey::WhiteMonitor,"HIDE".to_string(),false);
        keys.add_key(GlobalHotkey::Escape,"TERMINATE".to_string(),false);
        keys.add_key(GlobalHotkey::Resize,"RESIZE".to_string(),false);
        keys.add_key(GlobalHotkey::Fullscreen,"FULLSCREEN".to_string(),false);
        // Avvia il thread di polling con device_query
        start_device_query_thread(hotkey_sender);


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
            hotkey_receiver,
            show_white_screen: false,
            fullscreen:false,
            paused: false,
            escape:false,
            resize:false,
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
                    println!("Hotkey Escape attivato!");
                }
                GlobalHotkey::Resize => {
                    self.resize=!self.resize;
                    println!("Hotkey Fullscreen attivato!");
                }
                GlobalHotkey::Fullscreen => {
                    self.fullscreen=!self.fullscreen;
                    println!("Hotkey Fullscreen attivato!");
                }
            }
        }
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
    /// Avvia un thread di polling per rilevare gli hotkey tramite device_query.
    /// Viene controllato lo stato dei tasti e inviato un evento solo quando il tasto passa da non premuto a premuto.
    fn start_device_query_thread(hotkey_sender: Sender<GlobalHotkey>) {
        thread::spawn(move || {
            let device_state = DeviceState::new();
            // Flag per evitare di inviare eventi ripetuti mentre il tasto è tenuto premuto
            let mut was_pause = false;
            let mut was_w = false;
            let mut was_esc = false;
            let mut was_f = false;
            let mut was_r=false;

            loop {
                let keys = device_state.get_keys();

                // Verifica il tasto Pause
                if keys.contains(&Keycode::P) {
                    if !was_pause {
                        if hotkey_sender.send(GlobalHotkey::Pause).is_err() {
                            break;
                        }
                        was_pause = true;
                    }
                } else {
                    was_pause = false;
                }

                // Verifica il tasto W per il WhiteMonitor
                if keys.contains(&Keycode::W) {
                    if !was_w {
                        if hotkey_sender.send(GlobalHotkey::WhiteMonitor).is_err() {
                            break;
                        }
                        was_w = true;
                    }
                } else {
                    was_w = false;
                }

                // Verifica il tasto ESC per Escape
                if keys.contains(&Keycode::Escape) {
                    if !was_esc {
                        if hotkey_sender.send(GlobalHotkey::Escape).is_err() {
                            break;
                        }
                        was_esc = true;
                    }
                } else {
                    was_esc = false;
                }

                // Verifica il tasto F per Fullscreen
                if keys.contains(&Keycode::F) {
                    if !was_f {
                        if hotkey_sender.send(GlobalHotkey::Fullscreen).is_err() {
                            break;
                        }
                        was_f = true;
                    }
                } else {
                    was_f = false;
                }
                // Verifica il tasto F per Resize
                if keys.contains(&Keycode::R) {
                    if !was_r {
                        if hotkey_sender.send(GlobalHotkey::Resize).is_err() {
                            break;
                        }
                        was_r = true;
                    }
                } else {
                    was_r = false;
                }

                // Sleep per limitare il polling (modifica l'intervallo in base alle tue necessità)
                thread::sleep(Duration::from_millis(50));
            }
        });
    }

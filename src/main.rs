mod capture;
mod ui;

use crate::capture::capture::{capture, image_from_path, primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame, HardwareAcceleration};
use egui::{Pos2, ViewportBuilder, Visuals};
use egui::{TextureOptions, Vec2};
use std::cmp::PartialEq;
use std::time::{Duration, Instant};
use xcap::Monitor;
use crate::State::{MainMenu, Sending};
use crate::ui::ui::*;

const FRAMERATE: usize = 60;
const FRAMEPERIOD: f64 = 1.0 / (FRAMERATE as f64);
const WAIT_FRAME: Duration = Duration::from_micros((FRAMEPERIOD * 1_000_000.0) as u64);
const WINDOW_NAME: &str = "Screen Caster";

#[derive(PartialEq, PartialOrd, Debug)]
enum State
{
    MainMenu,
    MonitorSelection,
    Sending,
    SizeSelection,
}

fn main() -> Result<(), eframe::Error> {
    //configure the native window options
    let vpb = ViewportBuilder {
        title: Some(WINDOW_NAME.to_string()),
        app_id: Some("Window id".to_string()),
        position: Some(Pos2::new(3000.0,400.0)),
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

    // Run the app
    eframe::run_native(
        "Screen Caster App",    // Window title
        options,
        Box::new(|_cc| {
            Ok(Box::new(MyApp::new(primary_monitor().unwrap())))
        }),
    )
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    timer: Instant,
    state: State,
    monitor: Monitor,
    default: Option<ColorImage>,
}

impl MyApp {
    fn new(monitor: Monitor) -> Self {
        let default =  image_from_path("assets/no_signal.jpg");
        MyApp {
            texture: None,
            timer: Instant::now(),
            state: MainMenu,
            monitor,
            default,
        }
    }
}


impl App for MyApp {

    //application main loop
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {

        //set theme for the window
        //should be set outside the update function, but it does not work :)
        ctx.set_visuals(Visuals::dark());

        //load default image
        if self.state == MainMenu {
            self.texture = Some(ctx.load_texture("image_texture", self.default.as_ref().unwrap().clone(), TextureOptions::LINEAR));
        }

        //ui render based on the app state
        match self.state {
            MainMenu => {
                main_menu_ui(ctx, self);
            }
            Sending => {
                sender_ui(ctx, self);
            }
            State::MonitorSelection => {
                monitor_selection_ui(ctx, self);
            }
            State::SizeSelection => {

            }
        }

        //capture new frame and set it as a texture
        if self.state == Sending
            && self.timer.elapsed() >= WAIT_FRAME
        {
            if  let Ok(img) = capture(&self.monitor) {
                let color_img = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                self.texture = Some(ctx.load_texture("image_texture", color_img, TextureOptions::LINEAR));
                //reset timer that control framerate
                self.timer = Instant::now();
            }
        }

        //this is used to call update only when a new  frame is needed
        ctx.request_repaint_after(
            if WAIT_FRAME > self.timer.elapsed() {
                WAIT_FRAME - self.timer.elapsed()
            }
            else {
                Duration::from_secs(0)
            }
        );

    }
}

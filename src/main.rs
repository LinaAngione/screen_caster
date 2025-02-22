mod capture;
mod ui;

use crate::capture::capture::{capture, crop_color_image, get_monitors, image_from_path, primary_monitor};
use eframe::egui::{self, ColorImage, TextureHandle};
use eframe::{App, Frame, HardwareAcceleration};
use egui::{Key, Rect, ViewportBuilder, Visuals};
use egui::{TextureOptions, Vec2};
use std::cmp::PartialEq;
use std::env;
use std::ops::DerefMut;
use std::process::exit;
use std::sync::Arc;
use std::time::{Duration, Instant};
use eframe::emath::Pos2;
use xcap::Monitor;
use crate::State::{MainMenu, MonitorSelection, PortionSelection, Sending, KeysCustomization, Receiving};
use crate::ui::ui::*;

use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::runtime::Runtime;
use tokio::sync::Mutex;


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
    Receiving,
    PortionSelection,
    KeysCustomization,
}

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

fn main() -> Result<(), eframe::Error> {

    let args: Vec<String> = env::args().collect();
    if args.len() !=  2 {
        eprintln!("not enough arguments");
        exit(-1);
    }
    let mode: u8 = args[1].parse().unwrap();
    println!("Mode: {}", mode);

    let name=
    if mode ==  0 {
        "server"
    }
    else {
        "client"
    };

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


    let rt = Runtime::new().unwrap();
    let rt_inside = Runtime::new().unwrap();
    let app = rt.block_on(MyApp::new_async(primary_monitor().unwrap(), mode, rt_inside));
    eframe::run_native("Screen Caster App", options, Box::new(|_cc| Ok(Box::new(app))))
}

struct MyApp {
    texture: Option<TextureHandle>, // To store the image texture
    timer: Instant,
    state: State,
    monitor: Monitor,
    main_menu_img: Option<ColorImage>,
    drag: MouseDragHandler,
    monitor_preview: Option<Vec<ColorImage>>,
    crop: Option<Rect>,
    keys: Vec<(String, Key, bool)>,
    changing_keys: Option<(String, Key)>,
    socket: Arc<Mutex<TcpStream>>,
    runtime: Runtime,
}

impl MyApp {
    async fn new_async(monitor: Monitor, mode: u8, runtime: Runtime) -> Self {
        let keys = vec![
            ("PAUSE".to_string(), Key::Space, false),
            ("HIDE".to_string(), Key::H, false),
            ("TERMINATE".to_string(), Key::Escape, false),
        ];
        let main_menu_img = image_from_path("assets/no_signal.jpg");

        let socket = if mode == 0 {
            let listener = TcpListener::bind("127.0.0.1:8080")
                .await
                .expect("Error binding with listener");
            println!("Server listening on 127.0.0.1:8080");
            let (socket, _) = listener.accept().await.expect("Error accepting connection");
            println!("Client connected!");
            socket
        } else {
            let connection = TcpStream::connect("127.0.0.1:8080").await.expect("Error connecting to socket server");
            println!("Connected to server!");
            connection
        };

        MyApp {
            texture: None,
            timer: Instant::now(),
            state: MainMenu,
            monitor,
            main_menu_img,
            drag: MouseDragHandler::default(),
            monitor_preview: None,
            crop: None,
            keys,
            changing_keys: None,
            socket: Arc::new(Mutex::new(socket)),
            runtime,
        }
    }
}


impl App for MyApp {
    //application main loop
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame){

        //set theme for the window
        //should be set outside the update function, but it does not work there :)
        ctx.set_visuals(Visuals::dark());

        //load main menu image
        if self.state == MainMenu
            || self.keys.iter().find(|(k,_,_)| {k == "HIDE"}).unwrap().2 {
            self.texture = Some(ctx.load_texture("image_texture", self.main_menu_img.as_ref().unwrap().clone(), TextureOptions::LINEAR));
        }

        if self.state != MonitorSelection {
            self.monitor_preview = None;
        }

        //if terminate key pressed return to main menu
        if self.keys.iter().find(|(k,_,_)| {k == "TERMINATE"}).unwrap().2 {
            if self.state == MainMenu {
                //restore terminate key default value
                self.keys.iter_mut().find(|(k,_,_)| {k == "TERMINATE"}).unwrap().2 = false;
            }
            else {
                self.state = MainMenu;
            }
        }

        //ui render based on the app state
        match self.state {
            MainMenu => {
                main_menu_ui(ctx, self);
            }
            Sending => {
                sender_ui(ctx, self);
            }
            MonitorSelection => {
                let mut screenshots;
                match &self.monitor_preview {
                    None => {
                        screenshots = Vec::new();
                        for m in get_monitors() {
                            if let Ok(preview) = capture(&m) {
                                screenshots.push(ColorImage::from_rgba_unmultiplied(
                                    [preview.width() as usize, preview.height() as usize], preview.as_raw()));
                            }
                        }
                        self.monitor_preview = Some(screenshots.clone());
                    }
                    Some(v) => {
                        screenshots = v.clone();
                    }
                }
                monitor_selection_ui(ctx, self, screenshots);
            }
            PortionSelection => {
                portion_selection_ui(ctx, self);
            }
            KeysCustomization => {
                key_customization_ui(ctx, self);
            }
            State::Receiving => {
                receiver_ui(ctx, self);
            }
        }

        //capture new frame and set it as a texture
        //after page render to avoid slowing it down
        if !self.keys.iter().find(|(k, _, _)| k == "PAUSE").unwrap().2
            && self.timer.elapsed() >= WAIT_FRAME
            && !self.keys.iter().find(|(k,_,_)| {k == "HIDE"}).unwrap().2
        {
            if self.state == Sending {
                //capture and set screen image
                if let Ok(img) = capture(&self.monitor) {
                    let mut color_img = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    if let Some(rect) = self.crop {
                        color_img = crop_color_image(&color_img, rect.min.x as u32, rect.min.y as u32, rect.width() as u32, rect.height() as u32);
                    }
                    self.texture = Some(ctx.load_texture("image_texture", color_img.clone(), TextureOptions::LINEAR));
                    //reset timer that control framerate
                    self.timer = Instant::now();
                    // Spawn an asynchronous task to send the image to the peer.
                    let arc = self.socket.clone();
                    self.runtime.spawn(async move {
                        if let Err(e) = send_image_to_peer(color_img, arc).await {
                            eprintln!("Error sending image: {}", e);
                        }
                    });
                }
            }
            else if self.state == Receiving {
                let color_img = self.runtime.block_on(async {
                    let arc = self.socket.clone();
                    let handle = self.runtime.spawn(async move {
                        let mut socket = arc.lock().await;
                        // Read image size first
                        let width = socket.read_u64().await.expect("Error reading image width");
                        let height = socket.read_u64().await.expect("Error reading image height");
                        println!("Receiving image of {} {}", width, height);
                        let mut buffer = vec![0u8; width as usize * height as usize * 4];
                        socket.read_exact(&mut buffer).await.expect("Error reading image buffer");
                        ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &buffer)
                    });
                    handle.await.expect("Task panicked")
                });
                self.texture = Some(ctx.load_texture("image_texture", color_img, TextureOptions::LINEAR));
                self.timer = Instant::now();
            }

        }

        //this is used to call update only when a new  frame is needed
        let t = self.timer.elapsed();
        ctx.request_repaint_after(
            if WAIT_FRAME > t {
                WAIT_FRAME - t
            } else {
                Duration::from_secs(0)
            }
        );
    }
}


async fn send_image_to_peer(img: ColorImage, socket: Arc<Mutex<TcpStream>>) -> Result<(), eframe::Error> {
    let buffer = img.as_raw();
    let width = img.width() as u64;
    let height = img.height() as u64;

    // Send image size first (so the client knows how much to read)
    let size = buffer.len() as u64;
    if width * height * 4 != size {
        panic!("width * height != size");
    }

    let mut socket = socket.lock().await;
    socket.write_u64(width).await.unwrap();
    socket.write_u64(height).await.unwrap();

    // Send image data
    socket.write_all(&buffer).await.unwrap();
    println!("Image sent! Size: {} bytes", size);

    Ok(())
}


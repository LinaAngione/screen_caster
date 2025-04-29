pub mod state{
    use crate::capture::capture::{as_color_image, capture, compress_image, safe_crop_image, screenshot_monitors};
    use crate::network::network::*;
    use crate::state_handler::state::State::*;
    use crate::ui::ui::{connection_closed_ui, key_customization_ui, main_menu_ui, monitor_selection_ui, portion_selection_ui, receiver_ui, sender_ui, set_socket_ui, write_ip_ui};
    use crate::{MyApp, FRAMERATE};
    use eframe::epaint::textures::TextureOptions;
    use eframe::epaint::ColorImage;
    use egui::ViewportCommand::Fullscreen;
    use image::{Pixel, RgbImage};
    use std::net::SocketAddr;
    use std::str::FromStr;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};
    use tokio::io;
    use tokio::net::{TcpListener, TcpStream};
    use tokio::runtime::Runtime;
    use tokio::sync::Mutex;
    use tokio::task::JoinHandle;


    #[derive(Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    pub enum State
    {
        MainMenu,
        MonitorSelection,
        PortionSelection,
        KeysCustomization,
        SetUpSender,
        Sending,
        ConnectReceiver,
        Receiving,
        ConnectionClosed
    }

    pub struct StateHandler {
        pub(crate) state: State,
        previous_state: State,
        monitor_count: usize,
        runtime: Runtime,
        tmp_addr: (String, String, String, String, String),

        //sender exclusive
        sender: Option<Arc<Mutex<Sender>>>,
        sender_setup_finished: bool,
        sender_setup_handle: Option<JoinHandle<(Sender, TcpListener)>>,
        listener: Option<TcpListener>,
        accept_connection_handler: Option<JoinHandle<io::Result<((TcpStream, SocketAddr), TcpListener)>>>,
        cancel_accept_connection: Arc<AtomicBool>,
        sender_quality_handler: Option<JoinHandle<()>>,
        quality: Quality,

        //receiver exclusive
        receiver: Option<Arc<Mutex<Receiver>>>,
        receiver_setup_finished: bool,
        receiver_setup_handle: Option<JoinHandle<Option<Receiver>>>,
        get_image_handle: Option<JoinHandle<Result<RgbImage, u64>>>,
        error_wrong_ip: bool,

        image_buffer: Arc<Mutex<ColorImage>>,
        img_id: u32,
        client_msg_handle: Option<JoinHandle<(u8, String)>>,

        previous_image_size: (u32, u32),
        receive_image_handle: Option<JoinHandle<()>>,
        fullscreen: bool,

        reset: bool,
    }

    impl StateHandler {


        pub fn new() -> StateHandler {
            let runtime = Runtime::new().expect("Error creating runtime");
            StateHandler {
                state: MainMenu,
                previous_state: MainMenu,
                monitor_count: 0,
                runtime,
                tmp_addr: (String::new(), String::new(), String::new(), String::new(), String::new()),
                sender: None,
                sender_setup_finished: false,
                sender_setup_handle: None,
                listener: None,
                accept_connection_handler: None,
                cancel_accept_connection: Arc::new(AtomicBool::new(false)),
                sender_quality_handler: None,
                receiver: None,
                image_buffer: Arc::new(Mutex::new(ColorImage::default())),
                img_id: 0,
                client_msg_handle: None,
                receiver_setup_finished: false,
                receive_image_handle: None,
                fullscreen: false,
                receiver_setup_handle: None,
                get_image_handle: None,
                previous_image_size: (0,0),
                quality: Quality::Normal,
                reset: true,
                error_wrong_ip: false,
            }
        }

        pub fn reset(&mut self) {
            self.state = MainMenu;
            self.previous_state = MainMenu;
            self.monitor_count = 0;
            self.tmp_addr = (String::new(), String::new(), String::new(), String::new(), String::new());
            self.sender = None;
            self.sender_setup_finished = false;
            self.sender_setup_handle = None;
            self.listener = None;
            self.accept_connection_handler = None;
            self.sender_quality_handler = None;
            self.receiver = None;
            self.image_buffer = Arc::new(Mutex::new(ColorImage::default()));
            self.img_id = 0;
            self.client_msg_handle = None;
            self.receiver_setup_finished = false;
            self.receive_image_handle = None;
            self.fullscreen = false;
            self.receiver_setup_handle = None;
            self.get_image_handle = None;
            self.previous_image_size = (0, 0);
            self.quality = Quality::Normal;
            self.reset = true;
            self.error_wrong_ip = false;
        }

        pub fn run(&mut self, ctx:  &egui::Context, app: &mut MyApp) {

            self.previous_state = self.state.clone();

            match &self.state {

                MainMenu => {
                    if !self.reset { self.reset() };
                    self.state = main_menu_ui(ctx, app);
                }

                SetUpSender => {
                    if self.sender_setup_finished == false {
                        //launch async function to create a new sender
                        if self.sender_setup_handle.is_none() {
                            self.sender_setup_handle = Some(self.runtime.spawn(Sender::new()));
                        }
                        //async fun ended put sender in StateHandler
                        else if self.sender_setup_handle.as_ref().unwrap().is_finished() {
                            let handle = self.sender_setup_handle.take().unwrap();
                            let (sender, listener) = self.runtime.block_on(async { handle.await.expect("Error creating sender") });
                            self.sender = Some(Arc::new(Mutex::new(sender)));
                            self.listener = Some(listener);
                            self.sender_setup_finished = true;
                        }
                    }
                    self.state = set_socket_ui(ctx, self.sender_setup_finished,app);
                }

                Sending => {

                    //start a thread that waits for a new receiver to join
                    if self.listener.is_some() {
                        let listener = self.listener.take().unwrap();
                        let stop = self.cancel_accept_connection.clone();
                        self.accept_connection_handler = Some(self.runtime.spawn(async move { Sender::wait_for_client(listener, stop).await }));
                    }

                    //if thread end -> add new receiver to the list
                    if self.accept_connection_handler.is_some() {
                        if self.accept_connection_handler.as_ref().unwrap().is_finished() {
                            let handle = self.accept_connection_handler.take().unwrap();
                            if let Ok(((socket, addr), listener)) = self.runtime.block_on(async {
                                handle.await.unwrap()
                            }) {
                                println!("Accepted connection from {}", addr);
                                let sender_clone = self.sender.clone().unwrap();
                                let mut lock = self.runtime.block_on(async { sender_clone.lock().await });
                                lock.add_receiver(socket);
                                self.listener = Some(listener);
                            }
                        }
                    }
                    if !app.keys.key_pressed("PAUSE") {
                        //capture, display and send screen image
                        if let Ok(mut img) = capture(&app.monitor) {
                            //crop image if necessary to previously selected area

                            if let Some(rect) = app.crop {
                                let x = rect.min.x.round().clamp(0.0, img.width() as f32) as u32;
                                let y = rect.min.y.round().clamp(0.0, img.height() as f32) as u32;
                                let mut w = rect.width().round().max(1.0) as u32;
                                let mut h = rect.height().round().max(1.0) as u32;

                                // clamp finali
                                if x + w > img.width() {
                                    w = img.width().saturating_sub(x);
                                }
                                if y + h > img.height() {
                                    h = img.height().saturating_sub(y);
                                }
                                img = safe_crop_image(&img, x, y, w, h);
                            }

                            // Spawn an asynchronous task to compress and send the image to the peer.
                            let sender_arc = self.sender.clone().unwrap();
                            let image_clone = img.clone();
                            let hide = app.keys.key_pressed("HIDE");
                            let quality = self.quality.map_to_quality_level();
                            self.runtime.spawn(async move {
                                if hide {
                                    sender_arc.lock().await.send_code(HIDE_CODE).await;
                                } else {
                                    //image compression
                                    let mut compressed_image = compress_image(&image_clone, quality);
                                    let compressed_size = compressed_image.len() as u64;

                                    //convert image in raw bytes and prepend size
                                    let mut packet_payload = compressed_size.to_be_bytes().to_vec();
                                    packet_payload.append(&mut compressed_image);

                                    //send image
                                    sender_arc.lock().await.send_image(&packet_payload).await;
                                }
                            });

                            //set image as texture after conversion in the appropriate format(ColorImage)
                            app.texture = Some(ctx.load_texture("image_texture", as_color_image(img), Default::default()));
                            //reset timer that control framerate
                            app.timer = Instant::now();
                        }
                        // 5) Se siamo in modalità resize, disegniamo l’overlay
                        if app.resize {
                            portion_selection_ui(ctx, app);  // non cambia stato
                            self.state = Sending;
                        } else {
                            self.state = sender_ui(ctx, app, &mut self.quality);
                        }
                    }
                }

                ConnectReceiver => {
                        let (ip_ready, server_address, abort_to_main_menu, state) =
                            write_ip_ui(ctx, app, &mut self.tmp_addr, self.error_wrong_ip, self.receiver_setup_handle.is_some());
                        self.state = state;
                        if ip_ready && self.receiver_setup_handle.is_none() {
                            if server_address.is_some() {
                                //async thread that handle receiver connection to sender
                                self.receiver_setup_handle = Some(self.runtime.spawn( async move {
                                    match SocketAddr::from_str(server_address.unwrap().as_str()) {
                                        Ok(socket) => {
                                            match Receiver::new(socket).await {
                                                Ok(recv) => { Some(recv) },
                                                Err(_) => { None }
                                            }
                                        }
                                        Err(_) => {
                                            None
                                        }
                                    }
                                }));
                            }
                        }
                        if self.receiver_setup_handle.is_some() && self.receiver_setup_handle.as_ref().unwrap().is_finished() {
                            let handle = self.receiver_setup_handle.take().unwrap();
                            let result = self.runtime.block_on(async { handle.await.expect("Error establishing connection") });
                            match result {
                                Some(receiver) => {
                                    self.receiver = Some(Arc::new(Mutex::new(receiver)));
                                    self.state = Receiving;
                                    println!("receiver setup finished")
                                }
                                None => {
                                    self.error_wrong_ip = true;
                                    self.receiver_setup_handle = None;
                                }
                            }
                        }

                        if abort_to_main_menu {
                            self.state = MainMenu;
                        }
                    }

                    Receiving => {

                        let mut  img : Option<RgbImage> = None;
                        //get image from remote server
                        //handle is none -> we start async fun to receive image
                        if self.get_image_handle.is_none() {
                            // Spawn an asynchronous task to get the image from the peer.
                            let receiver_arc = self.receiver.clone().unwrap();
                            self.get_image_handle = Some(self.runtime.spawn(async move {
                                receiver_arc.lock().await.get_image().await
                            }));
                        } else {
                            //here handle is some and if the async fun finished we can retrieve the image
                            //we first need to detach the handle from the StateHandler
                            let handle = self.get_image_handle.take().unwrap();
                            if handle.is_finished() {
                                if let Ok(result) = self.runtime.block_on(async move { handle.await }) {
                                    img =  match result {
                                        Ok(img) => {Some(img)}
                                        Err(e) => {
                                            let mut img = None;
                                            if e == CLOSE_CONNECTION_CODE {
                                                //Show stream end message and a button to main menu
                                                self.state = ConnectionClosed;
                                                return;
                                            }
                                            else if e == HIDE_CODE {
                                                //generate white image
                                                img = Some(
                                                    RgbImage::from_pixel(
                                                        self.previous_image_size.0, self.previous_image_size.1, *Pixel::from_slice(&[255, 255, 255])));
                                            }
                                            img
                                        }
                                    }
                                }
                            } else {
                                //image is not yet ready so we put the handle back in the data struct
                                self.get_image_handle = Some(handle);
                            }
                        }

                        //display image one screen
                        if !app.keys.key_pressed("PAUSE") {
                            if let Some(img) = img {
                                self.previous_image_size = (img.width(), img.height());
                                //set image as texture after conversion in the appropriate format(ColorImage)
                                app.texture = Some(ctx.load_texture("image_texture", as_color_image(img.clone()), TextureOptions::LINEAR));
                            }
                        }

                        self.state = receiver_ui(ctx, app, &mut self.fullscreen);
                    }

                    MonitorSelection => {
                        self.monitor_count += 1;

                        //make screenshot of each monitor every second to show a preview
                        if self.monitor_count % FRAMERATE == 0 {
                            app.monitor_preview = screenshot_monitors();
                            self.monitor_count = 0;
                        }

                        self.state = monitor_selection_ui(ctx, app, app.monitor_preview.clone());
                    }

                    PortionSelection => {
                        // Show the portion selection UI overlay
                        portion_selection_ui(ctx, app);

                    }

                    KeysCustomization => {
                        self.state = key_customization_ui(ctx, app);
                    }

                    ConnectionClosed => {
                        self.state = connection_closed_ui(ctx);
                    }
                }

                if app.keys.key_pressed("TERMINATE") && self.state != MainMenu {
                    self.state = MainMenu;
                }

                if self.state != self.previous_state {
                    self.on_state_change(app, ctx);
                }
            }

            fn on_state_change(&mut self, app: &mut MyApp, ctx: &egui::Context) {
                self.reset = false;
                self.monitor_count = 0;
                app.keys.key_reset_all();
                self.receiver_setup_finished = false;
                self.fullscreen = false;
                ctx.send_viewport_cmd(Fullscreen(self.fullscreen));

                if self.state== MainMenu {
                    //to close thread that accept new listeners
                    self.cancel_accept_connection.swap(true, Ordering::Relaxed);
                    self.sender = None;
                    self.receiver = None;
                    //wait for the end of the thread (they sleep for max 1 sec)
                    thread::sleep(Duration::from_secs(1));
                }
            }
        }



        impl Drop for StateHandler {
            fn drop(&mut self) {
                //to close thread that accept new listeners
                self.cancel_accept_connection.swap(true, Ordering::Relaxed);

                //notify receivers that stream was dropped
                if self.sender.is_some() {
                    println!("SERVER: dropping sender");
                    let sender = self.sender.clone().unwrap();
                    self.runtime.block_on(async {
                        sender.lock().await.send_code(CLOSE_CONNECTION_CODE).await;
                    })
                }
            }
        }


    }

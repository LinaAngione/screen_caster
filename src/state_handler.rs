pub mod state{
    use std::net::SocketAddr;
    use std::str::FromStr;
    use crate::capture::capture::{as_color_image, capture, compress_image, crop_image, screenshot_monitors};
    use crate::network::network::*;
    use crate::quality::quality::Quality;
    use crate::state_handler::state::State::*;
    use crate::ui::ui::{key_customization_ui, main_menu_ui, monitor_selection_ui, portion_selection_ui, receiver_ui, sender_ui, set_socket_ui, write_ip_ui};
    use crate::{MyApp, FRAMERATE, WAIT_FRAME};
    use eframe::epaint::textures::TextureOptions;
    use eframe::epaint::ColorImage;
    use egui::ViewportCommand::Fullscreen;
    use std::sync::Arc;
    use std::time::Instant;
    use image::{RgbImage};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::runtime::Runtime;
    use tokio::sync::Mutex;
    use tokio::task::JoinHandle;

    pub const CLOSE_CONNECTION_CODE: u8 = 22;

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
    }

    pub struct StateHandler {
        state: State,
        previous_state: State,
        monitor_count: usize,
        runtime: Runtime,
        pending_auto_advance: Option<egui::Id>, //to move to next box while inserting ip address
        tmp_addr: (String, String, String, String, String),

        //sender exclusive
        sender: Option<Arc<Mutex<Sender>>>,
        sender_setup_finished: bool,
        sender_setup_handle: Option<JoinHandle<(Sender, TcpListener)>>,
        listener: Option<TcpListener>,
        accept_connection_handler: Option<JoinHandle<(TcpStream, SocketAddr)>>,
        receivers_number: usize,

        //receiver exclusive
        receiver: Option<Arc<Mutex<Receiver>>>,
        receiver_setup_finished: bool,
        receiver_setup_handle: Option<JoinHandle<Receiver>>,
        get_image_handle: Option<JoinHandle<RgbImage>>,

        image_buffer: Arc<Mutex<ColorImage>>,
        img_id: u32,
        client_msg_handle: Option<JoinHandle<(u8, String)>>,

        receive_image_handle: Option<JoinHandle<()>>,
        fullscreen: bool,
        quality: Quality,
        shared_quality: Arc<Mutex<Quality>>,
    }

    impl StateHandler {


        pub fn new() -> StateHandler {
            let runtime = Runtime::new().expect("Error creating runtime");
            StateHandler {
                state: MainMenu,
                previous_state: MainMenu,
                monitor_count: 0,
                runtime,
                pending_auto_advance: None,
                tmp_addr: (String::new(), String::new(), String::new(), String::new(), String::new()),
                sender: None,
                sender_setup_finished: false,
                sender_setup_handle: None,
                listener: None,
                accept_connection_handler: None,
                receivers_number: 0,
                receiver: None,
                image_buffer: Arc::new(Mutex::new(ColorImage::default())),
                img_id: 0,
                client_msg_handle: None,
                receiver_setup_finished: false,
                receive_image_handle: None,
                fullscreen: false,
                quality: Quality::HIGH,
                shared_quality: Arc::new(Mutex::new(Quality::HIGH)),
                receiver_setup_handle: None,
                get_image_handle: None,
            }
        }

        pub fn run(&mut self, ctx:  &egui::Context, app: &mut MyApp) {

            self.previous_state = self.state.clone();

            let s = &self.state;
            match s {
                MainMenu => {
                    //self.set_to_default();
                    self.state = main_menu_ui(ctx);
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
                    self.state = set_socket_ui(ctx, self.sender_setup_finished);
                }

                Sending => {
                    //add new receiver


                    if app.keys.key_pressed("HIDE") {
                        //todo send flag that tells receiver to black the screen
                    }
                    else if app.timer.elapsed() >= WAIT_FRAME {

                        //accept new connections
                        if self.listener.is_some() && self.receivers_number < MAX_CLIENTS {
                            let listener = self.listener.take().unwrap();
                            self.accept_connection_handler = Some(self.runtime.spawn(async move {listener.accept().await.expect("Error while accepting new connection")}));
                        }
                        else {
                            if let Some(handle) = self.accept_connection_handler.take() {
                                if handle.is_finished() {
                                    let (socket, addr) = self.runtime.block_on(async { handle.await.unwrap() });
                                    println!("Accepted connection from {}", addr);
                                    let sender_clone = self.sender.clone().unwrap();
                                    let mut lock = self.runtime.block_on(async {  sender_clone.lock().await });
                                    lock.add_receiver(socket);
                                    self.receivers_number = lock.number_of_receivers();
                                }
                                else {
                                    self.accept_connection_handler = Some(handle);
                                }
                            }
                        }


                        //capture, display and send screen image
                        if let Ok(mut img) = capture(&app.monitor) {
                            //crop image if necessary to previously selected area
                            if let Some(rect) = app.crop {
                                img = crop_image(&img, rect.min.x as u32, rect.min.y as u32, rect.width() as u32, rect.height() as u32);
                            }

                            //set image as texture after conversion in the appropriate format(ColorImage)
                            app.texture = Some(ctx.load_texture("image_texture", as_color_image(img.clone()), TextureOptions::LINEAR));
                            //reset timer that control framerate
                            app.timer = Instant::now();


                            let mut compressed_image = compress_image(&img, 50);

                            //todo remove
                            println!("original size: {}", img.as_raw().len());
                            println!("compressed size: {}", compressed_image.len());
                            println!("compression rate {}", img.as_raw().len() as f32 / compressed_image.len() as f32);

                            // Spawn an asynchronous task to send the image to the peer.
                            let sender_arc = self.sender.clone().unwrap();
                            self.runtime.spawn(async move {
                                //convert image in raw bytes and prepend dimensions
                                let mut packet_payload = img.width().to_be_bytes().to_vec();
                                packet_payload.append(&mut img.height().to_be_bytes().to_vec());
                                packet_payload.append(&mut compressed_image);
                                sender_arc.lock().await.send_all(&packet_payload).await;
                            });
                        }
                    }
                    self.state = sender_ui(ctx, app);
                }

                ConnectReceiver => {
                    //todo choose to remove or keep _abort_to_main_menu
                    let (ip_ready, server_address, _abort_to_main_menu) = write_ip_ui(ctx, app, &mut self.tmp_addr);
                    if ip_ready && self.receiver_setup_handle.is_none() {
                        if server_address.is_some() {
                            self.receiver_setup_handle = Some(self.runtime.spawn(Receiver::new(SocketAddr::from_str(server_address.unwrap().as_str()).unwrap())));
                        }
                    }
                    if self.receiver_setup_handle.is_some() && self.receiver_setup_handle.as_ref().unwrap().is_finished() {
                        let handle = self.receiver_setup_handle.take().unwrap();
                        let receiver = self.runtime.block_on(async { handle.await.expect("Error establishing connection") });
                        self.receiver = Some(Arc::new(Mutex::new(receiver)));
                        self.state = Receiving;
                        println!("receiver setup finished");
                    }
                }

                Receiving => {

                    let mut img = None;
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
                            println!("receiver");
                            img = Some(self.runtime.block_on(async { handle.await.unwrap() }));
                            println!("not blocked");
                        } else {
                            //image is not yet ready so we put the handle back in the data struct
                            self.get_image_handle = Some(handle);
                        }
                    }

                    //display image one screen
                    if !app.keys.key_pressed("PAUSE") {
                        if let Some(img) = img {
                            println!("displaying image of size: {}:{}", img.width(), img.height());
                            //set image as texture after conversion in the appropriate format(ColorImage)
                            app.texture = Some(ctx.load_texture("image_texture", as_color_image(img.clone()), TextureOptions::LINEAR));
                        }
                    }

                    self.state = receiver_ui(ctx, app, &mut self.fullscreen, &mut Quality::HIGH);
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
                    self.state = portion_selection_ui(ctx, app);
                }

                KeysCustomization => {
                    self.state = key_customization_ui(ctx, app);
                }
            }

            if app.keys.key_pressed("TERMINATE") && self.state != MainMenu {
                self.state = MainMenu;
            }

            //todo maybe add on state end function

            if self.state != self.previous_state {
                self.on_state_change(app, ctx);
            }
        }

        fn on_state_change(&mut self, app: &mut MyApp, ctx: &egui::Context) {
            self.monitor_count = 0;
            app.keys.key_reset_all();
            self.pending_auto_advance = None;
            self.receiver_setup_finished = false;
            self.fullscreen = false;
            ctx.send_viewport_cmd(Fullscreen(self.fullscreen));
        }

        pub fn get_pending_auto_advance(&mut self) -> Option<egui::Id> {
            self.pending_auto_advance
        }
        pub fn set_pending_auto_advance(&mut self, pending_auto_advance: Option<egui::Id>) {
            self.pending_auto_advance = pending_auto_advance;
        }
    }

/*
//todo implement a messaging system between client and server

    impl Drop for StateHandler {
        fn drop(&mut self) {
            //client signal to server its disconnection
            if self.client.is_client() {
                let socket = self.socket.clone().unwrap();
                let server_addr = self.server_address.clone();
                self.runtime.block_on(async { async_client_close_connection(socket, server_addr).await })
            };
        }
    }
*/

}

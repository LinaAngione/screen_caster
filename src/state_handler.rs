pub mod state{
    use std::net::SocketAddr;
    use std::str::FromStr;
    use crate::capture::capture::{as_color_image, capture, compress_image, safe_crop_image, screenshot_monitors};
    use crate::network::network::*;
    use crate::quality::quality::Quality;
    use crate::state_handler::state::State::*;
    use crate::ui::ui::{ key_customization_ui, main_menu_ui, monitor_selection_ui, portion_selection_ui, receiver_ui, sender_ui, set_socket_ui, write_ip_ui};
    use crate::{MyApp, FRAMERATE};
    use eframe::epaint::textures::TextureOptions;
    use eframe::epaint::ColorImage;
    use egui::ViewportCommand::Fullscreen;
    use std::sync::Arc;
    use std::time::Instant;
    use image::{RgbImage};
    use tokio::io;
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
        pub(crate) state: State,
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
        accept_connection_handler: Option<JoinHandle<io::Result<(TcpStream, SocketAddr)>>>,
        receivers_number: usize, //used to avoid locking receivers list to check the length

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
                    self.state = main_menu_ui(ctx,app);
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

                    //todo send flag that tells receiver to black the screen
                    //if app.keys.key_pressed("HIDE") {
                    //}
                    //start a thread that waits for a new receiver to join

                    if self.listener.is_some() && self.receivers_number  < MAX_CLIENTS {
                        let listener = self.listener.take().unwrap();
                        self.accept_connection_handler = Some(self.runtime.spawn(async move {listener.accept().await}));
                    }

                    //if thread end -> add new receiver to the list
                    if self.accept_connection_handler.is_some() {
                        if self.accept_connection_handler.as_ref().unwrap().is_finished() {
                            let handle = self.accept_connection_handler.take().unwrap();
                            if let Ok((socket, addr)) = self.runtime.block_on(async { handle.await.unwrap() }) {
                                println!("Accepted connection from {}", addr);
                                let sender_clone = self.sender.clone().unwrap();
                                let mut lock = self.runtime.block_on(async { sender_clone.lock().await });
                                lock.add_receiver(socket);
                                self.receivers_number = lock.number_of_receivers();
                            }

                        }
                    }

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
                       self.runtime.spawn(async move {

                           //image compression
                           let mut compressed_image = compress_image(&image_clone, 25 /*quality*/);
                           let mut compressed_size = compressed_image.len() as u64;

                           //convert image in raw bytes and prepend size
                           let mut packet_payload = compressed_size.to_be_bytes().to_vec();
                           packet_payload.append(&mut compressed_image);

                           //sending fun
                           sender_arc.lock().await.send_all(&packet_payload).await;
                       });

                       //set image as texture after conversion in the appropriate format(ColorImage)
                       app.texture = Some(ctx.load_texture("image_texture", as_color_image(img), Default::default()));
                       //reset timer that control framerate
                       app.timer = Instant::now();
                   }
                    // 5) Se siamo in modalità resize, disegniamo l’overlay
                    if app.resize {
                        portion_selection_ui(ctx, app);  // non cambia stato
                        self.state=Sending;
                    }else{
                        self.state = sender_ui(ctx, app);}
                }

                ConnectReceiver => {
                    //todo choose to remove or keep _abort_to_main_menu
                    let (ip_ready, server_address, _abort_to_main_menu, state) = write_ip_ui(ctx, app, &mut self.tmp_addr);
                    self.state=state;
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
                            img = Some(self.runtime.block_on(async { handle.await.unwrap() }));
                        } else {
                            //image is not yet ready so we put the handle back in the data struct
                            self.get_image_handle = Some(handle);
                        }
                    }

                    //display image one screen
                    if !app.keys.key_pressed("PAUSE") {
                        if let Some(img) = img {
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
                    // Show the portion selection UI overlay
                    portion_selection_ui(ctx, app);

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

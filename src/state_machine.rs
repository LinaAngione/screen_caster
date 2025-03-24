pub mod state{
    use crate::capture::capture::{capture, crop_color_image, screenshot_monitors};
    use crate::network::network::*;
    use crate::state_machine::state::State::*;
    use crate::ui::ui::{key_customization_ui, main_menu_ui, monitor_selection_ui, portion_selection_ui, receiver_ui, sender_ui, write_ip_ui};
    use crate::{MyApp, FRAMERATE, WAIT_FRAME};
    use eframe::epaint::textures::TextureOptions;
    use eframe::epaint::ColorImage;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    use tokio::net::UdpSocket;
    use tokio::runtime::Runtime;
    use tokio::task::JoinHandle;

    #[derive(Ord, PartialOrd, Eq, PartialEq, Clone)]
    pub enum State
    {
        MainMenu,
        MonitorSelection,
        Sending,
        Receiving,
        PortionSelection,
        KeysCustomization,
        SetSocket,
        SetConnection,
    }

    pub struct StateMachine {
        state: State,
        previous_state: State,
        cnt: usize,
        main_menu_img_loaded: bool,
        handle: Option<JoinHandle<(UdpSocket, String)>>,
        runtime: Runtime,
        pending_auto_advance: Option<egui::Id>, //to move to next box while inserting ip address
<<<<<<< HEAD
<<<<<<< HEAD
        is_server: bool,
        server_address: String,
        client_address: String,
        socket: Option<Arc<UdpSocket>>,
        addr_temp: (String, String, String, String, String),
        image_buffer: Arc<Mutex<ColorImage>>,
=======
>>>>>>> parent of 0d9ea81 (correzioni)
=======
>>>>>>> parent of 0d9ea81 (correzioni)
    }

    impl StateMachine {

        pub fn new() -> StateMachine {
            let runtime = Runtime::new().expect("Error creating runtime");
            StateMachine{
                state: MainMenu,
                previous_state: MainMenu,
                cnt: 0,   
                main_menu_img_loaded: false,
                handle: None,
                runtime,
                pending_auto_advance: None,
<<<<<<< HEAD
<<<<<<< HEAD
                is_server: false,
                server_address: get_address(),
                client_address: String::new(),
                socket: None,
                addr_temp: (String::new(), String::new(), String::new(), String::new(), String::new()),
                image_buffer: Arc::new(Mutex::new(ColorImage::default())),
=======
>>>>>>> parent of 0d9ea81 (correzioni)
=======
>>>>>>> parent of 0d9ea81 (correzioni)
            }
        }

        pub fn run(&mut self, ctx:  &egui::Context, app: &mut MyApp) {
            self.previous_state = self.state.clone();

            match &self.state {

                MainMenu => {
                    if !self.main_menu_img_loaded {
                        app.texture = Some(ctx.load_texture("image_texture", app.main_menu_img.as_ref().unwrap().clone(), TextureOptions::LINEAR));
                        self.main_menu_img_loaded = true; //reset on change
                    }
                    
                    self.state = main_menu_ui(ctx, app);
                }

                SetSocket => {
                    self.is_server = true;
                    if self.handle.is_none() {
                        self.handle = Some(self.runtime.spawn(async_establish_connection_server_side(self.server_address.clone())));
                    }
                    else if self.handle.as_ref().unwrap().is_finished(){
                        let handle = self.handle.take().unwrap();
                        let (socket, address) = self.runtime.block_on(async { handle.await.expect("Error establishing connection") });
                        self.socket = Some(Arc::new(socket));
                        self.client_address = address;
                        self.state = Sending;
                    }
                }

                Sending => {

                    if !app.keys.key_pressed("PAUSE")
                        && !app.keys.key_pressed("HIDE")
                        && app.timer.elapsed() >= WAIT_FRAME {

                        //capture, display and send screen image
                        if let Ok(img) = capture(&app.monitor) {
                            //from rgba to ColorImage (compatible with app.texture)
                            let mut color_img = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                            //crop image if necessary
                            if let Some(rect) = app.crop {
                                color_img = crop_color_image(&color_img, rect.min.x as u32, rect.min.y as u32, rect.width() as u32, rect.height() as u32);
                            }
                            //set image as texture
                            app.texture = Some(ctx.load_texture("image_texture", color_img.clone(), TextureOptions::LINEAR));

                            //reset timer that control framerate
                            app.timer = Instant::now();

                            let socket = self.socket.clone().unwrap();
                            let client_addr = self.client_address.clone();

                            // Spawn an asynchronous task to send the image to the peer.
                            self.runtime.spawn(async move {
                                if let Err(e) = send_image(color_img, socket, client_addr).await {
                                    eprintln!("Error sending image: {}", e);
                                }
                            });
                        }
                    }

                    //UI HANDLER
                    self.state = sender_ui(ctx, app);
                }

                SetConnection => {
                    let server_address = write_ip_ui(ctx, app, &mut self.addr_temp);
                    if self.handle.is_none() {
                        if server_address.is_some() {
                            self.server_address = server_address.unwrap();
                            self.handle = Some(self.runtime.spawn(async_establish_connection_client_side(self.server_address.clone())));
                        }
                    }
                    else if self.handle.as_ref().unwrap().is_finished(){
                        let handle = self.handle.take().unwrap();
                        let (socket, _) = self.runtime.block_on(async { handle.await.expect("Error establishing connection") });
                        self.socket = Some(Arc::new(socket));
                        let socket = self.socket.clone().unwrap();
                        let buff = self.image_buffer.clone();
                        self.runtime.spawn(receive_image(socket, buff));
                        self.state = Receiving;
                    }
                }

                Receiving => {

                    //get image from remote server and display it on screen
                    if !app.keys.key_pressed("PAUSE")
                        && !app.keys.key_pressed("HIDE")
                        && app.timer.elapsed() >= WAIT_FRAME {
                        app.texture = Some(ctx.load_texture("image_texture", self.image_buffer.lock().unwrap().clone(), TextureOptions::LINEAR));
                        app.timer = Instant::now();
                    }

                    //UI HANDLER
                    self.state = receiver_ui(ctx, app);
                }

                MonitorSelection => {
                    self.cnt +=1;
                    
                    //make screenshot of each monitor every second to show a preview
                    if self.cnt%FRAMERATE == 0 {
                        app.monitor_preview = screenshot_monitors();
                        self.cnt = 0;
                    }
                    
                    self.state = monitor_selection_ui(ctx, app, app.monitor_preview.clone());
                }

                PortionSelection => {
                    self.state = portion_selection_ui(ctx, app);
                }

                KeysCustomization => {
                    self.state = key_customization_ui(ctx, app);
                }

<<<<<<< HEAD
=======
                SetSocket => {
                    if self.handle.is_none() {
                        self.handle = Some(self.runtime.spawn(async_establish_connection_server_side(self.tx.clone())));
                    }
                    else if self.handle.as_ref().unwrap().is_finished(){
                        app.socket = Some(Arc::new(Mutex::new(self.rx.blocking_recv().expect("tx channel close too soon"))));
                        self.state = Sending;
                    }
                }

                SetConnection => {
                    let state = write_ip_ui(ctx, app);
                    if state == Sending && self.handle.is_none() {
                        println!("ip: {}.{}.{}.{}", app.ip.0, app.ip.1, app.ip.2, app.ip.3);
                        self.handle = Some(self.runtime.spawn(async_establish_connection_client_side(self.tx.clone(), app.formatted_ip(), app.port)));
                    }
                    if self.handle.is_some() && self.handle.as_ref().unwrap().is_finished(){
                        app.socket = Some(Arc::new(Mutex::new(self.rx.blocking_recv().expect("tx channel close too soon"))));
                        self.state = Receiving;
                    }
                }

>>>>>>> parent of 0d9ea81 (correzioni)
            }

            if app.keys.key_pressed("TERMINATE") && self.state != MainMenu {
                self.state = MainMenu;
            }

            if self.state != self.previous_state {
                self.on_state_change(app);
            }
        }

        fn on_state_change(&mut self, app: &mut MyApp) {
            self.main_menu_img_loaded = false;
            self.cnt = 0;
            app.keys.key_reset_all();
            self.pending_auto_advance = None;
        }

        pub fn get_pending_auto_advance(&mut self) -> Option<egui::Id> {
            self.pending_auto_advance
        }
        pub fn set_pending_auto_advance(&mut self, pending_auto_advance: Option<egui::Id>) {
            self.pending_auto_advance = pending_auto_advance;
        }
<<<<<<< HEAD
=======
    }

    async fn async_establish_connection_server_side(tx: Sender<TcpStream>) {
        //to delete
        let local_ip = local_ip().expect("Error getting local IP address").to_string();
        println!("Local IP Address: {}", local_ip);
        let listener = TcpListener::bind(format!("{}:{}", local_ip, DEFAULT_PORT))
            .await
            .expect("Error binding with listener");
        println!("Server listening on {:?}:{}", local_ip, DEFAULT_PORT);
        let (socket, _) = listener.accept().await.expect("Error accepting connection");
        println!("Client connected!");
        tx.send(socket).await.expect("Unexpected behavior");
    }

    async fn async_establish_connection_client_side(tx: Sender<TcpStream>, ip: String, port: u16) {
        let connection = TcpStream::connect(format!("{ip}:{port}"))
            .await
            .expect("Error connecting to socket server");
        println!("Connected to server!");
        tx.send(connection).await.expect("Unexpected behavior");
    }

    async fn async_send_image_to_peer(img: ColorImage, socket: Arc<Mutex<TcpStream>>) -> Result<(), eframe::Error> {
        let buffer = img.as_raw();
        let width = img.width() as u32;
        let height = img.height() as u32;

        // Converti ColorImage in RgbaImage
        let img_rgba = RgbaImage::from_raw(width, height, buffer.to_vec()).unwrap();

        // Comprimi in JPEG
        let mut jpeg_data = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut jpeg_data), 80);
        encoder.encode_image(&DynamicImage::ImageRgba8(img_rgba)).unwrap();

        let size = jpeg_data.len() as u64;

        let mut socket = socket.lock().await;
        socket.write_u64(size).await.unwrap();
        socket.write_all(&jpeg_data).await.unwrap();
        println!("Image sent! Size: {} bytes", size);

        Ok(())
    }



    async fn async_get_image_from_remote(arc: Option<Arc<Mutex<TcpStream>>>) -> ColorImage {
        let binding = arc.unwrap();
        let mut socket = binding.lock().await;

        // Ricevi la dimensione dell'immagine compressa
        let size = socket.read_u64().await.expect("Error reading image size");
        let mut compressed_data = vec![0u8; size as usize];
        socket.read_exact(&mut compressed_data).await.expect("Error reading image data");

        // Decomprimi l'immagine JPEG ricevuta
        let img_rgba = image::load_from_memory(&compressed_data).unwrap().to_rgba8();
        ColorImage::from_rgba_unmultiplied([img_rgba.width() as usize, img_rgba.height() as usize], &img_rgba.into_raw())
    }


    fn screenshot_monitors() -> Vec<ColorImage> {
        let mut screenshots = Vec::new();
        for m in get_monitors() {
            if let Ok(preview) = capture(&m) {
                screenshots.push(ColorImage::from_rgba_unmultiplied(
                    [preview.width() as usize, preview.height() as usize], preview.as_raw()));
            }
        }
        screenshots
>>>>>>> parent of 0d9ea81 (correzioni)
    }

}

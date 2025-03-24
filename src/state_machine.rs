pub mod state{
    use crate::capture::capture::{capture, crop_color_image, screenshot_monitors};
    use crate::network::network::*;
    use crate::quality::quality::Quality;
    use crate::state_machine::state::State::*;
    use crate::ui::ui::{key_customization_ui, main_menu_ui, monitor_selection_ui, portion_selection_ui, receiver_ui, sender_ui, set_socket_ui, waiting_viewers_ui, write_ip_ui};
    use crate::{MyApp, FRAMERATE, WAIT_FRAME};
    use eframe::epaint::textures::TextureOptions;
    use eframe::epaint::ColorImage;
    use std::mem;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use egui::ViewportCommand::Fullscreen;
    use tokio::net::UdpSocket;
    use tokio::runtime::Runtime;
    use tokio::sync::{mpsc, Mutex};
    use tokio::sync::mpsc::{Receiver, Sender};
    use tokio::task::JoinHandle;
    use tokio::time::timeout;

    pub const CLOSE_CONNECTION_CODE: u8 = 22;

    #[derive(Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    pub enum State
    {
        MainMenu,
        MonitorSelection,
        Sending,
        Receiving,
        PortionSelection,
        KeysCustomization,
        SetSocket,
        ClientSideConnection,
        ServerSideConnection,
    }

    #[derive(Clone)]
    pub struct Client {
        address: String,
        quality: Quality,
    }

    impl Client {
        pub fn new (address: String) -> Self {
            Client {
                address,
                quality: Quality::HIGH,
            }
        }

        pub fn get_quality(&self) -> Quality {
            self.quality.clone()
        }

        pub fn get_address(&self) -> String {
            self.address.clone()
        }

        pub fn default() -> Self {
            Client {
                address: "missing address".to_string(),
                quality: Quality::HIGH,
            }
        }

        pub fn is_client(&self) -> bool {
            if self.address == "missing address".to_string() {
                false
            }
            else {
                true
            }
        }
    }

    pub struct StateMachine {
        state: State,
        previous_state: State,
        monitor_count: usize,
        udp_socket_handle: Option<JoinHandle<UdpSocket>>,
        runtime: Runtime,
        pending_auto_advance: Option<egui::Id>, //to move to next box while inserting ip address
        server_address: String,
        client: Client,                         //used by client to represent itself
        clients: Vec<Client>,                   //used by server to keep track of clients connected
        clients_requested: usize,
        client_address_handle: Vec<JoinHandle<String>>,
        socket: Option<Arc<UdpSocket>>,
        addr_temp: (String, String, String, String, String),
        image_buffer: Arc<Mutex<ColorImage>>,
        new_image_ready: Arc<Mutex<bool>>,
        img_id: u32,
        client_msg_handle: Option<JoinHandle<(u8, String)>>,
        server_socket_ready: bool,
        receive_image_handle: Option<JoinHandle<()>>,
        fullscreen: bool,
        quality: Quality,
        shared_quality: Arc<tokio::sync::Mutex<Quality>>,
    }

    impl StateMachine {

        pub fn new() -> StateMachine {
            let (tx, rx) = mpsc::channel(100);
            let runtime = Runtime::new().expect("Error creating runtime");
            StateMachine{
                state: MainMenu,
                previous_state: MainMenu,
                monitor_count: 0,
                udp_socket_handle: None,
                runtime,
                pending_auto_advance: None,
                server_address: get_address(),
                client: Client::default(),
                clients: Vec::new(),
                clients_requested: 1,
                client_address_handle: Vec::new(),
                socket: None,
                addr_temp: (String::new(), String::new(), String::new(), String::new(), String::new()),
                image_buffer: Arc::new(Mutex::new(ColorImage::default())),
                new_image_ready: Arc::new(Mutex::new(false)),
                img_id: 0,
                client_msg_handle: None,
                server_socket_ready: false,
                receive_image_handle: None,
                fullscreen: false,
                quality: Quality::HIGH,
                shared_quality: Arc::new(tokio::sync::Mutex::new(Quality::HIGH)),
            }
        }

        pub fn set_to_default(&mut self) {
            self.state = MainMenu;
            self.previous_state = MainMenu;
            self.monitor_count = 0;
            self.udp_socket_handle = None;
            self.pending_auto_advance = None;
            self.server_address = get_address();
            self.client = Client::default();
            self.clients.clear();
            self.clients_requested = 1;
            self.client_address_handle.clear();
            self.socket = None;
            self.addr_temp = (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            );
            if let Ok(mut img_buf) = self.image_buffer.lock() {
                *img_buf = ColorImage::default();
            }
            if let Ok(mut new_img) = self.new_image_ready.lock() {
                *new_img = false;
            }
            self.img_id = 0;
            self.client_msg_handle = None;
            self.server_socket_ready = false;
            self.receive_image_handle = None;
            self.fullscreen = false;
            self.quality = Quality::HIGH;
            {
                let mut shared = self.shared_quality.blocking_lock();
                *shared = Quality::HIGH;
            }
        }

        pub fn run(&mut self, ctx:  &egui::Context, app: &mut MyApp) {
            
            self.previous_state = self.state.clone();
            
            let s = &self.state;
            match s {

                MainMenu => {
                    self.set_to_default();
                    self.state = main_menu_ui(ctx);
                }

                SetSocket => {
                    if self.server_socket_ready == false {
                        self.server_address = get_address();
                        if self.udp_socket_handle.is_none() {
                            self.udp_socket_handle = Some(self.runtime.spawn(async_set_socket(self.server_address.clone())));
                        }
                        else if self.udp_socket_handle.as_ref().unwrap().is_finished(){
                            let handle = self.udp_socket_handle.take().unwrap();
                            let socket = self.runtime.block_on(async { handle.await.expect("Error establishing connection") });
                            self.socket = Some(Arc::new(socket));
                            self.server_socket_ready = true;
                        }
                    }
                    self.state = set_socket_ui(ctx, self.server_socket_ready);
                }

                ServerSideConnection => {
                    //need to add a thread to connect a client
                    if self.clients_requested > self.clients.len() + self.client_address_handle.len() {
                        println!("New client slot");
                        let socket = self.socket.clone().unwrap();
                        self.client_address_handle.push(self.runtime.spawn(async_establish_connection_server_side(socket)));
                    }
                    for i in 0..self.client_address_handle.len() {
                        if self.client_address_handle.get(i).is_some() && self.client_address_handle.get(i).unwrap().is_finished() {
                            let h = self.client_address_handle.swap_remove(i);
                            let address = self.runtime.block_on(async {h.await.expect("Error establishing connection")});
                            self.clients.push(Client::new(address));
                            println!("Client connected");
                        }
                    }

                    if self.clients.len() >= self.clients_requested {
                        self.state = Sending;
                    }

                    if waiting_viewers_ui(ctx, &mut self.clients_requested, &self.clients) == MainMenu {
                        self.state = MainMenu;
                        //remove pending connection attempts
                        for h in &self.client_address_handle {
                            h.abort();
                        }
                        self.client_address_handle.clear();
                        self.socket = None;
                        self.udp_socket_handle = None;
                    }

                    if let Some(socket) = self.socket.clone(){
                        self.runtime.spawn(send_keep_alive(socket, self.clients.clone()));
                    }

                }

                Sending => {
                    //dynamic resolution handling
                    if self.client_msg_handle.is_none() {
                        let socket = self.socket.clone().unwrap();
                        self.client_msg_handle = Some(self.runtime.spawn(client_msg(socket)));
                    }

                    if self.client_msg_handle.as_ref().unwrap().is_finished() {
                        let h = mem::take(&mut self.client_msg_handle).unwrap();
                        let tuple = self.runtime.block_on(async {
                            match timeout(Duration::from_millis(10), h).await {
                                Ok(Ok(result)) => Some(result),
                                _ => {
                                    None
                                },
                            }
                        });
                        if let Some(tuple) = tuple {
                            let (quality, address) = tuple;
                            if quality == CLOSE_CONNECTION_CODE {
                                self.clients.retain(|c| {c.address != address});
                                self.clients_requested -= 1;
                            }
                            else if let Some(c) = self.clients.iter_mut().find(|c| {*c.address == address}){
                                c.quality = Quality::from(quality);
                            }
                        }
                        self.client_msg_handle = None;
                    }

                    if !app.keys.key_pressed("PAUSE")
                        && !app.keys.key_pressed("HIDE")
                        && app.timer.elapsed() >= WAIT_FRAME {

                        //capture, display and send screen image
                        if let Ok(img) = capture(&app.monitor) {
                            //from rgba to ColorImage (compatible with app.texture)
                            let mut color_img = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                            //crop image if necessary to previously selected area
                            if let Some(rect) = app.crop {
                                color_img = crop_color_image(&color_img, rect.min.x as u32, rect.min.y as u32, rect.width() as u32, rect.height() as u32);
                            }


                            //set image as texture
                            app.texture = Some(ctx.load_texture("image_texture", color_img.clone(), TextureOptions::LINEAR));
                            //reset timer that control framerate
                            app.timer = Instant::now();

                            let socket = self.socket.clone().unwrap();
                            let clients = self.clients.clone();
                            let img_id = self.img_id;
                            self.img_id += 1;

                            // Spawn an asynchronous task to send the image to the peer.
                            let arc = app.socket.clone();
                            self.runtime.spawn(async move {
                                if let Err(e) = send_image(color_img, socket, clients, img_id).await {
                                    eprintln!("Error sending image: {}", e);
                                }
                            });
                        }
                    }
                    //UI HANDLER
                    self.state = sender_ui(ctx, app);
                    if self.clients.is_empty() {
                        self.state = MainMenu;
                        self.clients_requested = 1;
                    }
                }

                ClientSideConnection => {
                    let (server_address, abort_to_main_menu) = write_ip_ui(ctx, app, &mut self.addr_temp);
                    if self.udp_socket_handle.is_none() {
                        if server_address.is_some() {
                            self.server_address = server_address.unwrap();
                            self.udp_socket_handle = Some(self.runtime.spawn(async_establish_connection_client_side(self.server_address.clone())));
                        }
                    }
                    else if self.udp_socket_handle.as_ref().unwrap().is_finished(){
                        let handle = self.udp_socket_handle.take().unwrap();
                        let socket = self.runtime.block_on(async { handle.await.expect("Error establishing connection") });
                        self.client.address = socket.local_addr().unwrap().to_string();
                        self.socket = Some(Arc::new(socket));
                        let socket = self.socket.clone().unwrap();
                        let buff = self.image_buffer.clone();
                        let flag = self.new_image_ready.clone();
                        let server_addr = self.server_address.clone();
                        self.receive_image_handle = Some(self.runtime.spawn(receive_image(socket, buff, flag, server_addr, self.shared_quality.clone())));
                        self.state = Receiving;
                    }

                    if abort_to_main_menu {
                        self.server_address = "".to_string();
                        self.udp_socket_handle = None;
                        self.state = MainMenu;
                        if self.receive_image_handle.is_some() {
                            self.receive_image_handle.take().unwrap().abort();
                        }
                    }
                }

                Receiving => {
                    //get image from remote server and display it on screen
                    if !app.keys.key_pressed("PAUSE") && !app.keys.key_pressed("HIDE") && *self.new_image_ready.lock().unwrap() {
                        app.texture = Some(ctx.load_texture("image_texture", self.image_buffer.lock().unwrap().clone(), TextureOptions::LINEAR));
                        *self.new_image_ready.lock().unwrap() = false;
                        app.timer = Instant::now();
                    }

                    //UI HANDLER
                    self.state = self.runtime.block_on(receiver_ui(ctx, app, &mut self.fullscreen, &mut self.quality, self.shared_quality.clone()));

                    //server is not sending images anymore
                    let h = self.receive_image_handle.take().unwrap();
                    if h.is_finished() {
                        self.state = MainMenu;
                    }
                    else {
                        self.receive_image_handle = Some(h);
                    }

                }

                MonitorSelection => {
                    self.monitor_count +=1;
                    
                    //make screenshot of each monitor every second to show a preview
                    if self.monitor_count %FRAMERATE == 0 {
                        app.monitor_preview = screenshot_monitors();
                        self.monitor_count = 0;
                    }
                    
                    self.state = monitor_selection_ui(ctx, app, app.monitor_preview.clone(), self.socket.is_some());
                }

                PortionSelection => {
                    self.state = portion_selection_ui(ctx, app);
                }

                KeysCustomization => {
                    self.state = key_customization_ui(ctx, app);
                }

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

            }

            if app.keys.key_pressed("TERMINATE") && self.state != MainMenu {
                self.state = MainMenu;
            }

            if self.state != self.previous_state {
                self.on_state_change(app, ctx);
            }
            if app.keys.key_pressed("HIDE") {

                let width = 800;
                let height = 600;
                let white_pixel = [255, 255, 255, 255]; // Colore bianco (RGBA)

                // Creazione dell'immagine bianca
                let white_image_data: Vec<u8> = vec![white_pixel; width * height]
                    .into_iter()
                    .flat_map(|pixel| pixel.to_vec()) // Converti da [u8; 4] a Vec<u8>
                    .collect();

                let color_img = ColorImage::from_rgba_unmultiplied([width, height], &white_image_data);

                // Visualizza l'immagine bianca sul server
                app.texture = Some(ctx.load_texture("image_texture", color_img.clone(), TextureOptions::LINEAR));

                // Recupera il socket e l'indirizzo del client
                if let Some(socket) = &self.socket {
                    let client_addr = self.client.get_address();
                    let img_id = self.img_id;
                    self.img_id += 1;



                    // Invia l'immagine bianca al client usando la funzione esistente `send_image`
                    let socket_clone = Arc::clone(socket);
                    self.runtime.spawn(async move {
                        if let Err(e) = send_image(color_img, socket_clone, client_addr, img_id).await {
                            eprintln!(" [SERVER] Errore nell'invio dell'immagine bianca: {}", e);
                        }
                    });

                    // Resetta il timer per evitare invii continui
                    app.timer = Instant::now();
                } else {
                    eprintln!(" [SERVER] Nessun socket disponibile per inviare l'immagine!");
                }
            }


        }

        fn on_state_change(&mut self, app: &mut MyApp, ctx: &egui::Context) {
            self.monitor_count = 0;
            app.keys.key_reset_all();
            self.pending_auto_advance = None;
            self.server_socket_ready = false;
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


    impl Drop for StateMachine {
        fn drop(&mut self) {
            //client signal to server its disconnection
            if self.client.is_client() {
                let socket = self.socket.clone().unwrap();
                let server_addr = self.server_address.clone();
                self.runtime.block_on(async { async_client_close_connection(socket, server_addr).await })
            };
        }
    }


}

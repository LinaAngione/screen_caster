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

    pub const RESOLUTION_LOW_LIMIT:f32 = 0.4;
    pub const DELTA_RES:f32 = 0.2;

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
        is_server: bool,
        server_address: String,
        client_address: String,
        socket: Option<Arc<UdpSocket>>,
        addr_temp: (String, String, String, String, String),
        image_buffer: Arc<Mutex<ColorImage>>,
        new_image_ready: Arc<Mutex<bool>>,
        img_id: u32,
        client_msg_handle: Option<JoinHandle<()>>,
        resolution: f32,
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
                is_server: false,
                server_address: get_address(),
                client_address: String::new(),
                socket: None,
                addr_temp: (String::new(), String::new(), String::new(), String::new(), String::new()),
                image_buffer: Arc::new(Mutex::new(ColorImage::default())),
                new_image_ready: Arc::new(Mutex::new(false)),
                img_id: 0,
                client_msg_handle: None,
                resolution: 1.0,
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
                    //dynamic resolution handling
                    if self.client_msg_handle.is_none() {
                        let socket = self.socket.clone().unwrap();
                        self.client_msg_handle = Some(self.runtime.spawn(client_msg(socket)));
                    }
                    if self.client_msg_handle.as_ref().unwrap().is_finished() && self.resolution > RESOLUTION_LOW_LIMIT {
                        println!("Lowering resolution");
                        self.resolution -= DELTA_RES;
                        self.client_msg_handle = None;
                    }


                    if !app.keys.key_pressed("PAUSE")
                        && !app.keys.key_pressed("HIDE")
                        && app.timer.elapsed() >= WAIT_FRAME {

                        //capture, display and send screen image
                        if let Ok(img) = capture(&app.monitor, self.resolution) {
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
                            let img_id = self.img_id;
                            self.img_id += 1;

                            // Spawn an asynchronous task to send the image to the peer.
                            self.runtime.spawn(async move {
                                if let Err(e) = send_image(color_img, socket, client_addr, img_id).await {
                                    eprintln!("Error sending image: {}", e);
                                }
                            });
                        }
                    }
                    self.is_server = true;
                    //UI HANDLER
                    self.state = sender_ui(ctx, app,self.is_server);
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
                        let flag = self.new_image_ready.clone();
                        let server_addr = self.server_address.clone();
                        self.runtime.spawn(receive_image(socket, buff, flag, server_addr));
                        self.state = Receiving;
                    }
                }

                Receiving => {

                    //get image from remote server and display it on screen
                    if !app.keys.key_pressed("PAUSE") && !app.keys.key_pressed("HIDE") && *self.new_image_ready.lock().unwrap() {

                        app.texture = Some(ctx.load_texture("image_texture", self.image_buffer.lock().unwrap().clone(), TextureOptions::LINEAR));
                        *self.new_image_ready.lock().unwrap() = false;
                        //println!("elapsed {:?}", app.timer.elapsed());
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
                    
                    self.state = monitor_selection_ui(ctx, app, app.monitor_preview.clone(), self.socket.is_some());
                }

                PortionSelection => {
                    self.state = portion_selection_ui(ctx, app,self.is_server);
                }

                KeysCustomization => {
                    self.state = key_customization_ui(ctx, app);
                }

            }

            if app.keys.key_pressed("TERMINATE") && self.state != MainMenu {
                self.state = MainMenu;
            }

            if self.state != self.previous_state {
                self.on_state_change(app);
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
                    let client_addr = self.client_address.clone();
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
        pub fn is_server(&mut self) -> bool {
            self.is_server
        }
    }

}

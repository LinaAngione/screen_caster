pub mod ui {
    use std::sync::MutexGuard;
use std::time::Duration;
    use device_query::{DeviceQuery, DeviceState};
    use crate::capture::capture::get_monitors;
    use crate::network::network::{Receiver, MAX_CLIENTS};
    use crate::state_handler::state::State::*;
    use crate::state_handler::state::{State};
    use crate::{MouseDragHandler, MyApp};
    use eframe::epaint::textures::TextureOptions;
    use egui::load::SizedTexture;
    use egui::ViewportCommand::Fullscreen;
    use egui::{Button, Color32, ColorImage, Context, CornerRadius, Image, ImageButton, Pos2, Rect, RichText, Stroke, LayerId, Order, Id, StrokeKind, PointerButton, TextureId, Vec2};
    use egui::accesskit::Role::Main;
    use crate::quality::quality::Quality;

    const TOP_PANEL_HEIGHT: f32 = 40.0;
    const SIDE_PANEL_WIDTH: f32 = 85.0;

    pub fn main_menu_ui(ctx: &Context,app: &mut MyApp) -> State {
        let mut next_state = MainMenu;

        if(app.escape==true){

            //esci dall'appl
            app.escape=false;

        }

        app.escape=false;
        egui::SidePanel::left("buttons")
            .exact_width(SIDE_PANEL_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                if ui.add(Button::new("STREAM")).clicked() {
                    next_state = MonitorSelection
                }
                ui.add_space(8.0);
                if ui.add(Button::new("VIEW")).clicked() {
                    next_state = ConnectReceiver
                }
                ui.add_space(8.0);
                if ui.add(Button::new("CHANGE\nHOTKEYS")).clicked() {
                    next_state = KeysCustomization
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.heading(RichText::new(" EZ STREAM").size(ui.available_width() * 0.13))

            })
        });

        next_state
    }



    pub fn sender_ui(ctx: &Context, app: &mut MyApp) -> State {
        let mut next_state = Sending;

        if app.fullscreen {

            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    if let Some(texture) = &app.texture {
                        let size = texture.size_vec2();
                        let scale = Vec2::new(ctx.screen_rect().width() / size.x, ctx.screen_rect().height() / size.y);
                        ui.image(texture);
                    }
                });
            });
            if(app.escape==true){
                next_state=Sending;
                app.fullscreen=false;
                app.escape=false;
            }

        }
        else if(app.escape==true){
            next_state=MonitorSelection;
            app.escape=false;
            app.fullscreen=false;
            app.resize=false;

        }
        else if app.crop.is_some() { //siamo in resize
            egui::TopBottomPanel::top("clear_crop_panel")
                .resizable(false)
                .exact_height(40.0)
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        if ui.button("BACK").clicked() {
                            println!("Rimozione crop manuale");
                            app.crop = None;
                            app.resize=false;
                            app.fullscreen=false;
                            app.escape=false;
                            next_state=Sending;
                        }
                    });
                });

        }

        else {
            //handle hotkeys
            //app.keys.update_keys_on_press(ctx);
            egui::TopBottomPanel::top("title")
                .exact_height(TOP_PANEL_HEIGHT)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(8.0);
                    ui.heading("STREAMING");
                });

            egui::SidePanel::left("buttons")
                .exact_width(SIDE_PANEL_WIDTH)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(8.0);
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::YELLOW;

                    if ui.add(Button::new("RESIZE")).clicked() {
                        app.drag = MouseDragHandler::default();
                        app.resize=true;
                        app.fullscreen=false;
                        app.escape=false;
                        //portion_selection_ui(ctx, app);
                    }
                    ui.add_space(8.0);
                    if ui.button("FULL SIZE").clicked() {
                        app.crop = None;
                        app.fullscreen = true;
                        app.resize=false;
                        app.escape=false;
                        println!("app.fullscreen è: {}",app.fullscreen)
                    }

                    ui.add_space(8.0);
                    if ui.add(Button::new("MAIN MENU")).clicked() {
                        next_state = MainMenu;
                    }
                });
        }
        video_ui(ctx, app);


        next_state
    }

    pub fn receiver_ui(ctx: &Context, app: &mut MyApp, fullscreen: &mut bool, quality: &mut Quality) -> State {
        let mut next_state = Receiving;

        //handle hotkeys
        // app.keys.update_keys_on_press(ctx);

        //toggle fullscreen
        if app.fullscreen {
            /**fullscreen = !fullscreen.clone();
                                    ctx.send_viewport_cmd(Fullscreen(*fullscreen));*/
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    if let Some(texture) = &app.texture {
                        let size = texture.size_vec2();
                        ui.image(texture);
                    }
                });
            });
        }
        else if(app.escape){
            next_state=ConnectReceiver;
            app.escape=false;
        }
        else if !*fullscreen {
            egui::TopBottomPanel::top("title")
                .exact_height(TOP_PANEL_HEIGHT)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(8.0);
                    ui.heading("VIEW");
                });

            egui::SidePanel::left("buttons")
                .exact_width(SIDE_PANEL_WIDTH * 1.3)
                .resizable(false)
                .show(ctx, |ui| {

                    ui.add_space(8.0);
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                    if ui.add(Button::new("MAIN MENU")).clicked() {
                        next_state = MainMenu;
                    }


                    ui.add_space(8.0);
                    egui::ComboBox::from_label("QUALITY")
                        .width(2.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(quality, Quality::HIGH, "HIGH");
                            ui.selectable_value(quality, Quality::MED, "MID").clicked();
                            ui.selectable_value(quality, Quality::LOW, "LOW").clicked();
                        });
                });
        }

        video_ui(ctx, app);
        next_state
    }

    pub fn monitor_selection_ui(ctx: &Context, app: &mut MyApp, screenshots: Vec<ColorImage>) -> State {
        let mut next_state = MonitorSelection;

        if(app.escape){
            next_state=MainMenu;
            app.escape=false;
        }
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT * 2.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.heading("MONITOR SELECTION");
                ui.add_space(4.0);
                ui.heading("click the monitor you want to show")
            });

        egui::SidePanel::left("buttons")
            .exact_width(SIDE_PANEL_WIDTH * 0.8)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::RED;
                if ui.add(Button::new("MAIN MENU")).clicked() {
                    next_state = MainMenu;
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let n: f32 = get_monitors().len() as f32;
                let available = ui.available_size();

                let mut cnt = 0;
                for s in screenshots {
                    let texture = ctx.load_texture(format!("{}", cnt), s, TextureOptions::LINEAR);
                    let tex_size = texture.size();
                    let tex_size_f32 = (tex_size[0] as f32, tex_size[1] as f32);
                    let scale_x = available[0] / tex_size_f32.0;
                    let scale_y = available[1] / tex_size_f32.1;
                    let scale = scale_x.min(scale_y);
                    let scaled_size = (tex_size_f32.0 * scale / n, tex_size_f32.1 * scale / n);
                    if ui.add(ImageButton::new(SizedTexture::new(texture.id(), scaled_size))).clicked(){
                        app.monitor = get_monitors().into_iter().nth(cnt).unwrap();
                        next_state = SetUpSender;
                    }
                    cnt += 1;
                }
            })
        });
        next_state
    }

    pub fn portion_selection_ui(ctx: &Context, app: &mut MyApp)->State {
        let mut next_state = Sending;

        if(app.escape==true){

            next_state=Sending;
            app.resize=false;
            app.crop=None;
            app.escape=false;

        }

        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT * 1.8)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(1.0);
                    if ui.add(Button::new("BACK")).clicked(){
                        app.resize=false;
                        app.escape=false;
                        app.fullscreen=false;
                    };
                    ui.add_space(2.0);
                    ui.heading("RESIZE AREA SHOWN");

                });
                ui.add_space(4.0);
                ui.heading("drag with your mouse to select the area")
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.centered_and_justified(|ui| {
                if let Some(ref mut texture) = &mut app.texture {
                    let available = ui.available_size();
                    let tex_size = texture.size_vec2();
                    let scale = (available.x / tex_size.x).min(available.y / tex_size.y);
                    let display_size = tex_size * scale;
                    let offset = Pos2::new(
                        (available.x - display_size.x) / 2.0,
                        (available.y - display_size.y) / 2.0,
                    );


                    let mut sx1 = 0.0;
                    let mut sx2 = 0.0;
                    let mut sy1 = 0.0;
                    let mut sy2 = 0.0;
                    let mut square_renderable = false;
                    ctx.input(|i| {
                        if i.pointer.button_pressed(PointerButton::Primary) {
                            if let Some(pos) = i.pointer.press_origin() {
                                app.drag.pressed = true;
                                app.drag.start_pos = pos;
                            } else {
                                // Non iniziare il drag se non abbiamo un punto valido
                                app.drag.pressed = false;
                                return;
                            }
                        }

                        if app.drag.pressed == true {

                            //square highlighter of crop area handling
                            if let Some(s) = i.pointer.press_origin() {
                                if let Some(f) = i.pointer.latest_pos() {
                                    square_renderable = true;
                                    sx1 = s.x;
                                    sy1 = s.y;
                                    sx2 = f.x;
                                    sy2 = f.y;
                                }
                            }

                            if i.pointer.button_released(egui::PointerButton::Primary) {
                                println!("Rilevato rilascio del mouse!");

                                app.drag.end_pos = i.pointer.latest_pos().unwrap_or(app.drag.start_pos);

                                // Funzione di conversione
                                let to_img = |p: Pos2| {
                                    // sottraiamo l’offset e dividiamo per scale
                                    let delta = p - offset;
                                    Pos2::new((delta.x / scale).clamp(0.0, tex_size.x),
                                              (delta.y / scale).clamp(0.0, tex_size.y))
                                };

                                let p1 = to_img(app.drag.start_pos);
                                let p2 = to_img(app.drag.end_pos);

                                // Retta in alto-sinistra e basso-dx
                                let x1 = p1.x.min(p2.x);
                                let y1 = p1.y.min(p2.y);
                                let x2 = p1.x.max(p2.x);
                                let y2 = p1.y.max(p2.y);

                                // Applichiamo una dimensione minima di 5px
                                if x2 - x1 > 5.0 && y2 - y1 > 5.0 {
                                    app.crop = Some(Rect::from_min_max(
                                        Pos2::new(x1, y1),
                                        Pos2::new(x2, y2),
                                    ));
                                    println!(" crop impostato su {:?}", app.crop);
                                } else {
                                    println!(" crop troppo piccolo: w={} h={}", x2 - x1, y2 - y1);
                                }

                                println!("Crop: {:?}", app.crop);
                                println!("Invio porzione: x={}, y={}", x1, y1);
                                app.drag.pressed = false;
                                // app.resize=false;

                            }
                        }
                    });

                    ui.add_sized(display_size, Image::from_texture(
                        SizedTexture::new(texture.id(), display_size)));

                    //square highlighter of crop area handling
                    if app.drag.pressed {
                        if sx1 > sx2 {
                            std::mem::swap(&mut sx1, &mut sx2);
                        }
                        if sy1 > sy2 {
                            std::mem::swap(&mut sy1, &mut sy2);
                        }
                        if sx2 - sx1 > 8.0 && sy2 - sy1 > 8.0 {
                            let rect = Rect::from_points(&[Pos2::new(sx1,sy1), Pos2::new(sx2,sy2)]);
                            ui.put(rect, Button::new("")
                                .corner_radius(CornerRadius::ZERO)
                                .stroke(Stroke::new(2.0, Color32::DARK_GRAY))
                                .fill(Color32::from_rgba_unmultiplied(160, 160, 160, 20)));
                        }
                    }
                }
            });
        });
        ctx.request_repaint();
        next_state
    }


    pub fn key_customization_ui(ctx: &Context, app: &mut MyApp) -> State{
        let mut next_state = KeysCustomization;
        if(app.escape==true){

            next_state=MainMenu;
            app.escape=false;

        }
        egui::TopBottomPanel::top("top_panel")
            .exact_height(TOP_PANEL_HEIGHT)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(1.0);
                    if ui.add(Button::new("MAIN MENU")).clicked() {
                        next_state = MainMenu;
                    };
                    ui.add_space(2.0);
                    ui.heading("CUSTOMIZE YOUR HOTKEYS");
                });

            });

        egui::CentralPanel::default().show(ctx, |ui| {
            match app.changing_keys.clone() {
                None => {
                    //app.keys.iter().sort_by(|(k1, _, _), (k2, _, _)| {k1.len().cmp(&k2.len())});
                    let mut max_width = None;
                    for k in app.keys.iter() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            //let kc = k.clone();
                            //let vc = v.clone();
                            if ui.add(Button::new("Change")).clicked() {
                                app.changing_keys = Some((k.name().clone(), k.key().clone()));
                            }
                            ui.add_space(2.0);
                            let w =
                                if max_width.is_none() {
                                    max_width = Some(ui.heading(k.name().clone()).rect.width());
                                    max_width.unwrap()
                                }
                                else {
                                    ui.heading(k.name().clone()).rect.width()
                                };
                            ui.add_space(max_width.unwrap() * 3.0 - w);
                            let keycode = app
                                .keys
                                .get_keycode_for_hotkey(k.key().clone())
                                .map(|kc| format!("{:?}", kc))
                                .unwrap_or_else(|| "-".to_string());
                            ui.heading(keycode);

                        });
                    }
                }

                Some((name, hotkey)) => {
                    ui.centered_and_justified(|ui| {
                        ui.heading("Press any key...");
                    });
                    // Provo a leggere il primo Keycode premuto
                    let device = DeviceState::new();
                    let keys = device.get_keys();
                    if !keys.is_empty() {
                        // Prendo il primo tasto che trovo
                        let new_code = keys[0].clone();

                        // Faccio il rebind nella key handler
                        app.keys.rebind(hotkey.clone(), new_code.clone());

                        // 3.3) Aggiorna anche la shared_map per il thread
                        {
                            let mut km = app.shared_map.lock().unwrap();
                            km.retain(|_, v| v != &hotkey);
                            km.insert(new_code, hotkey.clone());
                        }

                        // Esco dalla modalità cambia
                        app.changing_keys = None;
                    }
                }
            }
        });

        next_state
    }


    fn video_ui(ctx: &Context, app: &mut MyApp) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.centered_and_justified(|ui| {
                if let Some(texture) = &app.texture {
                    if texture.size()[0] <= 0 || texture.size()[1] <= 0 {
                        return;
                    }
                    let tex_size = texture.size();
                    let tex_size_f32 = (tex_size[0] as f32, tex_size[1] as f32);
                    let available = ui.available_size();

                    let scale_x = available[0] / tex_size_f32.0;
                    let scale_y = available[1] / tex_size_f32.1;

                    let scale = scale_x.min(scale_y);
                    let scaled_size = (tex_size_f32.0 * scale, tex_size_f32.1 * scale);


                    ui.add_sized(scaled_size, Image::from_texture(
                        SizedTexture::new(texture.id(), scaled_size)));
                }
            });
        });
    }

    /// Remove leading zeros from the given IP segment.
    /// If the segment becomes empty after trimming, return "0".
    fn remove_leading_zeros(segment: &str) -> String {
        let trimmed = segment.trim_start_matches('0');
        if trimmed.is_empty() {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    }

    /// Sanitize the IP segment:
    /// - Remove non-digit characters.
    /// - Limit the segment to at most 3 characters.
    fn sanitize_ip_segment(segment: &mut String) {
        segment.retain(|c| c.is_ascii_digit());
        if segment.len() > 3 {
            segment.truncate(3);
        }
    }

    /// Sanitize the port:
    /// - Remove non-digit characters.
    fn sanitize_port_segment(segment: &mut String) {
        segment.retain(|c| c.is_ascii_digit());
    }

    /// Displays the UI for entering an IP address.
    /// - Each IP segment accepts up to 3 digits.
    /// - Non-digit characters are filtered out.
    /// - When a segment reaches 3 digits, auto-advance is scheduled for the next frame.
    /// - When "ENTER" is clicked, leading zeros are removed from each segment.
    pub fn write_ip_ui(ctx: &Context, app: &mut MyApp, addr: &mut (String, String, String, String, String)) -> (bool, Option<String>, bool,State) {
        let mut next_state=ConnectReceiver;
        let mut inserted_addr = None;
        app.keys.update_keys_on_press(ctx, &app.hotkey_receiver);
        let mut abort = false;
        let mut enter_pressed = false;

        if(app.escape){

            next_state=MainMenu;
            app.escape=false;

        }
        // Top panel with title and subtitle.
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT + 30.0) // Increased height for two lines.
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.heading("IP ADDRESS");
                ui.add_space(4.0);
                ui.label("Write the IP address of the computer you want to stream");
            });

        egui::SidePanel::left("buttons")
            .exact_width(SIDE_PANEL_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::YELLOW;
                ui.add_space(8.0);
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                ui.add_space(8.0);
                if ui.add(Button::new("MAIN MENU")).clicked() {
                    //abort = true;
                    next_state=MainMenu;
                }
            });

        // Central panel with IP input fields and the ENTER button.
        egui::CentralPanel::default().show(ctx, |ui| {
            // Use a vertical layout to place the label above the text boxes and the ENTER button below.
            ui.vertical_centered(|ui| {
                ui.add_space(50.0);

                // Label "IP address:" above the text boxes (aligned left).
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.label("IP ADDRESS:");
                    });
                });

                ui.add_space(8.0);

                // Horizontal layout for IP segments.
                ui.horizontal(|ui| {
                    let field_width = ui.available_width() / 10.0; // Adjust as needed.

                    // Create persistent IDs for each IP segment.
                    let ip0_id = ui.make_persistent_id("ip0");
                    let ip1_id = ui.make_persistent_id("ip1");
                    let ip2_id = ui.make_persistent_id("ip2");
                    let ip3_id = ui.make_persistent_id("ip3");

                    // Process first IP segment.
                    let resp0 = ui.add(
                        egui::TextEdit::singleline(&mut addr.0)
                            .desired_width(field_width)
                            .id(ip0_id),
                    );
                    sanitize_ip_segment(&mut addr.0);

                    ui.label(".");

                    // Process second IP segment.
                    let resp1 = ui.add(
                        egui::TextEdit::singleline(&mut addr.1)
                            .desired_width(field_width)
                            .id(ip1_id),
                    );
                    sanitize_ip_segment(&mut addr.1);

                    ui.label(".");

                    // Process third IP segment.
                    let resp2 = ui.add(
                        egui::TextEdit::singleline(&mut addr.2)
                            .desired_width(field_width)
                            .id(ip2_id),
                    );
                    sanitize_ip_segment(&mut addr.2);

                    ui.label(".");

                    // Process fourth IP segment.
                    ui.add(
                        egui::TextEdit::singleline(&mut addr.3)
                            .desired_width(field_width)
                            .id(ip3_id),
                    );
                    sanitize_ip_segment(&mut addr.3);
                });

                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.label("PORT:");
                    });
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let field_width = ui.available_width() / 10.0; // Adjust as needed.
                    let port_id = ui.make_persistent_id("port");

                    ui.add(
                        egui::TextEdit::singleline(&mut addr.4)
                            .desired_width(field_width)
                            .id(port_id),
                    );
                    ui.label("   port should be between 2000 and 10000");
                    sanitize_port_segment(&mut addr.4);
                });

                ui.add_space(8.0);

                // Centered horizontal layout for the ENTER button below the IP boxes.
                ui.horizontal(|ui| {
                    if ui.button("ENTER").clicked() {
                        // Remove leading zeros from each IP segment.
                        addr.0 = remove_leading_zeros(&addr.0);
                        addr.1 = remove_leading_zeros(&addr.1);
                        addr.2 = remove_leading_zeros(&addr.2);
                        addr.3 = remove_leading_zeros(&addr.3);
                        inserted_addr = Some(format!("{}.{}.{}.{}:{}", addr.0, addr.1, addr.2, addr.3, addr.4));
                        enter_pressed = true;
                    }
                })
            });
        });
        (enter_pressed, inserted_addr, abort,next_state)
    }

    /*
        pub fn waiting_viewers_ui(ctx: &Context, viewers_num: &mut usize, connected: &Vec<Receiver>) -> State {

            let mut next_state = ServerSideConnection;

            // Top panel with title and subtitle.
            egui::TopBottomPanel::top("title")
                .exact_height(TOP_PANEL_HEIGHT + 30.0) // Increased height for two lines.
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(8.0);
                    ui.heading("CONNECTING TO VIEWERS");
                    ui.add_space(4.0);
                    ui.label("Wait for viewers to log in");
                });

            egui::SidePanel::left("buttons")
                .exact_width(SIDE_PANEL_WIDTH)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::YELLOW;
                    ui.add_space(8.0);
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                    ui.add_space(8.0);
                    if ui.add(Button::new("MAIN MENU")).clicked() {
                        next_state = MainMenu;
                    }
                });

            // Central panel with "Add Viewer" button.
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(16.0);
                for i in 0..*viewers_num {
                    if let Some(address) = connected.iter().nth(i) {
                        ui.label(format!("connected to {}", address.get_address()));
                        ui.add_space(8.0);
                    }
                    else {
                        ui.label("waiting ...");
                        ui.add_space(8.0);
                    }
                }
                ui.add_space(8.0);
                if ui.button("Add Viewer").clicked() && *viewers_num < MAX_CLIENTS {
                    *viewers_num += 1;
                }
                ui.add_space(8.0);
                if ui.button("Remove Viewer").clicked() && *viewers_num > 1 {
                    *viewers_num -= 1;
                }
            });

            next_state
        }
    */
    pub fn set_socket_ui(ctx: &Context, ready: bool,app: &mut MyApp) -> State {

        let mut next_state = SetUpSender;
        if(app.escape==true){
            next_state=MonitorSelection;
            app.escape=false;
        }
        // Top panel with title and subtitle.
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT + 30.0) // Increased height for two lines.
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.heading("SETTING UP SERVER");
                ui.add_space(4.0);
                ui.label("Please wait for server to set up");
            });

        egui::SidePanel::left("buttons")
            .exact_width(SIDE_PANEL_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                ui.add_space(8.0);
                if ui.add(Button::new("MAIN MENU")).clicked() {
                    next_state = MainMenu;
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(16.0);
            if ready {
                ui.heading("SERVER READY");
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::GREEN;
                ui.add_space(8.0);
                if ui.add(Button::new("CONTINUE")).clicked() {
                    next_state = Sending;
                }
            }
            else {
                ui.heading("Waiting for server set up ...");
            }

        });



        next_state
    }


}
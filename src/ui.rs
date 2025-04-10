pub mod ui {
    use crate::capture::capture::get_monitors;
    use crate::network::network::Quality;
    use crate::state_handler::state::State;
    use crate::state_handler::state::State::*;
    use crate::{MouseDragHandler, MyApp};
    use eframe::epaint::textures::TextureOptions;
    use egui::load::SizedTexture;
    use egui::ViewportCommand::Fullscreen;
    use egui::{Button, Color32, ColorImage, Context, CornerRadius, Image, ImageButton, Pos2, Rect, RichText, Stroke};

    const TOP_PANEL_HEIGHT: f32 = 40.0;
    const SIDE_PANEL_WIDTH: f32 = 115.0;
    const BUTTON_WIDTH: f32 = 90.0;
    const BUTTON_HEIGHT: f32 = 40.0;

    pub fn main_menu_ui(ctx: &Context) -> State {
        let mut next_state = MainMenu;
        egui::SidePanel::left("buttons")
            .exact_width(SIDE_PANEL_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("STREAM")).clicked() {
                    next_state = MonitorSelection
                }
                ui.add_space(8.0);
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("VIEW")).clicked() {
                    next_state = ConnectReceiver
                }
                ui.add_space(8.0);
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("CHANGE\nHOTKEYS")).clicked() {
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

    pub fn sender_ui(ctx: &Context, app: &mut MyApp, quality: &mut Quality) -> State {
        let mut next_state = Sending;
        app.keys.update_keys_on_press(ctx);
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
                if app.crop.is_some() {
                    ui.add_space(8.0);
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::GREEN;
                    if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("FULL SIZE")).clicked() {
                        app.crop = None;
                    }
                } else {
                    ui.add_space(8.0);
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::GREEN;
                    if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("RESIZE")).clicked() {
                        app.drag = MouseDragHandler::default();
                        next_state = PortionSelection;
                    }
                }
                ui.add_space(8.0);
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::GREEN;
                egui::ComboBox::new("quality_combo", "")
                    .selected_text("\n  QUALITY\n")
                    .width(BUTTON_WIDTH)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(quality, Quality::Low, "Low");
                        ui.selectable_value(quality, Quality::Normal, "Base");
                        ui.selectable_value(quality, Quality::High, "High");
                        ui.selectable_value(quality, Quality::Max, "Best");
                    });
                ui.add_space(8.0);
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MAIN MENU")).clicked() {
                    next_state = MainMenu;
                }
            });
        video_ui(ctx, app);
        next_state
    }

    pub fn receiver_ui(ctx: &Context, app: &mut MyApp, fullscreen: &mut bool) -> State {
        let mut next_state = Receiving;
        app.keys.update_keys_on_press(ctx);
        if app.keys.key_pressed("FULLSCREEN") {
            *fullscreen = !fullscreen.clone();
            ctx.send_viewport_cmd(Fullscreen(*fullscreen));
        }
        if !*fullscreen {
            egui::TopBottomPanel::top("title")
                .exact_height(TOP_PANEL_HEIGHT)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(8.0);
                    ui.heading("VIEW");
                });
            egui::SidePanel::left("buttons")
                .exact_width(SIDE_PANEL_WIDTH)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(8.0);
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                    if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MAIN MENU")).clicked() {
                        next_state = MainMenu;
                    }
                });
        }
        video_ui(ctx, app);
        next_state
    }

    pub fn monitor_selection_ui(ctx: &Context, app: &mut MyApp, screenshots: Vec<ColorImage>) -> State {
        let mut next_state = MonitorSelection;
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
            .exact_width(SIDE_PANEL_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::RED;
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MAIN MENU")).clicked() {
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

    pub fn portion_selection_ui(ctx: &Context, app: &mut MyApp) -> State {
        let mut next_state = PortionSelection;
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT * 1.8)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(1.0);
                    if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("BACK")).clicked(){
                        next_state = Sending;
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
                    let tex_size = texture.size();
                    let tex_size_f32 = (tex_size[0] as f32, tex_size[1] as f32);
                    let available = ui.available_size();
                    let scale_x = available[0] / tex_size_f32.0;
                    let scale_y = available[1] / tex_size_f32.1;
                    let scale = scale_x.min(scale_y);
                    let scaled_size = (tex_size_f32.0 * scale, tex_size_f32.1 * scale);
                    let mut sx1 = 0.0;
                    let mut sx2 = 0.0;
                    let mut sy1 = 0.0;
                    let mut sy2 = 0.0;
                    let mut square_renderable = false;
                    ctx.input(|i| {
                        if i.pointer.button_pressed(egui::PointerButton::Primary) {
                            app.drag.pressed = true;
                            app.drag.start_pos = i.pointer.press_origin().unwrap();
                        }
                        if app.drag.pressed == true {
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
                                app.drag.end_pos = i.pointer.latest_pos().unwrap_or(app.drag.end_pos);
                                let x_margin = ui.style().spacing.item_spacing.x * 1.0;
                                let y_margin = ui.style().spacing.item_spacing.y * 3.0;
                                let scale_correction = ((available[0] - scaled_size.0) / 2.0, (available[1] - scaled_size.1) / 2.0);
                                let mut x1 = (app.drag.start_pos.x - x_margin - scale_correction.0) / scale;
                                let mut y1 = (app.drag.start_pos.y - y_margin - scale_correction.1 - TOP_PANEL_HEIGHT * 1.8) / scale;
                                let mut x2 = (app.drag.end_pos.x - x_margin - scale_correction.0) / scale;
                                let mut y2 = (app.drag.end_pos.y - y_margin - scale_correction.1 - TOP_PANEL_HEIGHT * 1.8) / scale;
                                if x1 > x2 {
                                    std::mem::swap(&mut x1, &mut x2);
                                }
                                if y1 > y2 {
                                    std::mem::swap(&mut y1, &mut y2);
                                }
                                if x1 < 0.0 { x1 = 0.0 };
                                if y1 < 0.0 { y1 = 0.0 };
                                if x2 > tex_size_f32.0 { x2 = tex_size_f32.0 };
                                if y2 > tex_size_f32.1 { y2 = tex_size_f32.1 };
                                if x2 - x1 > 5.0 && y2 - y1 > 5.0 {
                                    app.crop = Some(Rect::from_min_max(Pos2::new(x1, y1), Pos2::new(x2, y2)));
                                }
                                next_state = Sending;
                            }
                        }
                    });
                    ui.add_sized(scaled_size, Image::from_texture(
                        SizedTexture::new(texture.id(), scaled_size)));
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
        next_state
    }

    pub fn key_customization_ui(ctx: &Context, app: &mut MyApp) -> State {
        let mut next_state = KeysCustomization;
        egui::TopBottomPanel::top("top_panel")
            .exact_height(TOP_PANEL_HEIGHT)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(1.0);
                    if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MAIN MENU")).clicked() {
                        next_state = MainMenu;
                    };
                    ui.add_space(2.0);
                    ui.heading("CUSTOMIZE YOUR HOTKEYS");
                });
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            match app.changing_keys.clone() {
                None => {
                    let mut max_width = None;
                    for k in app.keys.iter() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("Change")).clicked() {
                                app.changing_keys = Some((k.name().clone(), k.key().clone()));
                            }
                            ui.add_space(2.0);
                            let w = if max_width.is_none() {
                                max_width = Some(ui.heading(k.name().clone()).rect.width());
                                max_width.unwrap()
                            } else {
                                ui.heading(k.name().clone()).rect.width()
                            };
                            ui.add_space(max_width.unwrap() * 3.0 - w);
                            ui.heading(format!("{:?}", k.key()).to_uppercase());
                        });
                    }
                }
                Some((name, _)) => {
                    ui.centered_and_justified(|ui| {
                        ui.heading("Press any key...");
                    });
                    if app.keys.change_key(name, ctx) {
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

    fn remove_leading_zeros(segment: &str) -> String {
        let trimmed = segment.trim_start_matches('0');
        if trimmed.is_empty() {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn sanitize_ip_segment(segment: &mut String) {
        segment.retain(|c| c.is_ascii_digit());
        if segment.len() > 3 {
            segment.truncate(3);
        }
    }

    pub fn write_ip_ui(ctx: &Context, app: &mut MyApp, addr: &mut (String, String, String, String, String), err: bool, thread_launched: bool) -> (bool, Option<String>, bool) {
        let mut inserted_addr = None;
        app.keys.update_keys_on_press(ctx);
        let mut abort = false;
        let mut enter_pressed = false;
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT + 30.0)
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
                ui.add_space(8.0);
                if addr.0 != "" && addr.1 != "" && addr.2 != "" && addr.3 != "" && !thread_launched{
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::GREEN;
                    if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("ENTER")).clicked() {
                        addr.0 = remove_leading_zeros(&addr.0);
                        addr.1 = remove_leading_zeros(&addr.1);
                        addr.2 = remove_leading_zeros(&addr.2);
                        addr.3 = remove_leading_zeros(&addr.3);
                        addr.4 = "8080".to_string();
                        inserted_addr = Some(format!("{}.{}.{}.{}:{}", addr.0, addr.1, addr.2, addr.3, addr.4));
                        enter_pressed = true;
                    }
                }
                else {
                    ui.visuals_mut().widgets.active.bg_fill = Color32::LIGHT_GRAY;
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::LIGHT_GRAY;
                    ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("ENTER"));
                }
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                ui.add_space(8.0);
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MAIN MENU")).clicked() {
                    abort = true;
                }

            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label("IP ADDRESS:");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let field_width = 50.0;
                    let ip0_id = ui.make_persistent_id("ip0");
                    let ip1_id = ui.make_persistent_id("ip1");
                    let ip2_id = ui.make_persistent_id("ip2");
                    let ip3_id = ui.make_persistent_id("ip3");
                    ui.add(egui::TextEdit::singleline(&mut addr.0).desired_width(field_width).id(ip0_id));
                    ui.label(".");
                    ui.add(egui::TextEdit::singleline(&mut addr.1).desired_width(field_width).id(ip1_id));
                    ui.label(".");
                    ui.add(egui::TextEdit::singleline(&mut addr.2).desired_width(field_width).id(ip2_id));
                    ui.label(".");
                    ui.add(egui::TextEdit::singleline(&mut addr.3).desired_width(field_width).id(ip3_id));
                    sanitize_ip_segment(&mut addr.0);
                    sanitize_ip_segment(&mut addr.1);
                    sanitize_ip_segment(&mut addr.2);
                    sanitize_ip_segment(&mut addr.3);
                });
                if err {
                    ui.add_space(8.0);
                    ui.heading(RichText::new("Can't connect: try again or change ip").color(Color32::RED));
                }
                else if thread_launched {
                    ui.add_space(8.0);
                    ui.heading(RichText::new("Trying to connect. Please wait...").color(Color32::YELLOW));
                }
            });
        });
        (enter_pressed, inserted_addr, abort)
    }

    pub fn set_socket_ui(ctx: &Context, ready: bool) -> State {
        let mut next_state = SetUpSender;
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT + 30.0)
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
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::GREEN;
                ui.add_space(8.0);
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("CONTINUE")).clicked() {
                    next_state = Sending;
                }
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                ui.add_space(8.0);
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MAIN MENU")).clicked() {
                    next_state = MainMenu;
                }
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(16.0);
            if ready {
                ui.heading("SERVER READY");
            } else {
                ui.heading("Waiting for server set up ...");
            }
        });
        next_state
    }

    pub fn connection_closed_ui(ctx: &Context) -> State {
        let mut next_state = ConnectionClosed;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(ui.available_height() * 0.4);
            ui.vertical_centered(|ui| {
                ui.heading(RichText::new("stream closed").size(ui.available_width() * 0.08));
            });
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                if ui.add_sized(egui::vec2(BUTTON_WIDTH, BUTTON_HEIGHT), Button::new("MainMenu")).clicked() {
                    next_state = MainMenu;
                }
            });
        });
        next_state
    }
}

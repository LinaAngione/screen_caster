pub mod ui {
    use eframe::epaint::textures::TextureOptions;
    use egui::{Color32, ColorImage, Context, Image, ImageButton, Pos2, Rect};
    use egui::load::SizedTexture;
    use crate::{MyApp, State};
    use crate::capture::capture::{get_monitors};
    use crate::State::Sending;

    const TOP_PANEL_HEIGHT: f32 = 40.0;
    const SIDE_PANEL_WIDTH: f32 = 85.0;

    pub fn main_menu_ui(ctx: &Context, app: &mut MyApp) {
        egui::TopBottomPanel::top("title")
            .exact_height(TOP_PANEL_HEIGHT)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.heading("STREAM CONTROL");
            });

        egui::SidePanel::left("buttons")
            .exact_width(SIDE_PANEL_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::LIGHT_GREEN;
                if ui.add(egui::Button::new("START")).clicked() {
                    app.state = State::MonitorSelection;
                };
            });

        video_ui(ctx, app);
    }

    pub fn sender_ui(ctx: &Context, app: &mut MyApp) {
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
                if ui.add(egui::Button::new("RESIZE")).clicked() {
                    app.state = State::PortionSelection;
                }
                ui.add_space(8.0);
                if ui.add_enabled(app.crop.is_some(), egui::Button::new("FULL SIZE")).clicked() {
                    app.crop = None;
                }
                ui.add_space(8.0);
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::RED;
                if ui.add(egui::Button::new("BACK")).clicked() {
                    app.state = State::MonitorSelection;
                }
                ui.add_space(8.0);
                if ui.add(egui::Button::new("MAIN MENU")).clicked() {
                    app.state = State::MainMenu;
                }
            });

        video_ui(ctx, app);
    }

    fn video_ui(ctx: &Context, app: &mut MyApp) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.centered_and_justified(|ui| {
                if let Some(texture) = &app.texture {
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

    pub fn monitor_selection_ui(ctx: &Context, app: &mut MyApp, screenshots: Vec<ColorImage>) {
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
                ui.add_space(8.0);
                if ui.add(egui::Button::new("MAIN MENU")).clicked() {
                    app.state = State::MainMenu;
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
                    if ui.add(ImageButton::new(SizedTexture::new(texture.id(), scaled_size))).clicked() {
                        app.monitor = get_monitors().into_iter().nth(cnt).unwrap();
                        app.state = Sending;
                    };
                    cnt += 1;
                }
            })
        });
    }

    pub fn portion_selection_ui(ctx: &Context, app: &mut MyApp) {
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

                    ctx.input(|i| {

                        if i.pointer.button_pressed(egui::PointerButton::Primary) {
                            app.drag.pressed = true;
                            app.drag.start_pos = i.pointer.press_origin().unwrap();
                        }
                        if app.drag.pressed == true
                            && i.pointer.button_released(egui::PointerButton::Primary) {
                            app.drag.end_pos = i.pointer.latest_pos().unwrap();

                            //to fix "non-normal" drag
                            if app.drag.start_pos.x > app.drag.end_pos.x {
                                std::mem::swap(&mut app.drag.start_pos.x, &mut  app.drag.end_pos.x);
                            }

                            if  app.drag.start_pos.y >  app.drag.end_pos.y {
                                std::mem::swap(&mut app.drag.start_pos.y, &mut  app.drag.end_pos.y);
                            }

                            //map x,y from mouse coord. system to image c.s.
                            let x_margin = ui.style().spacing.item_spacing.x * 3.0;
                            let y_margin = ui.style().spacing.item_spacing.y * 3.0;

                            let scale_correction = ((available[0] - scaled_size.0) / 2.0, (available[1] - scaled_size.1)/2.0);

                            let mut x1 = (app.drag.start_pos.x - x_margin - scale_correction.0) / scale;
                            let mut y1 = (app.drag.start_pos.y - y_margin - scale_correction.1) / scale;
                            let mut x2 = (app.drag.end_pos.x   - x_margin - scale_correction.0) / scale;
                            let mut y2 = (app.drag.end_pos.y   - y_margin - scale_correction.1) / scale;

                            //over/under size crop correction
                            if x1 < 0.0 {x1 = 0.0};
                            if y1 < 0.0 {y1 = 0.0};
                            if x2 > tex_size_f32.0 {x2 = tex_size_f32.0};
                            if y2 > tex_size_f32.1 {y2 = tex_size_f32.1};
                            app.crop = Some(Rect::from_min_max(Pos2::new(x1, y1), Pos2::new(x2, y2)));
                            app.state = Sending;
                        }
                    });

                    ui.add_sized(scaled_size, Image::from_texture(
                        SizedTexture::new(texture.id(), scaled_size)));
                }
            });
        });
    }
}
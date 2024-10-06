pub mod ui {

    use eframe::epaint::textures::TextureOptions;
    use egui::{Color32, ColorImage, Context, Image, ImageButton};
    use egui::load::SizedTexture;
    use crate::{MyApp, State};
    use crate::capture::capture::{capture, get_monitors};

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
                let visual = ui.visuals_mut();
                visual.widgets.active.weak_bg_fill = Color32::RED;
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

    pub fn video_ui(ctx: &Context, app: &mut MyApp) {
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

    pub fn monitor_selection_ui(ctx: &Context, app: &mut MyApp) {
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

                for m in get_monitors() {
                    if let Ok(preview) = capture(&m) {
                        let texture =
                            ctx.load_texture(format!("{}", m.id()), ColorImage::from_rgba_unmultiplied(
                                [preview.width() as usize, preview.height() as usize], preview.as_raw()),
                                             TextureOptions::LINEAR);

                        let tex_size = texture.size();
                        let tex_size_f32 = (tex_size[0] as f32, tex_size[1] as f32);

                        let scale_x = available[0] / tex_size_f32.0;
                        let scale_y = available[1] / tex_size_f32.1;

                        let scale = scale_x.min(scale_y);
                        let scaled_size = (tex_size_f32.0 * scale / n, tex_size_f32.1 * scale / n);

                        if ui.add(ImageButton::new(SizedTexture::new(texture.id(), scaled_size))).clicked() {
                            app.monitor = m;
                            app.state = State::Sending;
                        };
                    }
                }
            })
        });
    }
}
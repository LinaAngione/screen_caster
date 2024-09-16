mod filesystem;
mod ui;
mod capture;

use iced::{Application, Settings};
use ui::ui::UserInterface;



fn main() {

    match UserInterface::run(Settings::default()){
        Err(e) => { eprintln!("Closing application: {}", e); }
        _ => {}
    };

}
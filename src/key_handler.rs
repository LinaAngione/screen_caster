pub mod key {
    use std::collections::HashMap;
    use std::ops::Deref;
    use crossbeam_channel::{Receiver, Sender};
    use device_query::{DeviceQuery, DeviceState, Keycode};
    use egui::{Context, Key};
    use crate::{GlobalHotkey, MyApp};

    const CTRL_KEY: Keycode = Keycode::LControl;
    const ALT_KEY: Keycode = Keycode::LAlt;
    pub struct AppKey {
        key: GlobalHotkey,
        name: String,
        pressed: bool,
    }

    impl AppKey {
        fn new(key: GlobalHotkey, name: String, pressed: bool) -> Self {
            Self { key, name, pressed }
        }

        pub fn key(&self) -> &GlobalHotkey {
            &self.key
        }

        pub fn name(&self) -> &String {
            &self.name
        }

        #[allow(dead_code)]
        pub fn is_pressed(&self) -> bool {
            self.pressed
        }

        fn invert_state(&mut self) {
            self.pressed = !self.pressed;
        }

        fn reset(&mut self) {
            self.pressed = false;
        }
        // Setter per il campo `key`
        pub fn set_key(&mut self, key: GlobalHotkey) {
            self.key = key;
        }
    }

    pub struct KeyHandler {
        vec: Vec<AppKey>,
        pub(crate) key_map: HashMap<Keycode, GlobalHotkey>,
    }

    impl KeyHandler {

        pub fn new() -> Self {
            let mut key_map = HashMap::new();
            key_map.insert(Keycode::Space, GlobalHotkey::Pause);
            key_map.insert(Keycode::W, GlobalHotkey::WhiteMonitor);
            key_map.insert(Keycode::Escape, GlobalHotkey::Escape);
            key_map.insert(Keycode::F, GlobalHotkey::Fullscreen);
            key_map.insert(Keycode::R, GlobalHotkey::Resize);


            KeyHandler {
                vec: Vec::new(),
                key_map,
            }
        }
        pub fn rebind(&mut self, hotkey: GlobalHotkey, new_code: Keycode) {
            // Rimuovo vecchie assegnazioni di `hotkey`
            self.key_map.retain(|_, v| *v != hotkey);
            // Inserisco la nuova
            self.key_map.insert(new_code, hotkey);
        }

        pub fn get_keycode_for_hotkey(&self, hotkey: GlobalHotkey) -> Option<Keycode> {
            self.key_map.iter()
                .find_map(|(keycode, mapped_hotkey)| {
                    if *mapped_hotkey == hotkey {
                        Some(*keycode)
                    } else {
                        None
                    }
                })
        }


        pub fn add_key(&mut self, key: GlobalHotkey, name: String, pressed: bool) {
            self.vec.push(AppKey::new(key, name, pressed));
        }

        pub fn key_pressed(&self, key_name: &str) -> bool {
            self.vec.iter().find(|k| {k.name == key_name}).map(|k| k.pressed)
                .unwrap_or(false)
        }

        // Funzione di mappatura da nome a GlobalHotkey
        pub fn get_hotkey_from_name(&self,name: &str) -> Option<GlobalHotkey> {
            match name {
                "Pause" => Some(GlobalHotkey::Pause),
                "WhiteMonitor" => Some(GlobalHotkey::WhiteMonitor),
                "Escape" => Some(GlobalHotkey::Escape),
                "Fullscreen" => Some(GlobalHotkey::Fullscreen),
                "Resize" => Some(GlobalHotkey::Resize),
                _ => None,  // Ritorna None se il nome non è valido
            }
        }
        #[allow(dead_code)]
        pub fn key_change_state(&mut self, key_name: &str) {
            let v =  self.vec.iter_mut().find(|k| {k.name == key_name}).unwrap();
            v.invert_state();
        }

        pub fn key_reset_all(&mut self) {
            self.vec.iter_mut().for_each(|k| {k.reset()});
        }
        pub fn key_set(&mut self,hotkey: GlobalHotkey,hotkey_sender: Sender<GlobalHotkey>)->Keycode {
            let device_state = DeviceState::new();
            let keys = device_state.get_keys();
            let mut new_key = Keycode::Key0;
            if !keys.is_empty() {
                 new_key= keys[0].clone(); // Prendi il primo tasto premuto

            }

           hotkey_sender.send(hotkey.clone()).unwrap();
            //self.change_key(/* String */, /* &egui::Context */);



            new_key

            }
        // Funzione per cambiare la mappatura di un tasto
        //return true if key change
        pub fn change_key(&mut self, name: String, ctx: &Context) -> bool {
            ctx.input(|i| {
                    //if i.key_pressed(key.clone()) {
                   //     self.vec.iter_mut().find(|k| {k.name == name}).unwrap().key = self.get_keycode_for_hotkey().unwrap().key().clone();
                        return true;
                   // }

                false
            })
        }

        pub fn update_keys_on_press(&mut self, ctx: &Context, hotkey_receiver: &Receiver<GlobalHotkey>) {
            // Leggi l'hotkey eventualmente ricevuto dal canale
            if let Ok(received_hotkey) = hotkey_receiver.try_recv() {
                // Itera sui tuoi AppKey
                for k in &mut self.vec {
                    if k.key == received_hotkey {
                        k.pressed = !k.pressed;
                        println!("Tasto {:?} premuto. Stato togglato a {}", k.key, k.pressed);
                    }
                }
            }

            ctx.input(|_i| {
                // Altre logiche qui, se necessarie
            });
        }

    }

    impl Deref for KeyHandler {
        type Target = Vec<AppKey>;

        fn deref(&self) -> &Self::Target {
            &self.vec
        }
    }

}
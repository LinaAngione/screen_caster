pub mod key {
    use crate::GlobalHotkey;
    use crossbeam_channel::Receiver;
    use device_query::Keycode;
    use egui::Context;
    use std::collections::HashMap;
    use std::ops::Deref;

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


        fn reset(&mut self) {
            self.pressed = false;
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
            key_map.insert(Keycode::E, GlobalHotkey::Escape);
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



        pub fn key_reset_all(&mut self) {
            self.vec.iter_mut().for_each(|k| {k.reset()});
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
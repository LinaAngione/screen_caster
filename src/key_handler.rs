pub mod key {
    use std::ops::Deref;
    use egui::{Context, Key};
    use crate::GlobalHotkey;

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
    }

    pub struct KeyHandler {
        vec: Vec<AppKey>,
    }

    impl KeyHandler {
        pub fn new() -> Self {
            KeyHandler {
                vec: Vec::new(),
            }
        }

        pub fn add_key(&mut self, key: GlobalHotkey, name: String, pressed: bool) {
            self.vec.push(AppKey::new(key, name, pressed));
        }

        pub fn key_pressed(&self, key_name: &str) -> bool {
            self.vec.iter().find(|k| {k.name == key_name}).unwrap().pressed
        }

        #[allow(dead_code)]
        pub fn key_change_state(&mut self, key_name: &str) {
            let v =  self.vec.iter_mut().find(|k| {k.name == key_name}).unwrap();
            v.invert_state();
        }

        pub fn key_reset_all(&mut self) {
            self.vec.iter_mut().for_each(|k| {k.reset()});
        }

        pub fn update_keys_on_press(&mut self, ctx: &Context) {
            ctx.input(|i| {
                for k in &mut self.vec {
                   /* if i.key_pressed(k.key) {
                        k.pressed = !k.pressed;
                    }*/
                }
            });
        }

        //return true if key change
     /*   pub fn change_key(&mut self, name: String, ctx: &Context) -> bool {
            ctx.input(|i| {
                for key in Key::ALL {
                    if i.key_pressed(key.clone()) {
                        self.vec.iter_mut().find(|k| {k.name == name}).unwrap().key = key.clone();
                        return true;
                    }
                };
                false
            })
        }*/
    }

    impl Deref for KeyHandler {
        type Target = Vec<AppKey>;

        fn deref(&self) -> &Self::Target {
            &self.vec
        }
    }

}
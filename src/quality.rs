pub mod quality {
    #[derive(Eq, PartialEq, Clone, Debug)]
    pub enum Quality {
        BAD,
        LOW,
        MED,
        HIGH,
    }

    impl Quality {

        pub fn value_of(&self) -> f32 {
            match self {
                Quality::BAD => 0.4,
                Quality::LOW => 0.6,
                Quality::MED => 0.8,
                Quality::HIGH => 1.0,
            }
        }

        pub fn size() -> usize {4}

        pub fn iter() -> Vec<Quality> {
            let v = vec![Quality::BAD, Quality::LOW, Quality::MED, Quality::HIGH];
            assert_eq!(v.len(), Self::size());
            v
        }

        pub fn set_lower_quality(&mut self) -> Quality {
            match self {
                Quality::BAD => {*self = Quality::BAD; Quality::BAD}
                Quality::LOW => {*self = Quality::BAD; Quality::BAD}
                Quality::MED => {*self = Quality::BAD; Quality::LOW}
                Quality::HIGH => {*self = Quality::BAD; Quality::MED}
            }
        }

        pub fn get_quality_code(&self) -> u8 {
            match self {
                Quality::BAD => { 0 }
                Quality::LOW => { 1 }
                Quality::MED => { 2 }
                Quality::HIGH => { 3 }
            }
        }

        #[allow(dead_code)]
        pub fn quality_code(q:Quality) -> u8 {
            match q {
                Quality::BAD => { 0 }
                Quality::LOW => { 1 }
                Quality::MED => { 2 }
                Quality::HIGH => { 3 }
            }
        }

        pub fn from(code: u8) -> Quality {
            match code {
                0 => Quality::BAD,
                1 => Quality::LOW,
                2 => Quality::MED,
                3 => Quality::HIGH,
                _ => panic!("Invalid quality code"),
            }
        }

        pub fn set_quality(&mut self, q:Quality) {
            *self = q;
        }
    }
}
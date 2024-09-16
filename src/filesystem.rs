pub mod fs {
    use std::fs;

    pub static IMG_OUT: &'static str = "output_imgs";


    pub fn img_out_path<'a, S: AsRef<str> + std::fmt::Display>(img_name: S) -> String {
        format!("{IMG_OUT}{}", img_name)
    }

    pub fn delete_dir_contents(path: &str) {
        let read_dir_res = fs::read_dir(path);
        if let Ok(dir) = read_dir_res {
            for entry in dir {
                if let Ok(entry) = entry {
                    let path = entry.path();

                    if path.is_dir() {
                        fs::remove_dir_all(path).expect("Failed to remove a dir");
                    } else {
                        fs::remove_file(path).expect("Failed to remove a file");
                    }
                };
            }
        }
        else {
            println!("[Error]\nDirectory named {path} not found, delete operations not performed")
        }
    }
}
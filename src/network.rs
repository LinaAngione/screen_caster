pub mod network {
    use std::collections::{BTreeMap, HashSet};
    use std::io::ErrorKind;
    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use image::RgbImage;
    use local_ip_address::local_ip;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpSocket, TcpStream};
    use tokio::runtime::Runtime;
    use tokio::sync::Mutex;
    use tokio::time::timeout;
    use crate::capture::capture::{compress_image, decompress_image};

    pub(crate) const MAX_CLIENTS: usize = 6;
    pub const CLOSE_CONNECTION_CODE:u64 = 0xFFFF_FFFF_FFFF_FFFF;
    pub const HIDE_CODE:u64 = 0xFFFF_FFFF_FFFF_FFFE;


    #[derive(Debug, PartialEq, PartialOrd, Ord, Clone, Copy, Eq)]
    pub enum Quality {
        Low,
        Normal,
        High,
        Max,
    }


    impl Quality {
        pub fn map(&self) -> u8 {
            match self {
                Quality::Low => {25}
                Quality::Normal => {50}
                Quality::High => {75}
                Quality::Max => {100}
            }
        }

        pub fn map_reverse(quality_u8: u8) -> Quality {
            match quality_u8 {
                25 => Quality::Low,
                50 => Quality::Normal,
                75 => Quality::High,
                100 => Quality::Max,
                _ => Quality::Normal,
            }
        }
    }

    struct Client {
        stream: TcpStream,
        quality: Quality,
    }
    /// data struct to handle the sender, which is the only one streaming its screen
    ///  used to accept new connections
    /// <b>sockets</b> store active sockets that are used to send and receive images
    pub struct Sender {
        sockets: Vec<Client>,
    }

    impl Sender {

        //! create the sender with a listener on the local ip addr
        pub async fn new() -> (Sender, TcpListener) {
            let local_ip = local_ip().expect("No local IP found").to_string();
            println!("SERVER: listening on {}", local_ip);
            let listener = TcpListener::bind(local_ip+":8080").await.unwrap();
            (
                Sender { sockets: Vec::new() },
                listener
            )
        }

        /// send the image to every receiver connected
        pub async fn send_image(&mut self, image: RgbImage) {

            let mut indices_to_remove = Vec::new();/*
            let mut compressed_images:BTreeMap<Quality, Vec<u8>> = BTreeMap::new();

*/
            let image = compress_image(&image, 50);
            for (i, client) in self.sockets.iter_mut().enumerate() {
/*
                let quality = client.quality;
                if !compressed_images.contains_key(&quality) {
                    compressed_images.insert(
                        quality,
                        compress_image(&image, quality.map()),
                    );
                }

                let image = compressed_images.get_mut(&quality).unwrap();
                let mut payload = (image.len() as u64).to_be_bytes().to_vec();
                payload.append(compressed_images.get_mut(&quality).unwrap());
                */
                let mut payload = (image.len() as u64).to_be_bytes().to_vec();
                payload.append(&mut image.clone());

                match client.stream.write_all(&payload).await {
                    Ok(_) => {},
                    Err(e) => {
                        if e.kind() == ErrorKind::ConnectionReset
                        || e.kind() == ErrorKind::ConnectionAborted
                        || e.kind() == ErrorKind::NotConnected
                        || e.kind() == ErrorKind::ConnectionRefused {
                            // Record the index to remove later.
                            indices_to_remove.push(i);
                        } else {
                            println!("ERROR: {:?}", e);
                        }
                    }
                }
            }

            // Remove the sockets in reverse order so the indices remain valid.
            for i in indices_to_remove.into_iter().rev() {
                self.sockets.remove(i);
            }
        }

        ///send an information code to everyone
        pub async fn send_code(&mut self, code: u64) {

            let mut indices_to_remove = Vec::new();
            let payload = code.to_be_bytes().to_vec();

            for (i, socket) in self.sockets.iter_mut().enumerate() {
                match socket.stream.write_all(&payload).await {
                    Ok(_) => {},
                    Err(e) => {
                        if e.kind() == ErrorKind::ConnectionReset
                            || e.kind() == ErrorKind::ConnectionAborted
                            || e.kind() == ErrorKind::NotConnected
                            || e.kind() == ErrorKind::ConnectionRefused {
                            // Record the index to remove later.
                            indices_to_remove.push(i);
                        } else {
                            println!("ERROR: {:?}", e);
                        }
                    }
                }
            }

            // Remove the sockets in reverse order so the indices remain valid.
            for i in indices_to_remove.into_iter().rev() {
                self.sockets.remove(i);
            }
        }

        pub fn add_receiver(&mut self, receiver: TcpStream) {
            if self.sockets.len() < MAX_CLIENTS {
                self.sockets.push(Client{
                    stream: receiver,
                    quality: Quality::Normal,
                });
            }
            else {
                println!("max number of receivers reached");
            }
        }


        pub fn number_of_receivers(&self) -> usize {
            self.sockets.len()
        }


        pub async fn get_quality_requests(sender_lock: Arc<Mutex<Sender>>) {
            let mut sender = sender_lock.lock().await;
            let mut buf = 255u8.to_be_bytes().to_vec();
            for client in sender.sockets.iter_mut() {
                match client.stream.try_read(&mut buf) {
                    Ok(n) if n == 1 => {
                        let new_quality = Quality::map_reverse(buf[0]);
                        println!("Quality update for {} to level {:?}", client.stream.peer_addr().unwrap(), new_quality);
                        client.quality = new_quality;
                    }
                    _ => {}
                }
            }
            drop(sender);
            tokio::time::sleep(Duration::from_secs(1)).await;
        }

        pub async fn wait_for_client(listener: TcpListener, stop: Arc<AtomicBool>) -> Result<((TcpStream, SocketAddr), TcpListener), std::io::Error> {

            let mut stream;
            loop {
                stream = timeout(Duration::from_secs(1), listener.accept()).await;
                if stream.is_ok() || stop.load(Ordering::Relaxed) {break}
            }
            Ok((stream??, listener))
        }

    }

    // receiver
    //
    /// <b>socket</b> used to receive images and send messages to the server
    pub struct Receiver {
        socket: TcpStream,
        quality: Quality,
    }

    impl Receiver {

        pub async fn new(address: SocketAddr) -> Receiver {
            let socket = TcpStream::connect(address).await.unwrap();
            println!("RECEIVER: connected to {}", socket.peer_addr().unwrap());
            Receiver{
                socket,
                quality: Quality::Normal,
            }
        }


        pub async fn get_image(&mut self) -> Result<RgbImage, u64> {

            //read compressed data sent length by Sender
            let image_dim_buffer = &mut [0u8; 8];
            let _ = self.socket.read_exact(image_dim_buffer).await.unwrap();
            //check for info code
            let code = u64::from_be_bytes(*image_dim_buffer);
            if code == CLOSE_CONNECTION_CODE {
                return Err(CLOSE_CONNECTION_CODE)
            }
            if code == HIDE_CODE {
                return Err(HIDE_CODE)
            }

            let size = u64::from_be_bytes(image_dim_buffer[0..8].try_into().unwrap()) as usize;

            //preparing buffer to read image
            let mut image_vec = Vec::new();
            let mut buffer = vec![0u8; size];

            //read image
            let len = self.socket.read_exact(&mut buffer).await.unwrap();
            image_vec.append(&mut buffer[0..len].to_vec());

            match decompress_image(&image_vec) {
                Ok(image) => Ok(image),
                Err(e) => {
                    println!("Error during decompression: {:?}", e);
                    Err(0)
                }
            }
        }

        pub async fn send_quality_request(&mut self, quality: Quality) {
            if quality != self.quality {
                if self.socket.write_all(quality.map().to_be_bytes().as_ref()).await.is_ok() {
                    self.quality = quality;
                }
            }
        }

    }

}

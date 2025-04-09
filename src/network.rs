pub mod network {
    use std::net::SocketAddr;
    use image::{RgbImage};
    use local_ip_address::local_ip;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use crate::capture::capture::decompress_image;

    pub(crate) const MAX_CLIENTS: usize = 6;
    pub const USER_TYPE_RECEIVER:usize = 0;
    pub const USER_TYPE_SENDER:usize = 1;


    /// data struct to handle the sender, which is the only one streaming its screen
    ///  used to accept new connections
    /// <b>sockets</b> store active sockets that are used to send and receive images
    pub struct Sender {
        sockets: Vec<TcpStream>,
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
        pub async fn send_all(&mut self, payload: &[u8]){
            for socket in &mut self.sockets {

                socket.write_all(&payload).await.unwrap();
            }
        }

        pub fn get_sockets(&self) -> &Vec<TcpStream> {
            &self.sockets
        }

        pub fn add_receiver(&mut self, receiver: TcpStream) {
            if self.sockets.len() < MAX_CLIENTS {
                self.sockets.push(receiver);
            }
            else {
                println!("max number of receivers reached");
            }
        }

        pub fn number_of_receivers(&self) -> usize {
            self.sockets.len()
        }
    }


    // receiver
    //
    /// <b>socket</b> used to receive images and send messages to the server
    pub struct Receiver {
        socket: TcpStream,
    }

    impl Receiver {
        pub async fn new(address: SocketAddr) -> Receiver {
            let socket = TcpStream::connect(address).await.unwrap();
            println!("RECEIVER: connected to {}", socket.peer_addr().unwrap());
            Receiver{
                socket,
            }
        }

        pub async fn get_image(&mut self) -> RgbImage {

            //read compressed data sent length by Sender
            let image_dim_buffer = &mut [0u8; 8];
            let _ = self.socket.read_exact(image_dim_buffer).await.unwrap();
            let size = u64::from_be_bytes(image_dim_buffer[0..8].try_into().unwrap()) as usize;
            //preparing buffer to read image
            let mut image_vec = Vec::new();
            let mut buffer = vec![0u8; size];

            //read image
            let len = self.socket.read_exact(&mut buffer).await.unwrap();
            image_vec.append(&mut buffer[0..len].to_vec());

            decompress_image(&image_vec)
        }

    }

}

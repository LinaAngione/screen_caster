pub mod network {
    use crate::quality::quality::Quality;
    use egui::ColorImage;
    use local_ip_address::local_ip;
    use std::collections::BTreeMap;
    use std::convert::TryInto;
    use std::io::{Read, Write};
    use std::sync::Arc;
    use std::time::Duration;
    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;
    use tokio::net::UdpSocket;
    use tokio::time::timeout;
    use crate::capture::capture::resize_rgba_image;
    use crate::state_machine::state::{Client, CLOSE_CONNECTION_CODE};

    const DEFAULT_PORT: u16 = 8080;
    const UDP_MAX_SIZE: usize = 30_000;// bytes
    pub const MAX_CLIENTS: usize = 4;

    struct FragmentsHandler {
        map: BTreeMap<u32, Vec<u8>>,
        frag_num: u32,
        width: u32,
        height: u32,
    }

    impl FragmentsHandler {

        pub fn new(frag_num: u32, width: u32, height: u32) -> Self {
            Self {
                map: BTreeMap::new(),
                frag_num,
                width,
                height,
            }
        }

        pub fn is_full(&self) -> bool {
            self.map.len() as u32 == self.frag_num
        }

        pub fn insert(&mut self, frag_id: u32, data: Vec<u8>) {
            self.map.insert(frag_id, data);
        }
    }

    /// Splits the provided data slice at split_point.
    /// If data.len() <= split_point, returns (all_data, empty_vec).
    fn get_frag(data: &[u8], split_point: usize) -> (Vec<u8>, Vec<u8>) {
        if data.len() <= split_point {
            (data.to_vec(), Vec::new())
        } else {
            (data[..split_point].to_vec(), data[split_point..].to_vec())
        }
    }

    pub async fn async_set_socket(address: String) -> UdpSocket {
        let socket = UdpSocket::bind(format!("{address}"))
            .await
            .expect("Error binding with listener");
        println!("SERVER READY: listening on {}", address);
        socket
    }

    pub async fn async_establish_connection_server_side(socket: Arc<UdpSocket>) -> String {
        // Receive a message from any client to get its address
        let mut buf = [0u8; 1024];
        println!("SERVER WAITING");
        let (_, client_addr) = socket.recv_from(&mut buf).await.expect("Error receiving hello from client");
        println!("SERVER: connection established with client {}", client_addr);
        client_addr.to_string()
    }

    pub async fn async_establish_connection_client_side(server_addr: String) -> UdpSocket {
        let socket = UdpSocket::bind("0.0.0.0:0")
            .await
            .expect("Error connecting to socket server");
        socket.send_to("HELLO SERVER!".as_bytes(), server_addr.clone()).await.expect("Error sending hello to server");
        println!("CLIENT: asking connection with server {}", server_addr);
        socket
    }

    pub async fn send_image(image: ColorImage, socket: Arc<UdpSocket>, clients: Vec<Client>, img_id: u32) -> Result<(), eframe::Error>  {

        for q in Quality::iter(){

            let img =  resize_rgba_image(&image, Quality::value_of(&q));

            let width = img.width();
            let height = img.height();

            // Convert to RGBA8 and get the raw pixel data
            let raw_data = img.as_raw();

            // Compression
            let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(&raw_data).expect("Error writing to encoder");
            let compressed_data = encoder.finish().expect("Error finishing encoder");

            // Conversion to bytes to be sent in the UDP packet
            let image_id: u32 = img_id;                 // 4 bytes when converted
            let mut frag_id: u32 = 0;                       // 4 bytes
            let width_bytes = width.to_be_bytes();   // 4 bytes
            let height_bytes = height.to_be_bytes(); // 4 bytes

            // Building first UDP packet
            let header_first_size = 20;
            let header_next_size = 8;
            let first_payload_size = UDP_MAX_SIZE - header_first_size;
            let next_payload_size = UDP_MAX_SIZE - header_next_size;

            let fragments_num: u32 = if compressed_data.len() <= first_payload_size {
                1
            } else {
                let remainder = compressed_data.len() - first_payload_size;
                1 + ((remainder as f64) / (next_payload_size as f64)).ceil() as u32
            };
            let mut left_to_send = compressed_data;

            let (image_frag, remainder) = get_frag(&left_to_send, first_payload_size);
            left_to_send = remainder;

            let mut packet = Vec::with_capacity(UDP_MAX_SIZE);
            packet.extend_from_slice(&image_id.to_be_bytes());
            packet.extend_from_slice(&frag_id.to_be_bytes());
            packet.extend_from_slice(&fragments_num.to_be_bytes());
            packet.extend_from_slice(&width_bytes);
            packet.extend_from_slice(&height_bytes);
            packet.extend_from_slice(&image_frag);

            // Sending first packet
            for c in clients.iter().filter(|x| {x.get_quality() == q}) {
                socket.send_to(&packet, c.get_address()).await.expect("Error sending data");
            }

            frag_id += 1;

            // Send other packets
            while !left_to_send.is_empty() {
                let (frag, remainder) = get_frag(&left_to_send, next_payload_size);
                left_to_send = remainder;

                let mut packet = Vec::with_capacity(UDP_MAX_SIZE);
                packet.extend_from_slice(&image_id.to_be_bytes());
                packet.extend_from_slice(&frag_id.to_be_bytes());
                packet.extend_from_slice(&frag);

                for c in clients.iter().filter(|x| {x.get_quality() == q}) {
                    socket.send_to(&packet, c.get_address()).await.expect("Error sending data");
                }

                frag_id += 1;
            }
        }



        Ok(())
    }

    pub async fn send_keep_alive(socket: Arc<UdpSocket>, clients: Vec<Client>)  {
        // Sending first packet
        for c in clients {
            println!("sending keep-alive");
            socket.send_to(&[30], c.get_address()).await.expect("Error sending data");
        }
    }

    pub async fn receive_image(socket: Arc<UdpSocket>,
                               image_buffer: Arc<std::sync::Mutex<ColorImage>>,
                               image_ready: Arc<std::sync::Mutex<bool>>,
                               server_addr: String,
                               shared_quality:  Arc<tokio::sync::Mutex<Quality>>) {

        let mut buffer = vec![0u8; UDP_MAX_SIZE + 10];
        let mut imgs_size = 20;
        let imgs_max_size = 160;
        let mut imgs:BTreeMap<u32, FragmentsHandler> = BTreeMap::new();
        let mut frag_ready;
        let mut height_ready = 0;
        let mut width_ready = 0;
        let mut id_ready;
        let mut current_quality = Quality::HIGH;

        loop {

            //user quality update
            let lock_shared_quality = shared_quality.lock().await;
            if *lock_shared_quality != current_quality {
                current_quality = lock_shared_quality.clone();
                println!("CLIENT: sending user set quality");
                socket.send_to(&[Quality::get_quality_code(&mut current_quality)], server_addr.clone())
                    .await
                    .expect("Error sending data");
            }
            drop(lock_shared_quality);

            frag_ready = None;
            id_ready = None;


            while frag_ready.is_none() {
                //NO TIMEOUT IMPL let (len, _) = socket.recv_from(&mut buffer).await.expect("Error receiving data");
                let len = match timeout(Duration::from_secs(10), socket.recv_from(&mut buffer)).await {
                    Ok(Ok((len, _))) => len,
                    _ => {
                        println!("No more messages from server, closing connection");
                        return;
                    }
                };

                if len < 10 {
                    println!("Received keep-alive from server");
                    continue;
                }

                let img_id = u32::from_be_bytes(buffer[0..4].try_into().expect("Error parsing img id"));
                let frag_id = u32::from_be_bytes(buffer[4..8].try_into().expect("Error parsing packet number"));

                if !imgs.contains_key(&img_id) {    //new image arrived

                    if imgs.len() >= imgs_size {
                        imgs.pop_first();
                        imgs_size *= 2;
                        println!("Image buffer size incremented to {}", imgs_size);

                        //update quality
                        if imgs_size >= imgs_max_size{
                            if current_quality !=  Quality::BAD {
                                println!("limit reached resetting and asking for lower res");
                                socket.send_to(&[Quality::get_quality_code(&mut Quality::set_lower_quality(&mut current_quality))], server_addr.clone())
                                    .await
                                    .expect("Error sending data");
                                imgs.clear();
                                imgs_size = 20;
                            }
                            else {
                                imgs_size /= 2;
                            }

                        }
                    }

                    let frag_num = u32::from_be_bytes(buffer[8..12].try_into().expect("Error parsing fragments number"));
                    let width = u32::from_be_bytes(buffer[12..16].try_into().expect("Error parsing width"));
                    let height = u32::from_be_bytes(buffer[16..20].try_into().expect("Error parsing height"));
                    let frag_data = buffer[20..len].to_vec();

                    let mut frag_map = FragmentsHandler::new(frag_num, width, height);

                    frag_map.insert(frag_id, frag_data);
                    imgs.insert(img_id, frag_map);

                    if frag_num == 1 {
                        id_ready = Some(img_id);
                    }

                } else {
                    let frag_data = buffer[8..len].to_vec();
                    let frag_map = imgs.get_mut(&img_id).expect("Error getting existing fragments map");
                    frag_map.insert(frag_id, frag_data);
                    if frag_map.is_full() {
                        id_ready = Some(img_id);
                    }
                }

                //remove all images until it find the one that is ready (old one are discarded)
                if let Some(id) = id_ready {
                    loop{
                        let (this_id, this_frag_handler) = imgs.pop_first().unwrap();
                        if this_id == id {
                            frag_ready = Some(this_frag_handler.map.values().cloned().collect::<Vec<_>>());
                            width_ready = this_frag_handler.width;
                            height_ready = this_frag_handler.height;
                            break;
                        }
                    }
                }
            }

            let frags = frag_ready.unwrap();
            let mut compressed_data = Vec::new();
            for frag in frags {
                compressed_data.extend_from_slice(&frag);
            }


            let mut decoder = GzDecoder::new(&compressed_data[..]);
            let mut decompressed_data = Vec::new();
            match decoder.read_to_end(&mut decompressed_data) {
                Ok(_) if !decompressed_data.is_empty() => {
                    let (w, h) = (width_ready, height_ready);
                    *image_buffer.lock().unwrap() = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &decompressed_data);
                    *image_ready.lock().unwrap() = true;
                }
                Ok(_) => {
                    eprintln!(
                        "Decompression successful but data is empty! Compressed data: {} bytes",
                        compressed_data.len()
                    );
                    continue; // Skip this frame and wait for the next one
                }
                Err(_e) => {
                    eprintln!("FAIL: {:?} byte", compressed_data.len());
                    continue; // Skip this frame
                }
            }
        }
    }

    pub async fn client_msg(socket: Arc<UdpSocket>) -> (u8, String) {
        let mut buf = [0; UDP_MAX_SIZE];
        match socket.recv_from(&mut buf).await {
            Ok((size, address)) if size > 0 => {
                (buf[0], address.to_string())
            }
            _ => {
                (255, "error".to_string())
            }
        }

    }

    pub async fn async_client_close_connection(socket: Arc<UdpSocket>, addr: String) {
        socket.send_to(&[CLOSE_CONNECTION_CODE], addr).await.unwrap();
    }

    pub fn get_address() -> String {
        let local_ip = local_ip().expect("Error getting local IP address").to_string();
        let address = format!("{local_ip}:{DEFAULT_PORT}");
        address
    }
}

pub mod network {
    use egui::ColorImage;
    use local_ip_address::local_ip;
    use std::collections::BTreeMap;
    use std::convert::TryInto;
    use std::io::{Read, Write};
    use std::sync::Arc;
    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;
    use tokio::net::UdpSocket;

    const DEFAULT_PORT: u16 = 8080;
    const UDP_MAX_SIZE: usize = 60_000;// bytes

    /// Splits the provided data slice at split_point.
    /// If data.len() <= split_point, returns (all_data, empty_vec).
    fn get_frag(data: &[u8], split_point: usize) -> (Vec<u8>, Vec<u8>) {
        if data.len() <= split_point {
            (data.to_vec(), Vec::new())
        } else {
            (data[..split_point].to_vec(), data[split_point..].to_vec())
        }
    }

    pub async fn async_establish_connection_server_side(address: String) -> (UdpSocket, String) {
        let socket = UdpSocket::bind(format!("{address}"))
            .await
            .expect("Error binding with listener");
        println!("SERVER: listening on {}", address);
        // Receive a message from any client to get its address
        let mut buf = [0u8; 1024];
        let (_, client_addr) = socket.recv_from(&mut buf).await.expect("Error receiving hello from client");
        println!("SERVER: connection established with client {}", client_addr);
        (socket, client_addr.to_string())
    }

    pub async fn async_establish_connection_client_side(server_addr: String) -> (UdpSocket, String) {
        let socket = UdpSocket::bind("0.0.0.0:0")
            .await
            .expect("Error connecting to socket server");
        socket.send_to("HELLO SERVER!".as_bytes(), server_addr.clone()).await.expect("Error sending hello to server");
        println!("CLIENT: connection established with {}", server_addr);
        (socket, "".to_string())
    }

    pub async fn send_image(img: ColorImage, socket: Arc<UdpSocket>, destination_addr: String) -> Result<(), eframe::Error>  {
        let width = img.width() as u32;
        let height = img.height() as u32;

        // Convert to RGBA8 and get the raw pixel data
        let raw_data = img.as_raw();

        // Compression
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&raw_data).expect("Error writing to encoder");
        let compressed_data = encoder.finish().expect("Error finishing encoder");

        // Conversion to bytes to be sent in the UDP packet
        let mut packet_number: u64 = 0;                 // 8 bytes when converted
        let width_bytes = width.to_be_bytes();   // 4 bytes
        let height_bytes = height.to_be_bytes(); // 4 bytes

        // Building first UDP packet
        let header_first_size = 21;
        let first_payload = UDP_MAX_SIZE - header_first_size;
        let subsequent_payload_size = UDP_MAX_SIZE - 9;

        let fragments_num: u32 = if compressed_data.len() <= first_payload {
            1
        } else {
            let remainder = compressed_data.len() - first_payload;
            1 + ((remainder as f64) / (subsequent_payload_size as f64)).ceil() as u32
        };
        let mut left_to_send = compressed_data;

        let (image_frag, remainder) = get_frag(&left_to_send, first_payload);
        left_to_send = remainder;

        let mut packet = Vec::with_capacity(UDP_MAX_SIZE);
        packet.extend_from_slice(&packet_number.to_be_bytes());
        packet.push(1); // first packet flag
        packet.extend_from_slice(&fragments_num.to_be_bytes());
        packet.extend_from_slice(&width_bytes);
        packet.extend_from_slice(&height_bytes);
        packet.extend_from_slice(&image_frag);

        // Sending first packet
        socket.send_to(&packet, destination_addr.clone()).await.expect("Error sending data");
        packet_number += 1;

        let header_size = 9;
        let payload_size = UDP_MAX_SIZE - header_size;

        // Send other packets
        while !left_to_send.is_empty() {
            let (frag, remainder) = get_frag(&left_to_send, payload_size);
            left_to_send = remainder;

            let mut packet = Vec::with_capacity(UDP_MAX_SIZE);
            packet.extend_from_slice(&packet_number.to_be_bytes());
            packet.push(0);
            packet.extend_from_slice(&frag);

            socket.send_to(&packet, destination_addr.clone()).await.expect("Error sending data");
            packet_number += 1;
        }

        Ok(())
    }

    pub async fn receive_image(socket: Arc<UdpSocket>, image_buffer: Arc<std::sync::Mutex<ColorImage>>, image_ready: Arc<std::sync::Mutex<bool>>) {
        let mut width: Option<u32>;
        let mut height: Option<u32>;
        let mut fragments: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
        let mut fragments_num: Option<u32>;
        let mut buffer = vec![0u8; UDP_MAX_SIZE + 10];
        let mut image_shield :usize = 2;
        loop {
            width = None;
            height = None;
            fragments.clear();
            fragments_num = None;

            println!("start receiving image");
            while fragments_num.is_none() || (fragments.len() as u32) < fragments_num.unwrap() {
                let (len, _) = socket.recv_from(&mut buffer).await.expect("Error receiving data");

                let packet_number = u64::from_be_bytes(buffer[0..8].try_into().expect("Error parsing packet number"));
                let first = buffer[8];

                if first == 1 {
                    image_shield -= 1;
                    if image_shield > 0 {
                        continue;
                    }
                    image_shield = 2;
                    println!("new frame received cleaning mem");
                    // If a new image arrives, discard the previous one
                    fragments.clear();
                    fragments_num = Some(u32::from_be_bytes(buffer[9..13].try_into().expect("Error parsing fragments number")));
                    width = Some(u32::from_be_bytes(buffer[13..17].try_into().expect("Error parsing width")));
                    height = Some(u32::from_be_bytes(buffer[17..21].try_into().expect("Error parsing height")));
                    let frag_data = buffer[21..len].to_vec();
                    fragments.insert(packet_number, frag_data);
                } else {
                    let frag_data = buffer[9..len].to_vec();
                    fragments.insert(packet_number, frag_data);
                }
            }

            let mut compressed_data = Vec::new();
            for frag in fragments.values() {
                compressed_data.extend_from_slice(frag);
            }


            println!("Decompression start");

            let mut decoder = GzDecoder::new(&compressed_data[..]);
            let mut decompressed_data = Vec::new();
            match decoder.read_to_end(&mut decompressed_data) {
                Ok(_) if !decompressed_data.is_empty() => {
                    if let (Some(w), Some(h)) = (width, height) {
                        println!("Success: {:?} byte", compressed_data.len());
                        *image_buffer.lock().unwrap() =
                            ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &decompressed_data);
                        *image_ready.lock().unwrap() = true;
                    } else {
                        eprintln!("Error: width or height not defined");
                    }
                }
                Ok(_) => {
                    eprintln!(
                        "Decompression successful but data is empty! Compressed data: {} bytes",
                        compressed_data.len()
                    );
                    continue; // Skip this frame and wait for the next one
                }
                Err(e) => {
                    eprintln!("FAIL: {:?} byte", compressed_data.len());
                    continue; // Skip this frame
                }
            }
        }
    }

    pub fn get_address() -> String {
        let local_ip = local_ip().expect("Error getting local IP address").to_string();
        let address = format!("{local_ip}:{DEFAULT_PORT}");
        address
    }
}

pub mod ui {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use iced::widget::{Container, Image};
    use iced::{Application, Command, Element, executor, Length, Subscription, Theme};
    use iced::widget::image::Handle;
    use iced::time;
    use time::{Duration, Instant};
    use xcap::image::RgbaImage;
    use crate::capture::capture::{capture, primary_monitor};

    const BUFF_SIZE : usize = 100;

    #[derive(Debug, Clone)]
    enum State {
        Rendering,
        StartTimer,
        Wait,
    }

    #[derive(Debug, Clone)]
    pub enum Message {
        NewFrame,
    }

    pub struct UserInterface{
        state: State,
        frame_handle: Handle,
        frames_queue: Arc<Mutex<VecDeque<RgbaImage>>>,
        timer : Instant,
    }


    impl Application for UserInterface {
        type Executor = executor::Default;
        type Message = Message;
        type Theme = Theme;
        type Flags = ();

        fn new(_flags: ()) -> (Self, Command<Message>) {
            let arc = Arc::new(Mutex::new(VecDeque::new()));
            let arc_clone = arc.clone();

            /* thread that capture the screen and saves it in a buffer*/
            thread::spawn(move ||{
                let mut wait_time = Duration::from_micros(0);
                loop {
                    let frame;
                    frame = match capture(primary_monitor().expect("no primary monitor found")) {
                        Ok(frame) => { frame },
                        Err(_) => {
                            eprint!("failed to capture frame");
                            continue;
                        }
                    };
                    let mut buff = (*arc).lock().unwrap();
                    if buff.len() == BUFF_SIZE {
                        buff.pop_front();
                        wait_time =  match wait_time.checked_add(Duration::from_micros(100)) {
                            None => { wait_time }
                            Some(d) => { d }
                        }
                    }
                    else {
                        if buff.len() == BUFF_SIZE {
                            wait_time = Duration::from_micros(0);
                        }
                    }
                    buff.push_back(frame);
                    //println!("thread is sleeping for {} microseconds \n buff_len: {}", wait_time.as_micros(), buff.len());
                    thread::sleep(wait_time);
                }
            });

            (
                Self{
                    state: State::StartTimer,
                    frame_handle: Handle::from_path("assets/no_signal.jpg"),
                    frames_queue: arc_clone,
                    timer : Instant::now(),
                },
                Command::none(),
            )

        }

        fn title(&self) -> String {
            String::from("Screen Share")
        }

        fn update(&mut self, message: Message) -> Command<Message> {
            println!("update called");
            match message {
                Message::NewFrame => {
                    match self.state {
                        State::StartTimer => {
                            println!("timer started");
                            self.timer = Instant::now();
                            self.state = State::Wait;
                        }
                        State::Wait => {
                            println!("waiting...");
                            if self.timer.elapsed() >= Duration::from_micros(16_667){
                                println!("time to render");
                                self.state = State::Rendering;
                            }
                        }
                        State::Rendering => {
                            println!("render started");
                            let mut v = self.frames_queue.lock().unwrap();
                            let frame =  match v.pop_front() {
                                None => {
                                    self.state = State::StartTimer;
                                    return Command::none();
                                }
                                Some(f) => {f}
                            };
                            self.frame_handle = Handle::from_pixels(frame.width(), frame.height(), frame.to_vec());
                            self.state = State::StartTimer;
                        }
                    }
                    Command::none()
                }
            }
        }

        fn view(&self) -> Element<Self::Message> {
            let image = Image::new(self.frame_handle.clone())
                .width(Length::Fill)
                .height(Length::Fill);

            Container::new(image)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x()
                .center_y()
                .into()
        }

        fn theme(&self) -> Theme {
            Theme::Dark
        }

        fn subscription(&self) -> Subscription<Message> {
            println!("subscription");
            time::every(Duration::from_micros(100)).map(|_| Message::NewFrame)
        }

    }
}
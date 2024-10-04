use std::vec::Vec;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};


#[derive(Clone)]
struct Indices {
    producer : usize,
    consumer: usize,
}

#[derive(Clone)]
struct AtomicIndices {
    indices : Arc<Mutex<Indices>>,
    pending_request : Arc<Mutex<bool>>,
}

impl AtomicIndices {
    fn new() -> Self {
        AtomicIndices {
            indices : Arc::new(Mutex::new(Indices {
                producer: 0,
                consumer: 1,
            })),
            pending_request: Arc::new(Mutex::new(false)),
        }
    }

    fn atomic_switch(&self) {
        let mut lock = self.indices.lock().unwrap();
        let temp = lock.producer;
        lock.producer = lock.consumer;
        lock.consumer = temp;
    }

    fn producer(&self) -> usize {
        self.indices.lock().unwrap().producer.clone()
    }

    fn consumer(&self) -> usize {
        self.indices.lock().unwrap().consumer.clone()
    }

    fn require_switch(&self) -> bool {   //return  = is_pending ?
        let mut p = self.pending_request.lock().unwrap();
        if *p {
            self.atomic_switch();
            *p = false;
        }
        else {
            *p = true;
        }
        p.clone()
    }
}

#[derive(Clone)]
pub struct DoubleBuffer<T:Send> {
    size: Arc<Mutex<usize>>,
    max_size: usize,
    buffers: Vec<Arc<Mutex<VecDeque<T>>>>,
    indices: AtomicIndices,
    cv: Arc<Condvar>,

}

impl<T:Send> DoubleBuffer<T> {
    pub fn new(start_size : usize) -> Self{
        DoubleBuffer {
            buffers: vec![Arc::new(Mutex::new(VecDeque::new())), Arc::new(Mutex::new(VecDeque::new()))],
            size: Arc::new(Mutex::new(start_size)),
            cv: Arc::new(Condvar::new()),
            indices: AtomicIndices::new(),
            max_size: start_size * 10,
        }
    }

    pub fn get_producer(&self) -> MutexGuard<'_, VecDeque<T>> {
        self.buffers[self.indices.producer()].lock().unwrap()
    }

    pub fn get_consumer(&self) -> MutexGuard<'_, VecDeque<T>> {
        self.buffers[self.indices.consumer()].lock().unwrap()
    }

    pub fn produce(&self, item: T) {
        let mut b = self.get_producer();
        if b.len() >= *self.size.lock().unwrap() {
            drop(b);
            match self.indices.require_switch() {
                true => {
                    //wait
                    let _guard = self.cv.wait_while(self.indices.pending_request.lock().unwrap(), |p| {*p == true}).unwrap();
                }
                false => {
                    //increase buffer size
                    if *self.size.lock().unwrap() < self.max_size {
                        *self.size.lock().unwrap() *= 2;
                    }
                    //notify
                    self.cv.notify_all();
                }
            }
        }
        else {
            b.push_back(item);
        }
    }

    pub fn consume(&self) -> Option<T> {
        let item = self.get_consumer().pop_front();
        if item.is_none() {
            match self.indices.require_switch() {
                true => {
                    //wait
                    let _guard = self.cv.wait_while(self.indices.pending_request.lock().unwrap(), |p| {*p == true}).unwrap();
                }
                false => {
                    //increase buffer size
                    if *self.size.lock().unwrap() < self.max_size {
                        *self.size.lock().unwrap() *= 2;
                    }
                    //notify
                    self.cv.notify_all();
                }
            }
        }
        item
    }

    pub fn consume_n(&self, n:usize) -> Option<Vec<T>> {
        let mut items: Vec<T> = Vec::new();
        let mut c = self.get_consumer();
        let mut i:usize = 0;

        while i < n {
            match c.pop_front() {
                None => {
                    break;
                }
                Some(item) => {
                    items.push(item);
                }
            }
            i += 1;
        }

        if items.is_empty() {
            match self.indices.require_switch() {
                true => {
                    //wait
                    let _guard = self.cv.wait_while(self.indices.pending_request.lock().unwrap(), |p| {*p == true}).unwrap();
                }
                false => {
                    //increase buffer size
                    if *self.size.lock().unwrap() < self.max_size {
                        *self.size.lock().unwrap() *= 2;
                    }
                    //notify
                    self.cv.notify_all();
                }
            }
            None
        } else {
            Some(items)
        }

    }

    pub fn reset(&self) {
        *self.indices.pending_request.lock().unwrap() = false;
        self.cv.notify_all();
        self.cv.notify_all();
        self.get_producer().clear();
        self.get_consumer().clear();
    }

}
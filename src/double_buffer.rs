use std::vec::Vec;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use crate::capture::capture::primary_monitor;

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
    max: usize,
    buffers: Vec<Arc<Mutex<VecDeque<T>>>>,
    indices: AtomicIndices,
    cv: Arc<Condvar>,
}

impl<T:Send> DoubleBuffer<T> {
    pub fn new(max_len : usize) -> Self{
        DoubleBuffer {
            buffers: vec![Arc::new(Mutex::new(VecDeque::new())), Arc::new(Mutex::new(VecDeque::new()))],
            max: max_len,
            cv: Arc::new(Condvar::new()),
            indices: AtomicIndices::new(),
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
        if b.len() >= self.max {
            drop(b);
            match self.indices.require_switch() {
                true => {
                    println!("producer sleep");
                    //wait
                    let _guard = self.cv.wait_while(self.indices.pending_request.lock().unwrap(), |p| {*p == true}).unwrap();
                    println!("producer wake");
                }
                false => {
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
                    println!("consumer sleep");
                    //wait
                    let _guard = self.cv.wait_while(self.indices.pending_request.lock().unwrap(), |p| {*p == true}).unwrap();
                    println!("consumer wake");
                }
                false => {
                    //notify
                    self.cv.notify_all();
                }
            }
        }
        item
    }

    pub fn reset(&self) {
        *self.indices.pending_request.lock().unwrap() = false;
        self.cv.notify_all();
        self.cv.notify_all();
        self.get_producer().clear();
        self.get_consumer().clear();
    }

}
//! Simge önbelleği: ilk istekte boş döner, arkada okunur, gelince haber verir.

use super::Bell;
use super::media::Cover;
use crate::shell::{self, Com};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;

type Icon = Option<Arc<Cover>>;

pub struct Icons {
    ask: Option<Sender<String>>,
    answers: Receiver<(String, Icon)>,
    known: RefCell<HashMap<String, Icon>>,
}

impl Icons {
    pub fn start(bell: Bell, side: i32) -> Self {
        let (ask, inbox) = channel::<String>();
        let (tx, answers) = channel();
        let _ = std::thread::Builder::new().name("simgeler".into()).stack_size(1024 * 1024).spawn(move || {
            let _com = Com::new();
            while let Ok(name) = inbox.recv() {
                let i = shell::icon(&name, side).map(Arc::new);
                if tx.send((name, i)).is_err() {
                    return;
                }
                bell.ring(0);
            }
        });
        Self { ask: Some(ask), answers, known: RefCell::default() }
    }

    pub fn get(&self, name: &str) -> Icon {
        let mut known = self.known.borrow_mut();
        known.extend(self.answers.try_iter());
        if let Some(i) = known.get(name) {
            return i.clone();
        }
        known.insert(name.into(), None);
        if let Some(a) = &self.ask {
            let _ = a.send(name.into());
        }
        None
    }

    /// Hiç simge vermez.
    pub fn none() -> Self {
        Self { ask: None, answers: channel().1, known: RefCell::default() }
    }
}

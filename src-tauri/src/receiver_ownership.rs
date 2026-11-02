use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct ReceiverOwnership {
    held: Arc<Mutex<bool>>,
}

impl ReceiverOwnership {
    pub fn reserve(&self) -> Result<ReceiverLease, String> {
        let mut held = self
            .held
            .lock()
            .map_err(|_| "receiver ownership state is unavailable".to_owned())?;
        if *held {
            return Err("the selected RTL-SDR is already owned by another expedition".into());
        }
        *held = true;
        Ok(ReceiverLease {
            ownership: self.clone(),
            released: false,
        })
    }

    fn release(&self) {
        if let Ok(mut held) = self.held.lock() {
            *held = false;
        }
    }
}

pub struct ReceiverLease {
    ownership: ReceiverOwnership,
    released: bool,
}

impl ReceiverLease {
    pub fn release(mut self) {
        self.released = true;
        self.ownership.release();
    }
}

impl Drop for ReceiverLease {
    fn drop(&mut self) {
        if !self.released {
            self.ownership.release();
        }
    }
}

//! The computer's speakers or headphones, through rodio.

use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};

use crate::output::{Output, OutputError};

/// The device the system plays sound through by default.
///
/// It is not `Send`: on some systems a sound stream must stay on the thread that opened
/// it. The player opens it on its own thread.
pub struct Speakers {
    device: MixerDeviceSink,
    sounds: rodio::Player,
    broken: Arc<AtomicBool>,
}

impl Speakers {
    pub fn open() -> Result<Self, OutputError> {
        let failed = |error: rodio::DeviceSinkError| OutputError::NoDevice(error.to_string());
        let broken = Arc::new(AtomicBool::new(false));
        let noticed = broken.clone();
        let mut device = DeviceSinkBuilder::from_default_device()
            .map_err(failed)?
            // The system reports here when the device goes away while it is in use.
            .with_error_callback(move |_| noticed.store(true, Ordering::SeqCst))
            .open_stream()
            .map_err(failed)?;
        // rodio prints to the terminal when a device is closed; there is nobody to read it.
        device.log_on_drop(false);
        let sounds = rodio::Player::connect_new(device.mixer());
        Ok(Self { device, sounds, broken })
    }
}

impl Output for Speakers {
    fn append(&mut self, samples: Vec<f32>, sample_rate: u32) {
        let (Some(mono), Some(rate)) = (NonZero::new(1_u16), NonZero::new(sample_rate)) else { return };
        self.sounds.append(SamplesBuffer::new(mono, rate, samples));
    }

    fn waiting(&mut self) -> usize {
        self.sounds.len()
    }

    fn position(&mut self) -> Duration {
        self.sounds.get_pos()
    }

    fn pause(&mut self) {
        self.sounds.pause();
    }

    fn resume(&mut self) {
        self.sounds.play();
    }

    fn clear(&mut self) {
        // A new queue in place of the old one, which stops when it is dropped. rodio's own
        // `clear` waits for the device to come round to it, and a paused device never does.
        let paused = self.sounds.is_paused();
        self.sounds = rodio::Player::connect_new(self.device.mixer());
        if paused {
            self.sounds.pause();
        }
    }

    fn healthy(&self) -> bool {
        !self.broken.load(Ordering::SeqCst)
    }
}

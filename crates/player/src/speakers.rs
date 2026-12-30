//! The computer's speakers or headphones, through rodio.

use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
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

/// A queue with nothing in it that is as loud as this one, and paused if this one is.
fn empty_like(sounds: &rodio::Player, mixer: &Mixer) -> rodio::Player {
    let empty = rodio::Player::connect_new(mixer);
    empty.set_volume(sounds.volume());
    if sounds.is_paused() {
        empty.pause();
    }
    empty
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

    /// rodio takes it over every 5 ms of the sound. Whoever wants it to change without being
    /// heard to jump changes it a little at a time.
    fn set_volume(&mut self, volume: f32) {
        self.sounds.set_volume(volume);
    }

    fn clear(&mut self) {
        // A new queue in place of the old one, which stops when it is dropped. rodio's own
        // `clear` waits for the device to come round to it, and a paused device never does.
        self.sounds = empty_like(&self.sounds, self.device.mixer());
    }

    fn healthy(&self) -> bool {
        !self.broken.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emptied_queue_is_as_loud_as_before_and_what_was_in_it_is_gone() {
        // What the device would be given, without a device.
        let (mono, rate) = (NonZero::new(1).unwrap(), NonZero::new(24_000).unwrap());
        let (mixer, given) = rodio::mixer::mixer(mono, rate);
        let sound = |loudest: f32| SamplesBuffer::new(mono, rate, vec![loudest; 24_000]);
        let mut sounds = rodio::Player::connect_new(&mixer);
        sounds.set_volume(0.25);
        sounds.append(sound(0.8));
        sounds = empty_like(&sounds, &mixer);
        sounds.append(sound(0.4));
        let loudest = given.take(48_000).fold(0.0, f32::max);
        assert!((loudest - 0.1).abs() < 0.0001, "{loudest}");

        assert!(!sounds.is_paused());
        sounds.pause();
        assert!(empty_like(&sounds, &mixer).is_paused());
    }
}

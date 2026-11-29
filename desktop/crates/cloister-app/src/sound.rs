//! The audio layer: plays the celebration sounds through the system's default output with
//! rodio, so they follow the system volume and mute like any other app's. The model decides
//! whether and what to play ([`Sounds`]); this only plays a [`Sound`] by its id.
//!
//! The files are placeholders, synthesised by `assets/sounds/generate.py` (see
//! `assets/sounds/ORIGIN.txt`). The designed set (#25) replaces them by the same names.
//!
//! [`Sounds`]: cloister_app_model::Sounds

use std::io::Cursor;
use std::sync::mpsc::{channel, Sender};
use std::sync::LazyLock;

use cloister_app_model::{Sound, SoundOutput};

/// The WAV file for `sound`, keyed by its id.
pub fn file(sound: Sound) -> &'static [u8] {
    match sound {
        Sound::StoneSettles => include_bytes!("../assets/sounds/stone_settles.wav"),
        Sound::ShutdownBell => include_bytes!("../assets/sounds/shutdown_bell.wav"),
        Sound::LookBack => include_bytes!("../assets/sounds/look_back.wav"),
        Sound::MilestoneChime => include_bytes!("../assets/sounds/milestone_chime.wav"),
    }
}

/// Plays on the system's default output, off the UI thread.
pub struct Speakers;

/// One audio thread for the process: it opens the default output for each sound and closes
/// it after, so a switch of output (headphones in) is followed and nothing holds the device.
static PLAYER: LazyLock<Sender<Sound>> = LazyLock::new(|| {
    let (send, receive) = channel::<Sound>();
    std::thread::Builder::new()
        .name("cloister-sound".into())
        .spawn(move || {
            for sound in receive {
                let Ok(mut sink) = rodio::DeviceSinkBuilder::open_default_sink() else {
                    // No output device: celebrations stay silent.
                    continue;
                };
                sink.log_on_drop(false);
                if let Ok(player) = rodio::play(sink.mixer(), Cursor::new(file(sound))) {
                    player.sleep_until_end();
                }
            }
        })
        .expect("the sound thread starts");
    send
});

impl SoundOutput for Speakers {
    fn play(&self, sound: Sound) {
        let _ = PLAYER.send(sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sound id has a placeholder file that rodio decodes (nothing is played).
    #[test]
    fn every_sound_has_a_placeholder_that_decodes() {
        for sound in Sound::ALL {
            let decoder = rodio::Decoder::try_from(Cursor::new(file(sound)));
            assert!(decoder.is_ok(), "{} decodes", sound.id());
        }
    }
}

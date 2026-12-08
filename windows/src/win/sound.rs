//! Plays the feedback sounds from memory.

use std::sync::OnceLock;

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

use crate::feedback::{wav, Sound};

pub fn play(sound: Sound) {
    static CONVERTED: OnceLock<Vec<u8>> = OnceLock::new();
    static UNDONE: OnceLock<Vec<u8>> = OnceLock::new();
    let cell = match sound {
        Sound::Converted => &CONVERTED,
        Sound::Undone => &UNDONE,
    };
    let data = cell.get_or_init(|| wav(sound));
    // SAFETY: with SND_MEMORY the pointer is a whole WAV file; it is static,
    // so it outlives the asynchronous playback.
    unsafe {
        PlaySoundW(
            data.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

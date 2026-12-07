//! Feedback that is not text: short sounds and the autostart command.
//! Pure logic; the shell plays the sounds and writes the registry.

use klavko_core::ActionKind;

/// Short sounds, like the macOS "Tink" and "Pop".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// A word or a selection was converted.
    Converted,
    /// A correction was undone with Backspace.
    Undone,
}

impl Sound {
    pub fn for_action(kind: ActionKind) -> Self {
        if kind == ActionKind::Undo {
            Sound::Undone
        } else {
            Sound::Converted
        }
    }
}

const RATE: u32 = 22_050;

/// The sound as a WAV file (16-bit mono PCM), synthesised so no audio files
/// are bundled: a high, quickly fading tick, or a lower falling pop.
pub fn wav(sound: Sound) -> Vec<u8> {
    let (ms, volume, start_hz, end_hz, decay) = match sound {
        Sound::Converted => (70.0, 0.22, 2000.0, 2000.0, 60.0),
        Sound::Undone => (60.0, 0.28, 700.0, 350.0, 45.0),
    };
    let n = (RATE as f32 * ms / 1000.0) as usize;
    let mut phase = 0.0f32;
    let samples: Vec<i16> = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let hz = start_hz + (end_hz - start_hz) * t;
            phase += std::f32::consts::TAU * hz / RATE as f32;
            // Short fade-in avoids a click; exponential fade-out.
            let attack = (i as f32 / 40.0).min(1.0);
            let envelope = attack * (-decay * t / 10.0).exp() * (1.0 - t);
            (phase.sin() * envelope * volume * i16::MAX as f32) as i16
        })
        .collect();
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes()); // bytes per second
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Name of the value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub const AUTOSTART_NAME: &str = "Klavko";

/// The command Windows runs at sign-in: the quoted path to `klavko.exe`.
pub fn autostart_command(exe: &str) -> String {
    format!("\"{exe}\"")
}

/// Whether the registered command starts this very `exe` (an old copy in
/// another folder does not count).
pub fn autostart_matches(command: &str, exe: &str) -> bool {
    command.trim().trim_matches('"').eq_ignore_ascii_case(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_files_are_valid() {
        for s in [Sound::Converted, Sound::Undone] {
            let w = wav(s);
            assert_eq!(&w[..4], b"RIFF");
            assert_eq!(&w[8..16], b"WAVEfmt ");
            let riff = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            assert_eq!(riff + 8, w.len());
            let data = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
            assert_eq!(data + 44, w.len());
            // Short (under 0.1 s), not silent, and fading to silence.
            assert!(w.len() < 44 + 2 * RATE as usize / 10);
            let samples: Vec<i16> = w[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| i16::from_le_bytes(*c))
                .collect();
            assert!(samples.iter().any(|s| s.unsigned_abs() > 1000));
            assert!(samples.last().unwrap().unsigned_abs() < 50);
        }
    }

    #[test]
    fn sounds_for_actions() {
        assert_eq!(Sound::for_action(ActionKind::Undo), Sound::Undone);
        assert_eq!(Sound::for_action(ActionKind::AutoConvert), Sound::Converted);
        assert_eq!(Sound::for_action(ActionKind::Manual), Sound::Converted);
    }

    #[test]
    fn autostart() {
        let exe = r"C:\Program Files\Klavko\klavko.exe";
        let cmd = autostart_command(exe);
        assert_eq!(cmd, r#""C:\Program Files\Klavko\klavko.exe""#);
        assert!(autostart_matches(&cmd, exe));
        assert!(autostart_matches(
            r#""c:\program files\klavko\KLAVKO.exe" "#,
            exe
        ));
        assert!(!autostart_matches(r#""D:\old\klavko.exe""#, exe));
    }
}

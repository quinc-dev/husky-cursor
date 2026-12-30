use std::f32::consts::TAU;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Tap,
    Bark,
    Purr,
    Dizzy,
    Catch,
}

/// Zero-asset procedural WAV sound bank played asynchronously from memory via Win32 `PlaySoundW`.
pub struct SoundBank {
    tap: Vec<u8>,
    bark: Vec<u8>,
    purr: Vec<u8>,
    dizzy: Vec<u8>,
    catch: Vec<u8>,
    last_tap: Instant,
    last_react: Instant,
}

impl SoundBank {
    pub fn new() -> Self {
        let past = Instant::now() - Duration::from_secs(5);
        Self {
            tap: build_wav(&synth_tap()),
            bark: build_wav(&synth_bark()),
            purr: build_wav(&synth_purr()),
            dizzy: build_wav(&synth_dizzy()),
            catch: build_wav(&synth_catch()),
            last_tap: past,
            last_react: past,
        }
    }

    pub fn play(&mut self, sfx: Sfx, enabled: bool) {
        if !enabled {
            return;
        }
        let now = Instant::now();
        let buf = match sfx {
            Sfx::Tap => {
                if now.duration_since(self.last_tap) < Duration::from_millis(120) {
                    return;
                }
                self.last_tap = now;
                &self.tap
            }
            Sfx::Bark => {
                if now.duration_since(self.last_react) < Duration::from_millis(380) {
                    return;
                }
                self.last_react = now;
                &self.bark
            }
            Sfx::Purr => {
                if now.duration_since(self.last_react) < Duration::from_millis(420) {
                    return;
                }
                self.last_react = now;
                &self.purr
            }
            Sfx::Dizzy => {
                if now.duration_since(self.last_react) < Duration::from_millis(480) {
                    return;
                }
                self.last_react = now;
                &self.dizzy
            }
            Sfx::Catch => {
                self.last_react = now;
                &self.catch
            }
        };
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(buf.as_ptr() as *const u16),
                None,
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}

/// Encodes normalized mono `[-1, 1]` samples into a standard 16-bit PCM RIFF WAV buffer.
pub fn build_wav(samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let file_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // Byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // Block align
    out.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let pcm = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

fn synth_tap() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.055) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = (1.0 - i as f32 / n as f32).powf(2.4);
            let freq = 420.0 * (-t * 24.0).exp() + 140.0;
            phase += TAU * freq / SAMPLE_RATE as f32;
            phase.sin() * env * 0.14
        })
        .collect()
}

fn synth_bark() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.16) as usize;
    let mut phase = 0.0f32;
    let mut seed = 0x1234_5678u32;
    (0..n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let attack = (u / 0.12).min(1.0);
            let decay = (1.0 - ((u - 0.12).max(0.0) / 0.88)).powf(1.8);
            let env = attack * decay;
            let pitch = if u < 0.35 {
                280.0 + 250.0 * (u / 0.35)
            } else {
                530.0 - 270.0 * ((u - 0.35) / 0.65)
            };
            phase += TAU * pitch / SAMPLE_RATE as f32;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
            let tone = phase.sin() * 0.72 + (phase * 2.0).sin() * 0.22 + noise * 0.08 * (1.0 - u);
            tone * env * 0.22
        })
        .collect()
}

fn synth_purr() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.24) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let (freq, local_u) = if u < 0.45 {
                (523.25, u / 0.45) // C5
            } else {
                (659.25, (u - 0.45) / 0.55) // E5
            };
            let env = (local_u * 8.0).min(1.0) * (1.0 - local_u).powf(1.6);
            phase += TAU * freq / SAMPLE_RATE as f32;
            (phase.sin() * 0.8 + (phase * 2.0).sin() * 0.16) * env * 0.18
        })
        .collect()
}

fn synth_dizzy() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.28) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let t = i as f32 / SAMPLE_RATE as f32;
            let wobble = (t * TAU * 11.5).sin() * 110.0;
            let freq = 460.0 - 110.0 * u + wobble;
            let env = (u * 10.0).min(1.0) * (1.0 - u).powf(1.3);
            phase += TAU * freq / SAMPLE_RATE as f32;
            phase.sin() * env * 0.16
        })
        .collect()
}

fn synth_catch() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.20) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let (freq, local_u) = if u < 0.42 {
                (493.88 + 140.0 * (u / 0.42), u / 0.42)
            } else {
                let v = (u - 0.42) / 0.58;
                (587.33 + 196.0 * v, v)
            };
            let env = (local_u * 9.0).min(1.0) * (1.0 - local_u).powf(1.7);
            phase += TAU * freq / SAMPLE_RATE as f32;
            (phase.sin() * 0.78 + (phase * 2.0).sin() * 0.18) * env * 0.20
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_and_signal_are_valid() {
        let samples = synth_bark();
        assert!(samples.len() > 1000);
        let peak = samples.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
        assert!(peak > 0.05 && peak <= 1.0, "unexpected bark peak {peak}");

        let wav = build_wav(&samples);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + samples.len() * 2);
    }
}

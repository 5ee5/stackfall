//! Procedural sound effects. Every sound is synthesized at startup into a mono 16-bit WAV in memory,
//! so the game ships with no audio asset files. Pure code: no macroquad, unit-testable.

pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Move,
    Rotate,
    Hold,
    Lock,
    HardDrop,
    Clear1,
    Clear2,
    Clear3,
    Quad,
    LevelUp,
    GameOver,
    Pause,
    Resume,
    Start,
}

impl Sfx {
    pub const ALL: [Sfx; 14] = [
        Sfx::Move,
        Sfx::Rotate,
        Sfx::Hold,
        Sfx::Lock,
        Sfx::HardDrop,
        Sfx::Clear1,
        Sfx::Clear2,
        Sfx::Clear3,
        Sfx::Quad,
        Sfx::LevelUp,
        Sfx::GameOver,
        Sfx::Pause,
        Sfx::Resume,
        Sfx::Start,
    ];
}

/// Number of pre-rendered combo pings (each one a step higher in pitch).
pub const COMBO_STEPS: usize = 10;

#[derive(Clone, Copy, Debug)]
enum Wave {
    Sine,
    Triangle,
    Square(f32),
    Saw,
    Noise,
    /// Sine plus inharmonic partials that decay faster, for a bell/chime timbre.
    Bell,
}

#[derive(Clone, Copy, Debug)]
struct Tone {
    start: f32,
    dur: f32,
    f0: f32,
    f1: f32,
    wave: Wave,
    vol: f32,
    attack: f32,
    /// One-pole low-pass cutoff in Hz.
    lowpass: Option<f32>,
}

impl Tone {
    fn new(start: f32, dur: f32, f0: f32, f1: f32, wave: Wave, vol: f32) -> Self {
        Self {
            start,
            dur,
            f0,
            f1,
            wave,
            vol,
            attack: 0.002,
            lowpass: None,
        }
    }

    fn lp(mut self, hz: f32) -> Self {
        self.lowpass = Some(hz);
        self
    }

    fn attack(mut self, s: f32) -> Self {
        self.attack = s;
        self
    }
}

/// Frequency of a note, in semitones relative to A4 (440 Hz).
fn note(semitones: i32) -> f32 {
    440.0 * 2f32.powf(semitones as f32 / 12.0)
}

const C5: i32 = 3;

fn render_tones(tones: &[Tone]) -> Vec<f32> {
    let total = tones.iter().map(|t| t.start + t.dur).fold(0.0f32, f32::max);
    let len = (total * RATE as f32).ceil() as usize + 1;
    let mut out = vec![0.0f32; len];
    let mut noise_state: u32 = 0x1234_5678;

    for t in tones {
        let start = (t.start * RATE as f32) as usize;
        let n = (t.dur * RATE as f32) as usize;
        let decay_k = 6.9 / t.dur; // ~-60 dB by the end
        let fade = (0.004 * RATE as f32) as usize;
        let mut phase = 0.0f32;
        let mut lp_state = 0.0f32;
        let lp_alpha = t.lowpass.map(|hz| {
            let rc = 1.0 / (std::f32::consts::TAU * hz);
            let dt = 1.0 / RATE as f32;
            dt / (rc + dt)
        });

        for i in 0..n {
            let time = i as f32 / RATE as f32;
            let progress = i as f32 / n as f32;
            let freq = t.f0 * (t.f1 / t.f0).powf(progress);
            phase = (phase + freq / RATE as f32).fract();
            let p = phase * std::f32::consts::TAU;

            let mut s = match t.wave {
                Wave::Sine => p.sin(),
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Square(duty) => {
                    if phase < duty {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Wave::Saw => 2.0 * phase - 1.0,
                Wave::Noise => {
                    noise_state ^= noise_state << 13;
                    noise_state ^= noise_state >> 17;
                    noise_state ^= noise_state << 5;
                    (noise_state as f32 / u32::MAX as f32) * 2.0 - 1.0
                }
                Wave::Bell => {
                    let fast = (-time * decay_k * 2.5).exp();
                    p.sin() * 0.7
                        + (p * 2.76).sin() * 0.25 * fast
                        + (p * 5.40).sin() * 0.12 * fast
                        + (p * 2.0).sin() * 0.15
                }
            };

            if let Some(a) = lp_alpha {
                lp_state += a * (s - lp_state);
                s = lp_state;
            }

            let attack = if t.attack > 0.0 {
                (time / t.attack).min(1.0)
            } else {
                1.0
            };
            let release = if i + fade > n {
                (n - i) as f32 / fade as f32
            } else {
                1.0
            };
            let env = attack * (-time * decay_k).exp() * release;

            if let Some(o) = out.get_mut(start + i) {
                *o += s * env * t.vol;
            }
        }
    }

    // Gentle soft clip so layered sounds never hard-clip.
    for s in &mut out {
        *s = (*s * 1.2).tanh() / 1.2f32.tanh();
    }
    out
}

fn arpeggio(semis: &[i32], spacing: f32, dur: f32, wave: Wave, vol: f32) -> Vec<Tone> {
    semis
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let f = note(s);
            Tone::new(i as f32 * spacing, dur, f, f, wave, vol)
        })
        .collect()
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    use Wave::*;
    let tones: Vec<Tone> = match sfx {
        Sfx::Move => vec![Tone::new(0.0, 0.035, 1250.0, 1050.0, Triangle, 0.22).lp(5000.0)],
        Sfx::Rotate => vec![
            Tone::new(0.0, 0.07, 640.0, 1150.0, Square(0.25), 0.14).lp(3500.0),
            Tone::new(0.0, 0.05, 1280.0, 2300.0, Sine, 0.08),
        ],
        Sfx::Hold => vec![
            Tone::new(0.0, 0.16, 380.0, 820.0, Sine, 0.35).attack(0.01),
            Tone::new(0.03, 0.16, 760.0, 1300.0, Triangle, 0.14).attack(0.01),
        ],
        Sfx::Lock => vec![
            Tone::new(0.0, 0.09, 230.0, 90.0, Sine, 0.5),
            Tone::new(0.0, 0.035, 1.0, 1.0, Noise, 0.18).lp(2600.0),
        ],
        Sfx::HardDrop => vec![
            Tone::new(0.0, 0.26, 170.0, 38.0, Sine, 0.85),
            Tone::new(0.0, 0.14, 1.0, 1.0, Noise, 0.5).lp(1500.0),
            Tone::new(0.0, 0.02, 2200.0, 1500.0, Triangle, 0.18),
        ],
        Sfx::Clear1 | Sfx::Clear2 | Sfx::Clear3 => {
            let n = match sfx {
                Sfx::Clear1 => 2,
                Sfx::Clear2 => 3,
                _ => 4,
            };
            let mut t = arpeggio(&[C5, C5 + 4, C5 + 7, C5 + 12][..n], 0.055, 0.5, Bell, 0.28);
            // Airy sweep underneath.
            t.push(
                Tone::new(0.0, 0.3, 1.0, 1.0, Noise, 0.12)
                    .lp(5000.0)
                    .attack(0.05),
            );
            t
        }
        Sfx::Quad => {
            let mut t = arpeggio(
                &[C5, C5 + 4, C5 + 7, C5 + 12, C5 + 16, C5 + 19],
                0.06,
                0.8,
                Bell,
                0.26,
            );
            for s in [C5 - 12, C5 - 8, C5 - 5] {
                let f = note(s);
                t.push(
                    Tone::new(0.05, 1.1, f, f, Square(0.5), 0.07)
                        .lp(2200.0)
                        .attack(0.03),
                );
            }
            t.push(Tone::new(0.0, 0.5, 120.0, 50.0, Sine, 0.6));
            t.push(
                Tone::new(0.0, 0.5, 1.0, 1.0, Noise, 0.14)
                    .lp(6000.0)
                    .attack(0.08),
            );
            t
        }
        Sfx::LevelUp => {
            let g5 = C5 + 7;
            let mut t = arpeggio(
                &[g5, g5 + 4, g5 + 7, g5 + 12],
                0.075,
                0.22,
                Square(0.5),
                0.1,
            )
            .into_iter()
            .map(|t| t.lp(3200.0))
            .collect::<Vec<_>>();
            t.push(Tone::new(0.3, 0.8, note(g5 + 12), note(g5 + 12), Bell, 0.3));
            t
        }
        Sfx::GameOver => {
            let semis = [0, -4, -7, -12];
            let mut t: Vec<Tone> = semis
                .iter()
                .enumerate()
                .map(|(i, &s)| {
                    let f = note(s);
                    let dur = if i == 3 { 1.3 } else { 0.5 };
                    let end = if i == 3 { f * 0.94 } else { f };
                    Tone::new(i as f32 * 0.26, dur, f, end, Saw, 0.2)
                        .lp(1100.0)
                        .attack(0.01)
                })
                .collect();
            t.push(Tone::new(0.78, 1.3, 55.0, 45.0, Sine, 0.35).attack(0.02));
            t
        }
        Sfx::Pause => vec![
            Tone::new(0.0, 0.06, 880.0, 880.0, Triangle, 0.22),
            Tone::new(0.07, 0.09, 587.0, 587.0, Triangle, 0.22),
        ],
        Sfx::Resume => vec![
            Tone::new(0.0, 0.06, 587.0, 587.0, Triangle, 0.22),
            Tone::new(0.07, 0.09, 880.0, 880.0, Triangle, 0.22),
        ],
        Sfx::Start => arpeggio(&[C5, C5 + 7, C5 + 12], 0.06, 0.25, Triangle, 0.22),
    };
    render_tones(&tones)
}

/// A bright ping for combo chains, one major-scale step higher per chain level.
pub fn combo_ping(step: usize) -> Vec<f32> {
    let f = note(C5 + 12 + combo_semitone(step));
    render_tones(&[
        Tone::new(0.12, 0.3, f, f, Wave::Bell, 0.22),
        Tone::new(0.12, 0.15, f * 2.0, f * 2.0, Wave::Triangle, 0.06),
    ])
}

fn combo_semitone(step: usize) -> i32 {
    const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    SCALE[step % 7] + 12 * (step / 7) as i32
}

/// Encode mono f32 samples (-1..1) as a 16-bit PCM WAV file.
pub fn to_wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, samples: &[f32]) {
        assert!(samples.len() > 100, "{name} too short");
        assert!(samples.iter().all(|s| s.is_finite()), "{name} has NaN/inf");
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.05, "{name} is silent (peak {peak})");
        assert!(peak <= 1.0, "{name} clips (peak {peak})");
        // Ends quietly, so there's no click.
        assert!(samples.last().unwrap().abs() < 0.01, "{name} ends abruptly");
    }

    #[test]
    fn every_sound_renders_cleanly() {
        for sfx in Sfx::ALL {
            check(&format!("{sfx:?}"), &render(sfx));
        }
        for step in 0..COMBO_STEPS {
            check(&format!("combo {step}"), &combo_ping(step));
        }
    }

    #[test]
    fn wav_round_trips_through_a_real_decoder() {
        let samples = render(Sfx::Quad);
        let wav = to_wav(&samples);
        let reader = hound::WavReader::new(std::io::Cursor::new(wav)).expect("valid wav");
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, RATE);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(reader.len() as usize, samples.len());
    }

    #[test]
    fn combo_pings_rise_in_pitch() {
        for s in 1..COMBO_STEPS {
            assert!(combo_semitone(s) > combo_semitone(s - 1));
        }
    }

    /// `SFX_DUMP_DIR=/some/dir cargo test dump_wavs -- --ignored` writes every effect as a .wav to audition.
    #[test]
    #[ignore]
    fn dump_wavs() {
        let dir = std::env::var("SFX_DUMP_DIR").expect("set SFX_DUMP_DIR");
        std::fs::create_dir_all(&dir).unwrap();
        for sfx in Sfx::ALL {
            let samples = render(sfx);
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
            println!(
                "{sfx:?}: {:.2}s peak {peak:.2} rms {rms:.3}",
                samples.len() as f32 / RATE as f32
            );
            std::fs::write(format!("{dir}/{sfx:?}.wav"), to_wav(&samples)).unwrap();
        }
        for step in 0..COMBO_STEPS {
            std::fs::write(format!("{dir}/combo{step}.wav"), to_wav(&combo_ping(step))).unwrap();
        }
    }
}

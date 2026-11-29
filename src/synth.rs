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
    /// Hold at full level and fade over the last quarter (horns, whistles) instead of decaying.
    held: bool,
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
            held: false,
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

    fn held(mut self) -> Self {
        self.held = true;
        self
    }
}

/// Frequency of a note, in semitones relative to A4 (440 Hz).
fn note(semitones: i32) -> f32 {
    440.0 * 2f32.powf(semitones as f32 / 12.0)
}

const C5: i32 = 3;
const G4: i32 = -2;
const G5: i32 = 10;
const A5: i32 = 12;
const D6: i32 = 17;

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
            let body = if t.held {
                ((1.0 - progress) / 0.25).min(1.0)
            } else {
                (-time * decay_k).exp()
            };
            let env = attack * body * release;

            if let Some(o) = out.get_mut(start + i) {
                *o += s * env * t.vol;
            }
        }
    }

    // Gentle soft clip so layered sounds never hard-clip.
    for s in &mut out {
        *s = s.tanh();
    }
    out
}

/// Steel on steel: inharmonic partials over a short noisy strike.
fn clank(start: f32, base: f32, vol: f32, dur: f32) -> Vec<Tone> {
    let mut t: Vec<Tone> = [(1.0, 1.0), (2.31, 0.7), (3.78, 0.5), (5.12, 0.3)]
        .iter()
        .map(|&(ratio, amp)| {
            let f = base * ratio;
            Tone::new(start, dur / ratio.sqrt(), f, f, Wave::Sine, vol * amp)
        })
        .collect();
    t.push(Tone::new(start, 0.02, 1.0, 1.0, Wave::Noise, vol * 1.2).lp(5000.0));
    t
}

/// A ship's horn: two reedy notes a fifth apart, with a slight scoop up into pitch.
fn horn(start: f32, dur: f32, root: f32, vol: f32) -> Vec<Tone> {
    let mut t = Vec::new();
    for f in [root, root * 1.5] {
        t.push(
            Tone::new(start, dur, f * 0.96, f, Wave::Saw, vol)
                .lp(1200.0)
                .attack(0.04)
                .held(),
        );
        t.push(
            Tone::new(start, dur, f * 0.96, f, Wave::Square(0.5), vol * 0.5)
                .lp(700.0)
                .attack(0.04)
                .held(),
        );
    }
    t
}

/// A steam whistle toot.
fn whistle(start: f32, dur: f32, f: f32, vol: f32) -> Vec<Tone> {
    vec![
        Tone::new(start, dur, f * 0.98, f, Wave::Sine, vol)
            .attack(0.015)
            .held(),
        Tone::new(start, dur, f * 1.5 * 0.98, f * 1.5, Wave::Sine, vol * 0.35)
            .attack(0.015)
            .held(),
        Tone::new(start, dur, 1.0, 1.0, Wave::Noise, vol * 0.15)
            .lp(6000.0)
            .attack(0.01)
            .held(),
    ]
}

/// Ship's bell rung `n` times, each ding a step higher.
fn dings(n: usize, vol: f32) -> Vec<Tone> {
    [G5, G5 + 4, G5 + 7, G5 + 12]
        .iter()
        .take(n)
        .enumerate()
        .map(|(i, &s)| {
            let f = note(s);
            Tone::new(i as f32 * 0.11, 0.7, f, f, Wave::Bell, vol)
        })
        .collect()
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    use Wave::*;
    let tones: Vec<Tone> = match sfx {
        // Ratchet tick of the trolley stepping along the beam.
        Sfx::Move => vec![
            Tone::new(0.0, 0.025, 1900.0, 1500.0, Triangle, 0.18).lp(6000.0),
            Tone::new(0.0, 0.012, 1.0, 1.0, Noise, 0.14).lp(7000.0),
        ],
        // Winch ratchet: two quick clicks.
        Sfx::Rotate => vec![
            Tone::new(0.0, 0.022, 1500.0, 1300.0, Triangle, 0.2).lp(6000.0),
            Tone::new(0.0, 0.012, 1.0, 1.0, Noise, 0.14).lp(7000.0),
            Tone::new(0.035, 0.03, 1700.0, 1400.0, Triangle, 0.2).lp(6000.0),
            Tone::new(0.035, 0.012, 1.0, 1.0, Noise, 0.14).lp(7000.0),
        ],
        // The crane's motor whirs as it swaps the piece.
        Sfx::Hold => vec![
            Tone::new(0.0, 0.2, 170.0, 330.0, Saw, 0.26)
                .lp(900.0)
                .attack(0.02),
            Tone::new(0.0, 0.2, 340.0, 660.0, Sine, 0.24).attack(0.02),
        ],
        // A container set down: a thump and a clank.
        Sfx::Lock => {
            let mut t = vec![Tone::new(0.0, 0.12, 170.0, 70.0, Sine, 0.5)];
            t.extend(clank(0.0, 610.0, 0.09, 0.2));
            t
        }
        // Dropped from height: a boom, a heavier clank and the chains rattling.
        Sfx::HardDrop => {
            let mut t = vec![
                Tone::new(0.0, 0.32, 130.0, 35.0, Sine, 0.85),
                Tone::new(0.0, 0.16, 1.0, 1.0, Noise, 0.4).lp(1200.0),
            ];
            t.extend(clank(0.0, 410.0, 0.12, 0.35));
            for (i, at) in [0.05f32, 0.085, 0.115, 0.16].iter().enumerate() {
                t.push(Tone::new(*at, 0.025, 1.0, 1.0, Noise, 0.13 - i as f32 * 0.02).lp(6000.0));
            }
            t
        }
        Sfx::Clear1 => dings(1, 0.3),
        Sfx::Clear2 => dings(2, 0.3),
        Sfx::Clear3 => dings(3, 0.3),
        // Four lines: the ship answers with its horn, toot-tooooot, and the bell rings out.
        Sfx::Quad => {
            let mut t = horn(0.0, 0.2, note(G4 - 12), 0.17);
            t.extend(horn(0.3, 0.95, note(G4 - 12), 0.17));
            t.extend(dings(4, 0.22).into_iter().map(|mut d| {
                d.start += 0.35;
                d
            }));
            t.push(Tone::new(0.3, 0.5, 110.0, 50.0, Sine, 0.45));
            t
        }
        // Steam whistle, toot toot, then a ding.
        Sfx::LevelUp => {
            let mut t = whistle(0.0, 0.14, note(D6), 0.16);
            t.extend(whistle(0.2, 0.22, note(D6), 0.16));
            t.push(Tone::new(
                0.48,
                0.8,
                note(G5 + 12),
                note(G5 + 12),
                Bell,
                0.25,
            ));
            t
        }
        // The bay's full: a low foghorn, two long blasts, the second sagging.
        Sfx::GameOver => {
            let root = note(G4 - 24);
            let mut t = horn(0.0, 0.8, root, 0.26);
            let mut second = horn(1.0, 1.4, root, 0.26);
            for tone in &mut second {
                tone.f1 *= 0.94;
            }
            t.extend(second);
            t
        }
        Sfx::Pause => {
            let mut t = whistle(0.0, 0.07, note(D6), 0.14);
            t.extend(whistle(0.09, 0.1, note(A5), 0.14));
            t
        }
        Sfx::Resume => {
            let mut t = whistle(0.0, 0.07, note(A5), 0.14);
            t.extend(whistle(0.09, 0.1, note(D6), 0.14));
            t
        }
        // Shift starts: one toot and a ding.
        Sfx::Start => {
            let mut t = whistle(0.0, 0.2, note(D6), 0.14);
            t.push(Tone::new(0.25, 0.6, note(G5), note(G5), Bell, 0.22));
            t
        }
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

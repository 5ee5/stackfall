//! Procedurally synthesized background music: an original 16-bar synthwave loop in A minor,
//! rendered as four stems that loop in sync. The game fades stems in and out with the level.
//! Pure code: no macroquad, unit-testable.

use crate::synth::RATE;

pub const BPM: f32 = 120.0;
pub const BEAT: f32 = 60.0 / BPM;
pub const BAR: f32 = BEAT * 4.0;
pub const BARS: usize = 16;
pub const LOOP_SECONDS: f32 = BAR * BARS as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stem {
    /// Pads and bass, with a sidechain-style pump.
    Base,
    Arp,
    Drums,
    Lead,
}

impl Stem {
    pub const ALL: [Stem; 4] = [Stem::Base, Stem::Arp, Stem::Drums, Stem::Lead];
}

/// Target stem volumes (in `Stem::ALL` order) for the current game state.
pub fn target_mix(level: u32, paused: bool, game_over: bool) -> [f32; 4] {
    if game_over {
        return [0.0; 4];
    }
    let drums = if level >= 2 { 1.0 } else { 0.5 };
    let lead = if level >= 3 { 1.0 } else { 0.0 };
    let mut mix = [1.0, 1.0, drums, lead];
    if paused {
        for v in &mut mix {
            *v *= 0.3;
        }
    }
    mix
}

// ---------- harmony and melody ----------

/// A chord: root in semitones relative to A4, plus a minor or major third.
#[derive(Clone, Copy)]
struct Chord {
    root: i32,
    minor: bool,
}

const AM: Chord = Chord {
    root: 0,
    minor: true,
};
const F: Chord = Chord {
    root: -4,
    minor: false,
};
const C: Chord = Chord {
    root: 3,
    minor: false,
};
const G: Chord = Chord {
    root: -2,
    minor: false,
};
const DM: Chord = Chord {
    root: -7,
    minor: true,
};
const E: Chord = Chord {
    root: -5,
    minor: false,
};

const PROGRESSION: [Chord; BARS] = [AM, F, C, G, AM, F, DM, E, F, G, AM, AM, DM, G, E, E];

impl Chord {
    fn tones(self) -> [i32; 3] {
        [
            self.root,
            self.root + if self.minor { 3 } else { 4 },
            self.root + 7,
        ]
    }
}

/// Lead melody: (bar, beat within bar, length in beats, semitones relative to A4).
#[rustfmt::skip]
const MELODY: &[(usize, f32, f32, i32)] = &[
    (0, 0.0, 1.5, 7), (0, 1.5, 0.5, 5), (0, 2.0, 1.0, 3), (0, 3.0, 1.0, 7),
    (1, 0.0, 1.5, 8), (1, 1.5, 0.5, 7), (1, 2.0, 2.0, 3),
    (2, 0.0, 1.0, 10), (2, 1.0, 1.0, 7), (2, 2.0, 1.0, 3), (2, 3.0, 1.0, 5),
    (3, 0.0, 1.5, 2), (3, 1.5, 0.5, 5), (3, 2.0, 2.0, -2),
    (4, 0.0, 1.0, 12), (4, 1.0, 0.5, 10), (4, 1.5, 0.5, 7), (4, 2.0, 1.0, 3), (4, 3.0, 1.0, 7),
    (5, 0.0, 1.0, 8), (5, 1.0, 1.0, 12), (5, 2.0, 2.0, 15),
    (6, 0.0, 1.5, 17), (6, 1.5, 0.5, 15), (6, 2.0, 1.0, 12), (6, 3.0, 1.0, 8),
    (7, 0.0, 2.0, 11), (7, 2.0, 2.0, 7),
    (8, 0.0, 0.5, 12), (8, 0.5, 1.0, 15), (8, 1.5, 0.5, 12), (8, 2.0, 2.0, 8),
    (9, 0.0, 0.5, 14), (9, 0.5, 1.0, 17), (9, 1.5, 0.5, 14), (9, 2.0, 2.0, 10),
    (10, 0.0, 1.0, 15), (10, 1.0, 0.5, 14), (10, 1.5, 0.5, 12), (10, 2.0, 2.0, 7),
    (11, 0.0, 1.0, 12), (11, 1.0, 1.0, 14), (11, 2.0, 1.0, 15), (11, 3.0, 1.0, 19),
    (12, 0.0, 1.5, 20), (12, 1.5, 0.5, 19), (12, 2.0, 1.0, 17), (12, 3.0, 1.0, 12),
    (13, 0.0, 1.5, 14), (13, 1.5, 0.5, 17), (13, 2.0, 2.0, 10),
    (14, 0.0, 1.0, 11), (14, 1.0, 1.0, 14), (14, 2.0, 2.0, 19),
    (15, 0.0, 1.0, 17), (15, 1.0, 1.0, 14), (15, 2.0, 1.0, 11), (15, 3.0, 1.0, 7),
];

fn freq(semitones_from_a4: i32) -> f32 {
    440.0 * 2f32.powf(semitones_from_a4 as f32 / 12.0)
}

// ---------- synthesis ----------

#[derive(Clone, Copy)]
enum Wave {
    Saw,
    Square(f32),
    Triangle,
}

#[derive(Clone, Copy)]
struct Voice {
    start: f32,
    gate: f32,
    freq: f32,
    wave: Wave,
    vol: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    lowpass: f32,
    /// Vibrato depth in semitones, fading in after the attack.
    vibrato: f32,
}

fn loop_len() -> usize {
    (LOOP_SECONDS * RATE as f32).round() as usize
}

fn lp_alpha(hz: f32) -> f32 {
    let rc = 1.0 / (std::f32::consts::TAU * hz);
    let dt = 1.0 / RATE as f32;
    dt / (rc + dt)
}

fn envelope(v: &Voice, t: f32) -> f32 {
    let level_at = |t: f32| {
        if t < v.attack {
            t / v.attack
        } else if t < v.attack + v.decay {
            1.0 - (1.0 - v.sustain) * (t - v.attack) / v.decay
        } else {
            v.sustain
        }
    };
    if t < v.gate {
        level_at(t)
    } else {
        level_at(v.gate) * (1.0 - (t - v.gate) / v.release).max(0.0)
    }
}

/// Add a voice into a looping buffer (indices wrap, so tails spill into the loop start).
fn add_voice(buf: &mut [f32], v: &Voice) {
    let len = buf.len();
    let start = (v.start * RATE as f32) as usize;
    let n = ((v.gate + v.release) * RATE as f32) as usize;
    let a = lp_alpha(v.lowpass);
    let mut phase = 0.0f32;
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let vib = if v.vibrato > 0.0 {
            let depth = v.vibrato * ((t - 0.15).max(0.0) * 4.0).min(1.0);
            2f32.powf(depth * (t * std::f32::consts::TAU * 5.5).sin() / 12.0)
        } else {
            1.0
        };
        phase = (phase + v.freq * vib / RATE as f32).fract();
        let s = match v.wave {
            Wave::Saw => 2.0 * phase - 1.0,
            Wave::Square(duty) => {
                if phase < duty {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        };
        lp += a * (s - lp);
        buf[(start + i) % len] += lp * envelope(v, t) * v.vol;
    }
}

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn add_kick(buf: &mut [f32], at: f32, vol: f32) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (0.35 * RATE as f32) as usize;
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let f = 45.0 + 110.0 * (-t * 28.0).exp();
        phase = (phase + f / RATE as f32).fract();
        let env = (-t * 9.0).exp() * (1.0 - i as f32 / n as f32);
        let click = if t < 0.003 { 0.3 } else { 0.0 };
        buf[(start + i) % len] += ((phase * std::f32::consts::TAU).sin() + click) * env * vol;
    }
}

fn add_snare(buf: &mut [f32], at: f32, vol: f32, noise: &mut Noise) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (0.22 * RATE as f32) as usize;
    let a = lp_alpha(6000.0);
    let mut lp = 0.0f32;
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        lp += a * (noise.next() - lp);
        phase = (phase + 190.0 / RATE as f32).fract();
        let tone = (phase * std::f32::consts::TAU).sin() * (-t * 30.0).exp() * 0.5;
        let env = (-t * 16.0).exp() * (1.0 - i as f32 / n as f32);
        buf[(start + i) % len] += (lp * env + tone) * vol;
    }
}

fn add_hat(buf: &mut [f32], at: f32, vol: f32, dur: f32, noise: &mut Noise) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (dur * RATE as f32) as usize;
    let a = lp_alpha(7000.0);
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let x = noise.next();
        lp += a * (x - lp);
        let hp = x - lp;
        let env = (-t * (4.0 / dur)).exp() * (1.0 - i as f32 / n as f32);
        buf[(start + i) % len] += hp * env * vol;
    }
}

/// Circular feedback delay, so echoes wrap around the loop seamlessly.
fn echo(buf: &mut [f32], delay: f32, feedback: f32, mix: f32) {
    let len = buf.len();
    let d = (delay * RATE as f32) as usize;
    let dry = buf.to_vec();
    let mut wet = dry.clone();
    for _ in 0..3 {
        for i in 0..len {
            let j = (i + len - d) % len;
            wet[i] = dry[i] + wet[j] * feedback;
        }
    }
    for i in 0..len {
        buf[i] = dry[i] + (wet[i] - dry[i]) * mix;
    }
}

fn finish(buf: &mut [f32]) {
    for s in buf.iter_mut() {
        *s = s.tanh();
    }
}

fn render_base() -> Vec<f32> {
    let mut buf = vec![0.0; loop_len()];
    for (bar, chord) in PROGRESSION.iter().enumerate() {
        let t0 = bar as f32 * BAR;
        // Pad: two detuned saws per chord tone, an octave below A4.
        for tone in chord.tones() {
            for detune in [-0.07f32, 0.07] {
                add_voice(
                    &mut buf,
                    &Voice {
                        start: t0,
                        gate: BAR,
                        freq: freq(tone - 12) * 2f32.powf(detune / 12.0),
                        wave: Wave::Saw,
                        vol: 0.05,
                        attack: 0.35,
                        decay: 0.6,
                        sustain: 0.75,
                        release: 0.5,
                        lowpass: 1300.0,
                        vibrato: 0.0,
                    },
                );
            }
        }
        // Bass: eighth notes on the root, octave hops on some offbeats.
        for eighth in 0..8 {
            let up = matches!(eighth, 3 | 7);
            add_voice(
                &mut buf,
                &Voice {
                    start: t0 + eighth as f32 * BEAT / 2.0,
                    gate: BEAT * 0.42,
                    freq: freq(chord.root - 24 + if up { 12 } else { 0 }),
                    wave: Wave::Saw,
                    vol: 0.32,
                    attack: 0.004,
                    decay: 0.12,
                    sustain: 0.45,
                    release: 0.05,
                    lowpass: 650.0,
                    vibrato: 0.0,
                },
            );
        }
    }
    // Sidechain pump: duck on every beat, like the kick is pushing the pads around.
    for (i, s) in buf.iter_mut().enumerate() {
        let t = (i as f32 / RATE as f32) % BEAT;
        *s *= 1.0 - 0.45 * (-t * 9.0).exp();
    }
    finish(&mut buf);
    buf
}

fn render_arp() -> Vec<f32> {
    let mut buf = vec![0.0; loop_len()];
    let pattern = [0usize, 1, 2, 3, 2, 1, 0, 2];
    for (bar, chord) in PROGRESSION.iter().enumerate() {
        let t = chord.tones();
        let notes = [t[0], t[1], t[2], t[0] + 12];
        for step in 0..16 {
            let semis = notes[pattern[step % pattern.len()]];
            add_voice(
                &mut buf,
                &Voice {
                    start: bar as f32 * BAR + step as f32 * BEAT / 4.0,
                    gate: BEAT / 4.0 * 0.6,
                    freq: freq(semis),
                    wave: Wave::Square(0.3),
                    vol: 0.07,
                    attack: 0.002,
                    decay: 0.08,
                    sustain: 0.2,
                    release: 0.06,
                    lowpass: 2600.0,
                    vibrato: 0.0,
                },
            );
        }
    }
    echo(&mut buf, BEAT * 0.75, 0.35, 0.6);
    finish(&mut buf);
    buf
}

fn render_drums() -> Vec<f32> {
    let mut buf = vec![0.0; loop_len()];
    let mut noise = Noise(0xC0FF_EE11);
    for bar in 0..BARS {
        let t0 = bar as f32 * BAR;
        let fill = bar % 8 == 7;
        for beat in 0..4 {
            let tb = t0 + beat as f32 * BEAT;
            add_kick(&mut buf, tb, 0.65);
            if beat % 2 == 1 && !(fill && beat == 3) {
                add_snare(&mut buf, tb, 0.42, &mut noise);
            }
            // Offbeat open-ish hat, plus soft 16th ticks.
            add_hat(&mut buf, tb + BEAT / 2.0, 0.22, 0.09, &mut noise);
            for s in [1, 3] {
                add_hat(&mut buf, tb + s as f32 * BEAT / 4.0, 0.08, 0.03, &mut noise);
            }
        }
        if fill {
            // Snare roll into the next phrase.
            for s in 0..4 {
                let vol = 0.2 + s as f32 * 0.08;
                add_snare(
                    &mut buf,
                    t0 + 3.0 * BEAT + s as f32 * BEAT / 4.0,
                    vol,
                    &mut noise,
                );
            }
        }
    }
    finish(&mut buf);
    buf
}

fn render_lead() -> Vec<f32> {
    let mut buf = vec![0.0; loop_len()];
    for &(bar, beat, len, semis) in MELODY {
        let f = freq(semis);
        for (wave, vol) in [(Wave::Square(0.5), 0.07), (Wave::Triangle, 0.09)] {
            add_voice(
                &mut buf,
                &Voice {
                    start: bar as f32 * BAR + beat * BEAT,
                    gate: len * BEAT * 0.92,
                    freq: f,
                    wave,
                    vol,
                    attack: 0.012,
                    decay: 0.2,
                    sustain: 0.7,
                    release: 0.12,
                    lowpass: 3200.0,
                    vibrato: 0.18,
                },
            );
        }
    }
    echo(&mut buf, BEAT * 0.5, 0.3, 0.45);
    finish(&mut buf);
    buf
}

pub fn render(stem: Stem) -> Vec<f32> {
    match stem {
        Stem::Base => render_base(),
        Stem::Arp => render_arp(),
        Stem::Drums => render_drums(),
        Stem::Lead => render_lead(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_are_exactly_one_loop_long_and_clean() {
        for stem in Stem::ALL {
            let s = render(stem);
            assert_eq!(s.len(), loop_len(), "{stem:?}");
            assert!(s.iter().all(|x| x.is_finite()), "{stem:?}");
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak <= 1.0, "{stem:?} peak {peak}");
        }
    }

    #[test]
    fn loop_seam_is_continuous() {
        // Tails wrap into the start, so the jump across the seam should be no bigger than
        // ordinary sample-to-sample movement inside the loop.
        for stem in Stem::ALL {
            let s = render(stem);
            let seam = (s[s.len() - 1] - s[0]).abs();
            let typical = s
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f32, f32::max);
            assert!(
                seam <= typical,
                "{stem:?} seam {seam} vs max step {typical}"
            );
        }
    }

    #[test]
    fn melody_fits_its_bars() {
        for &(bar, beat, len, _) in MELODY {
            assert!(bar < BARS);
            assert!(beat + len <= 4.0 + 1e-6, "note overruns bar {bar}");
        }
    }

    #[test]
    fn mix_builds_with_level() {
        assert_eq!(target_mix(1, false, false), [1.0, 1.0, 0.5, 0.0]);
        assert_eq!(target_mix(2, false, false), [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(target_mix(5, false, false), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(target_mix(5, false, true), [0.0; 4]);
        let paused = target_mix(5, true, false);
        assert!(paused.iter().all(|&v| (v - 0.3).abs() < 1e-6));
    }

    /// `SFX_DUMP_DIR=/some/dir cargo test --release dump_music -- --ignored` writes each stem
    /// plus a full mix as .wav files to audition.
    #[test]
    #[ignore]
    fn dump_music() {
        let dir = std::env::var("SFX_DUMP_DIR").expect("set SFX_DUMP_DIR");
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::time::Instant::now();
        let stems: Vec<Vec<f32>> = Stem::ALL.iter().map(|&s| render(s)).collect();
        println!("rendered {} stems in {:?}", stems.len(), t.elapsed());
        for (stem, samples) in Stem::ALL.iter().zip(&stems) {
            let path = format!("{dir}/music_{stem:?}.wav");
            std::fs::write(path, crate::synth::to_wav(samples)).unwrap();
        }
        let mut mix = vec![0.0f32; loop_len()];
        for samples in &stems {
            for (m, x) in mix.iter_mut().zip(samples) {
                *m += x * 0.55;
            }
        }
        let peak = mix.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        println!("full mix peak {peak:.2}");
        let mix: Vec<f32> = mix.iter().map(|x| x.tanh()).collect();
        std::fs::write(
            format!("{dir}/music_full_mix.wav"),
            crate::synth::to_wav(&mix),
        )
        .unwrap();
    }
}

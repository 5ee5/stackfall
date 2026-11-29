//! Procedurally synthesized background music: an original 24-bar dockside shanty in G major,
//! in a lilting 6/8. It's rendered as four stems that loop in sync, and the game fades them in
//! and out with the level. Pure code: no macroquad, unit-testable.
//!
//! The band: tuba and accordion playing oom-pah-pah, harbour bells with the odd seagull,
//! dock percussion (container thuds, metal clanks, chain shakers) and a tin whistle on the tune.

use crate::synth::RATE;

/// 6/8 at a dotted quarter of 100 bpm: each eighth note is 0.2 s and each bar is 1.2 s.
pub const EIGHTH: f32 = 0.2;
pub const BAR: f32 = EIGHTH * 6.0;
pub const BARS: usize = 24;
pub const LOOP_SECONDS: f32 = BAR * BARS as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stem {
    /// Tuba and accordion oom-pah, plus a distant ship horn.
    Base,
    /// Harbour bells and gulls.
    Bells,
    /// Dock percussion.
    Rhythm,
    /// Tin whistle melody.
    Lead,
}

impl Stem {
    pub const ALL: [Stem; 4] = [Stem::Base, Stem::Bells, Stem::Rhythm, Stem::Lead];
}

/// Target stem volumes (in `Stem::ALL` order) for the current game state.
pub fn target_mix(level: u32, paused: bool, game_over: bool) -> [f32; 4] {
    if game_over {
        return [0.0; 4];
    }
    let rhythm = if level >= 2 { 1.0 } else { 0.5 };
    let lead = if level >= 3 { 1.0 } else { 0.0 };
    let mut mix = [1.0, 1.0, rhythm, lead];
    if paused {
        for v in &mut mix {
            *v *= 0.3;
        }
    }
    mix
}

// ---------- harmony and melody ----------

/// A chord: root as a pitch class in semitones above A (A=0, C=3, D=5, E=7, G=10), and its quality.
#[derive(Clone, Copy)]
struct Chord {
    root: i32,
    minor: bool,
}

const G: Chord = Chord {
    root: 10,
    minor: false,
};
const C: Chord = Chord {
    root: 3,
    minor: false,
};
const D: Chord = Chord {
    root: 5,
    minor: false,
};
const EM: Chord = Chord {
    root: 7,
    minor: true,
};
const AM: Chord = Chord {
    root: 0,
    minor: true,
};

/// One chord per bar, or two when the second entry is set (it takes over at the half bar).
#[rustfmt::skip]
const PROGRESSION: [(Chord, Option<Chord>); BARS] = [
    // A
    (G, None), (G, None), (C, None), (G, None), (EM, None), (AM, None), (D, None), (D, None),
    // A'
    (G, None), (G, None), (C, None), (G, None), (EM, None), (C, None), (D, None), (G, None),
    // B
    (EM, None), (EM, None), (C, None), (D, None), (G, None), (EM, None), (AM, Some(D)), (G, None),
];

impl Chord {
    fn intervals(self) -> [i32; 3] {
        [0, if self.minor { 3 } else { 4 }, 7]
    }

    /// Tuba root, kept between E2 and D#3.
    fn bass(self) -> i32 {
        let r = self.root - 24;
        if r > -18 {
            r - 12
        } else {
            r
        }
    }

    /// Chord tones voiced between G3 and F#4, for the accordion.
    fn voicing(self) -> [i32; 3] {
        self.intervals().map(|i| {
            let mut t = self.root + i - 12;
            while t < -14 {
                t += 12;
            }
            while t > -3 {
                t -= 12;
            }
            t
        })
    }
}

fn chord_at(bar: usize, eighth: usize) -> Chord {
    let (first, second) = PROGRESSION[bar];
    match second {
        Some(c) if eighth >= 3 => c,
        _ => first,
    }
}

// Pitches relative to A4.
const E4: i32 = -5;
const G4: i32 = -2;
const A4: i32 = 0;
const B4: i32 = 2;
const C5: i32 = 3;
const D5: i32 = 5;
const E5: i32 = 7;
const FS5: i32 = 9;
const G5: i32 = 10;
const A5: i32 = 12;
const B5: i32 = 14;

/// Whistle tune: (bar, start eighth 0..6, length in eighths, pitch). Played an octave up.
#[rustfmt::skip]
const MELODY: &[(usize, usize, usize, i32)] = &[
    // A
    (0, 0, 2, D5), (0, 2, 1, B4), (0, 3, 2, G4), (0, 5, 1, B4),
    (1, 0, 2, D5), (1, 2, 1, E5), (1, 3, 3, D5),
    (2, 0, 2, E5), (2, 2, 1, G5), (2, 3, 2, E5), (2, 5, 1, C5),
    (3, 0, 3, D5), (3, 3, 3, B4),
    (4, 0, 2, B4), (4, 2, 1, G4), (4, 3, 2, E4), (4, 5, 1, G4),
    (5, 0, 2, A4), (5, 2, 1, C5), (5, 3, 2, E5), (5, 5, 1, C5),
    (6, 0, 2, D5), (6, 2, 1, FS5), (6, 3, 2, A5), (6, 5, 1, FS5),
    (7, 0, 3, D5), (7, 3, 1, A4), (7, 4, 1, B4), (7, 5, 1, C5),
    // A'
    (8, 0, 2, D5), (8, 2, 1, B4), (8, 3, 2, G4), (8, 5, 1, B4),
    (9, 0, 2, D5), (9, 2, 1, G5), (9, 3, 2, FS5), (9, 5, 1, E5),
    (10, 0, 2, E5), (10, 2, 1, C5), (10, 3, 2, E5), (10, 5, 1, G5),
    (11, 0, 3, G5), (11, 3, 3, D5),
    (12, 0, 2, E5), (12, 2, 1, D5), (12, 3, 2, B4), (12, 5, 1, G4),
    (13, 0, 2, C5), (13, 2, 1, E5), (13, 3, 2, G5), (13, 5, 1, E5),
    (14, 0, 2, D5), (14, 2, 1, C5), (14, 3, 2, B4), (14, 5, 1, A4),
    (15, 0, 5, G4),
    // B
    (16, 0, 3, E5), (16, 3, 2, G5), (16, 5, 1, FS5),
    (17, 0, 2, E5), (17, 2, 1, D5), (17, 3, 3, B4),
    (18, 0, 2, C5), (18, 2, 1, E5), (18, 3, 3, G5),
    (19, 0, 2, FS5), (19, 2, 1, E5), (19, 3, 2, D5), (19, 5, 1, A4),
    (20, 0, 2, B4), (20, 2, 1, D5), (20, 3, 2, G5), (20, 5, 1, D5),
    (21, 0, 2, E5), (21, 2, 1, G5), (21, 3, 3, B5),
    (22, 0, 2, A5), (22, 2, 1, G5), (22, 3, 2, FS5), (22, 5, 1, E5),
    (23, 0, 2, D5), (23, 2, 1, B4), (23, 3, 3, G4),
];

fn freq(semitones_from_a4: i32) -> f32 {
    440.0 * 2f32.powf(semitones_from_a4 as f32 / 12.0)
}

fn at(bar: usize, eighth: usize) -> f32 {
    bar as f32 * BAR + eighth as f32 * EIGHTH
}

// ---------- synthesis ----------

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
    Square,
    Saw,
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
    /// Breath noise mixed in (for the whistle), as a fraction of the tone.
    breath: f32,
}

impl Voice {
    fn new(start: f32, gate: f32, freq: f32, wave: Wave, vol: f32) -> Self {
        Self {
            start,
            gate,
            freq,
            wave,
            vol,
            attack: 0.005,
            decay: 0.1,
            sustain: 0.6,
            release: 0.08,
            lowpass: 4000.0,
            vibrato: 0.0,
            breath: 0.0,
        }
    }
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

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Add a voice into a looping buffer (indices wrap, so tails spill into the loop start).
fn add_voice(buf: &mut [f32], v: &Voice, noise: &mut Noise) {
    let len = buf.len();
    let start = (v.start * RATE as f32) as usize;
    let n = ((v.gate + v.release) * RATE as f32) as usize;
    let a = lp_alpha(v.lowpass);
    let breath_a = lp_alpha(3500.0);
    let (mut phase, mut lp, mut breath_lp) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let vib = if v.vibrato > 0.0 {
            let depth = v.vibrato * ((t - 0.12).max(0.0) * 5.0).min(1.0);
            2f32.powf(depth * (t * std::f32::consts::TAU * 5.0).sin() / 12.0)
        } else {
            1.0
        };
        phase = (phase + v.freq * vib / RATE as f32).fract();
        let p = phase * std::f32::consts::TAU;
        let mut s = match v.wave {
            Wave::Sine => p.sin() + 0.12 * (2.0 * p).sin(),
            Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            Wave::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Saw => 2.0 * phase - 1.0,
        };
        if v.breath > 0.0 {
            breath_lp += breath_a * (noise.next() - breath_lp);
            s += breath_lp * v.breath;
        }
        lp += a * (s - lp);
        buf[(start + i) % len] += lp * envelope(v, t) * v.vol;
    }
}

/// A bell: a fundamental plus inharmonic partials that die away faster.
fn add_bell(buf: &mut [f32], at: f32, f: f32, vol: f32, decay: f32) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (decay * RATE as f32) as usize;
    let k = 6.9 / decay;
    let partials = [
        (1.0, 1.0, 1.0),
        (2.0, 0.45, 1.6),
        (2.76, 0.3, 2.4),
        (5.4, 0.15, 3.5),
    ];
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let mut s = 0.0;
        for (ratio, amp, speed) in partials {
            s += (t * f * ratio * std::f32::consts::TAU).sin() * amp * (-t * k * speed).exp();
        }
        let attack = (t / 0.002).min(1.0);
        let tail = 1.0 - i as f32 / n as f32;
        buf[(start + i) % len] += s * vol * attack * tail;
    }
}

/// A container being set down on the quay: a short low thump.
fn add_thud(buf: &mut [f32], at: f32, vol: f32) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (0.22 * RATE as f32) as usize;
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let f = 55.0 + 75.0 * (-t * 35.0).exp();
        phase = (phase + f / RATE as f32).fract();
        let env = (-t * 16.0).exp() * (1.0 - i as f32 / n as f32);
        buf[(start + i) % len] += (phase * std::f32::consts::TAU).sin() * env * vol;
    }
}

/// Steel on steel: inharmonic partials with a noisy strike.
fn add_clank(buf: &mut [f32], at: f32, f: f32, vol: f32, noise: &mut Noise) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (0.28 * RATE as f32) as usize;
    let partials = [
        (1.0, 1.0),
        (2.31, 0.7),
        (3.78, 0.5),
        (5.12, 0.35),
        (6.9, 0.2),
    ];
    let a = lp_alpha(5000.0);
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let mut s = 0.0;
        for (ratio, amp) in partials {
            s += (t * f * ratio * std::f32::consts::TAU).sin() * amp;
        }
        lp += a * (noise.next() - lp);
        let strike = lp * (-t * 120.0).exp() * 1.5;
        let env = (-t * 18.0).exp() * (1.0 - i as f32 / n as f32);
        buf[(start + i) % len] += (s * 0.35 + strike) * env * vol;
    }
}

/// A chain-link shaker hit: bright, short noise.
fn add_chain(buf: &mut [f32], at: f32, vol: f32, noise: &mut Noise) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let n = (0.07 * RATE as f32) as usize;
    let a = lp_alpha(6500.0);
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let x = noise.next();
        lp += a * (x - lp);
        let hp = x - lp;
        // Two quick rattles inside one hit, like loose links.
        let rattle =
            (-t * 70.0).exp() + 0.6 * (-(t - 0.025).max(0.0) * 90.0).exp() * f32::from(t > 0.025);
        let tail = 1.0 - i as f32 / n as f32;
        buf[(start + i) % len] += hp * rattle * tail * vol;
    }
}

/// A gull's "kyow": a quick upward swoop that falls away.
fn add_gull(buf: &mut [f32], at: f32, vol: f32) {
    let len = buf.len();
    let start = (at * RATE as f32) as usize;
    let dur = 0.32;
    let n = (dur * RATE as f32) as usize;
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let x = t / dur;
        let f = if x < 0.25 {
            1500.0 + 1300.0 * (x / 0.25)
        } else {
            2800.0 - 1300.0 * ((x - 0.25) / 0.75)
        };
        let f = f * (1.0 + 0.03 * (t * 38.0).sin());
        phase = (phase + f / RATE as f32).fract();
        let p = phase * std::f32::consts::TAU;
        let s = p.sin() + 0.3 * (2.0 * p).sin();
        let env = (x / 0.08).min(1.0) * (1.0 - x).powf(1.5);
        buf[(start + i) % len] += s * env * vol;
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
    let mut noise = Noise(0x0BAD_5EED);
    for bar in 0..BARS {
        // Tuba: "oom" on the root at the top of each half bar, the fifth on the second.
        for (eighth, fifth) in [(0usize, false), (3, true)] {
            let chord = chord_at(bar, eighth);
            let semis = chord.bass() + if fifth { 7 } else { 0 };
            let mut v = Voice::new(
                at(bar, eighth),
                EIGHTH * 1.6,
                freq(semis),
                Wave::Triangle,
                0.42,
            );
            v.attack = 0.015;
            v.decay = 0.12;
            v.sustain = 0.55;
            v.release = 0.07;
            v.lowpass = 600.0;
            add_voice(&mut buf, &v, &mut noise);
            let mut buzz = v;
            buzz.wave = Wave::Saw;
            buzz.vol = 0.08;
            buzz.lowpass = 450.0;
            add_voice(&mut buf, &buzz, &mut noise);
        }
        // Accordion: "pah-pah" chord stabs, each tone on three slightly detuned reeds (musette).
        for eighth in [1usize, 2, 4, 5] {
            let chord = chord_at(bar, eighth);
            for tone in chord.voicing() {
                for detune in [-0.12f32, 0.0, 0.12] {
                    let f = freq(tone) * 2f32.powf(detune / 12.0);
                    let mut v = Voice::new(at(bar, eighth), EIGHTH * 0.55, f, Wave::Square, 0.022);
                    v.attack = 0.01;
                    v.decay = 0.06;
                    v.sustain = 0.7;
                    v.release = 0.05;
                    v.lowpass = 1700.0;
                    add_voice(&mut buf, &v, &mut noise);
                }
            }
        }
    }
    // A ship sounds its horn in the distance as the B section starts.
    for semis in [-26, -19] {
        let mut v = Voice::new(at(16, 0), 1.8, freq(semis), Wave::Saw, 0.06);
        v.attack = 0.25;
        v.decay = 0.3;
        v.sustain = 0.85;
        v.release = 0.9;
        v.lowpass = 520.0;
        v.vibrato = 0.04;
        add_voice(&mut buf, &v, &mut noise);
    }
    finish(&mut buf);
    buf
}

fn render_bells() -> Vec<f32> {
    let mut buf = vec![0.0; loop_len()];
    for bar in 0..BARS {
        for (k, eighth) in [0usize, 3].into_iter().enumerate() {
            let chord = chord_at(bar, eighth);
            let tone = chord.root + chord.intervals()[(bar * 2 + k) % 3];
            // Up around A5–A6, where a harbour bell or glockenspiel sits.
            let mut semis = tone;
            while semis < 12 {
                semis += 12;
            }
            while semis > 24 {
                semis -= 12;
            }
            let vol = if k == 0 { 0.11 } else { 0.07 };
            add_bell(&mut buf, at(bar, eighth), freq(semis), vol, 0.9);
        }
    }
    // A couple of gulls wheel over now and then.
    for (bar, eighth) in [(5usize, 4usize), (17, 1), (17, 3)] {
        add_gull(&mut buf, at(bar, eighth), 0.05);
    }
    echo(&mut buf, EIGHTH * 3.0, 0.3, 0.45);
    finish(&mut buf);
    buf
}

fn render_rhythm() -> Vec<f32> {
    let mut buf = vec![0.0; loop_len()];
    let mut noise = Noise(0xD0C5_1DE5);
    for bar in 0..BARS {
        add_thud(&mut buf, at(bar, 0), 0.6);
        add_thud(&mut buf, at(bar, 3), 0.42);
        add_clank(&mut buf, at(bar, 3), 520.0, 0.32, &mut noise);
        for eighth in 0..6 {
            let accent = if eighth % 3 == 0 { 0.32 } else { 0.16 };
            add_chain(&mut buf, at(bar, eighth), accent, &mut noise);
        }
        // Every 8 bars: a run of clanks rising into the next phrase.
        if bar % 8 == 7 {
            for (i, eighth) in [3usize, 4, 5].into_iter().enumerate() {
                add_clank(
                    &mut buf,
                    at(bar, eighth),
                    480.0 + i as f32 * 90.0,
                    0.22 + i as f32 * 0.06,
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
    let mut noise = Noise(0x7157_1E55);
    for &(bar, start, len, semis) in MELODY {
        let mut v = Voice::new(
            at(bar, start),
            len as f32 * EIGHTH * 0.9,
            freq(semis + 12),
            Wave::Sine,
            0.15,
        );
        v.attack = 0.025;
        v.decay = 0.1;
        v.sustain = 0.8;
        v.release = 0.07;
        v.lowpass = 6000.0;
        v.vibrato = 0.22;
        v.breath = 0.12;
        add_voice(&mut buf, &v, &mut noise);
    }
    echo(&mut buf, EIGHTH * 2.0, 0.25, 0.3);
    finish(&mut buf);
    buf
}

pub fn render(stem: Stem) -> Vec<f32> {
    match stem {
        Stem::Base => render_base(),
        Stem::Bells => render_bells(),
        Stem::Rhythm => render_rhythm(),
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
    fn melody_fits_its_bars_and_never_overlaps() {
        let mut last_end = 0.0f32;
        for &(bar, start, len, _) in MELODY {
            assert!(bar < BARS);
            assert!(start + len <= 6, "note overruns bar {bar}");
            let s = at(bar, start);
            assert!(s >= last_end - 1e-4, "overlapping notes in bar {bar}");
            last_end = s + len as f32 * EIGHTH;
        }
    }

    #[test]
    fn voicings_stay_in_range() {
        for (first, second) in PROGRESSION {
            for chord in [Some(first), second].into_iter().flatten() {
                assert!((-29..=-18).contains(&chord.bass()));
                assert!(chord.voicing().iter().all(|t| (-14..=-3).contains(t)));
            }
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

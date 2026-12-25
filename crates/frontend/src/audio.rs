//! Procedural 16-bit SFX synthesis, MP3/OGG/WAV music loading, and playback.

use crate::assets::embedded;
use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};

pub(crate) const MUSIC_VOLUME: f32 = 0.36;
pub(crate) const DEFEAT_SFX_VOLUME: f32 = 0.42;
pub(crate) const RELEASE_SFX_VOLUME: f32 = 0.32;
pub(crate) const PLAYER_DEATH_SFX_VOLUME: f32 = 0.48;
pub(crate) const GOAL_BELL_SFX_VOLUME: f32 = 0.56;
pub(crate) const COIN_SFX_VOLUME: f32 = 0.34;
pub(crate) const MOON_COIN_SFX_VOLUME: f32 = 0.48;
pub(crate) const PLATFORM_SFX_VOLUME: f32 = 0.34;
pub(crate) const BOUNCER_SFX_VOLUME: f32 = 0.42;

/// Ascending major-pentatonic frequencies (Hz) for consecutive rolling-shell combo kills.
pub(crate) const KNOCK_COMBO_FREQS: [f32; 8] = [
    523.25,  // C5
    587.33,  // D5
    659.25,  // E5
    783.99,  // G5
    880.00,  // A5
    1046.50, // C6
    1174.66, // D6
    1318.51, // E6
];

pub(crate) fn pcm_to_wav(sample_rate: u32, pcm: &[i16]) -> Vec<u8> {
    let data_bytes = (pcm.len() * 2) as u32;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Synthesize a snappy, rubbery 16-bit boing SFX for bouncers (with an extra reveal chime when `reveal` is true).
pub(crate) fn synthesize_bouncer_sfx_wav(reveal: bool) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    let duration = if reveal { 0.22 } else { 0.17 };
    let num_samples = (SAMPLE_RATE as f32 * duration) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    let mut chime_phase = 0.0f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / duration;
        // Upward elastic pitch bend with lively rubber wobble.
        let wobble = (t * 42.0 * std::f32::consts::TAU).sin() * 48.0 * (1.0 - u);
        let base_freq = 220.0 + 460.0 * (1.0 - (-t * 24.0).exp()) + wobble;
        phase += std::f32::consts::TAU * base_freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.5);
        let boing = (phase.sin() * 0.72 + (phase * 2.0).sin() * 0.22 + (phase * 3.0).sin() * 0.06)
            * env
            * 0.65;
        let reveal_chime = if reveal {
            let cf = if t < 0.06 { 880.0 } else { 1174.66 };
            chime_phase += std::f32::consts::TAU * cf / SAMPLE_RATE as f32;
            let cenv = (t / 0.004).min(1.0) * (-t * 14.0).exp();
            chime_phase.sin() * cenv * 0.34
        } else {
            0.0
        };
        let sample = (boing + reveal_chime).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

pub(crate) const MOONWING_SFX_VOLUME: f32 = 0.44;

/// Synthesize a shimmering celestial arpeggio when picking up the Moonwing Cloak.
pub(crate) fn synthesize_moonwing_pickup_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.34;
    const NOTES: [f32; 4] = [523.25, 659.25, 783.99, 1046.50];
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let idx = ((t / 0.068) as usize).min(NOTES.len() - 1);
        let note_t = t - idx as f32 * 0.068;
        let freq = NOTES[idx];
        let env =
            (note_t / 0.005).min(1.0) * (-note_t * 14.0).exp() * (1.0 - t / DURATION_SECS).max(0.0);
        let s = (2.0 * std::f32::consts::PI * freq * t).sin() * 0.62
            + (2.0 * std::f32::consts::PI * freq * 2.0 * t).sin() * 0.28
            + (2.0 * std::f32::consts::PI * freq * 3.0 * t).sin() * 0.10;
        pcm.push(((s * env * 0.85).clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a soft airy cloak-unfurl whoosh when entering a horizontal Moonwing glide.
pub(crate) fn synthesize_moonwing_glide_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.16;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut rng: u32 = 0x4D4F_4F4E;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let env = (t / 0.012).min(1.0) * (1.0 - u).powf(1.5);
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += (noise - lp) * (0.14 + 0.18 * (1.0 - u));
        let freq = 220.0 + 360.0 * u;
        phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
        let sample = (lp * 0.65 + phase.sin() * 0.30) * env * 0.72;
        pcm.push((sample.clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp cloth-flare / wind-brake swoop when reversing direction mid-glide.
pub(crate) fn synthesize_moonwing_brake_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.14;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut rng: u32 = 0x4252_414B;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let env = (t / 0.008).min(1.0) * (1.0 - u).powf(1.3);
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += (noise - lp) * 0.24;
        let freq = 480.0 - 200.0 * u;
        phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
        let sample = (lp * 0.72 + phase.sin() * 0.25) * env * 0.70;
        pcm.push((sample.clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a warm descending shimmer when the Moonwing Cloak absorbs an enemy hit.
pub(crate) fn synthesize_moonwing_loss_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.28;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let env = (t / 0.006).min(1.0) * (1.0 - u).powf(1.2);
        let freq = 520.0 * (1.0 - 0.62 * u);
        phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
        let sample = (phase.sin() * 0.65 + (phase * 1.5).sin() * 0.25) * env * 0.80;
        pcm.push((sample.clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

pub(crate) const BOW_SFX_VOLUME: f32 = 0.44;

/// Synthesize a crisp woodland-celestial harp arpeggio when picking up the Starlight Bow.
pub(crate) fn synthesize_bow_pickup_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.34;
    const NOTES: [f32; 4] = [440.0, 554.37, 659.25, 880.0];
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let idx = ((t / 0.068) as usize).min(NOTES.len() - 1);
        let note_t = t - idx as f32 * 0.068;
        let freq = NOTES[idx];
        let env =
            (note_t / 0.004).min(1.0) * (-note_t * 13.0).exp() * (1.0 - t / DURATION_SECS).max(0.0);
        let s = (std::f32::consts::TAU * freq * t).sin() * 0.58
            + (std::f32::consts::TAU * freq * 2.0 * t).sin() * 0.28
            + (std::f32::consts::TAU * freq * 3.0 * t).sin() * 0.14;
        pcm.push(((s * env * 0.85).clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a taut bowstring twang paired with a bright starlight zing when firing an arrow.
pub(crate) fn synthesize_bow_shoot_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.16;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut twang_phase = 0.0_f32;
    let mut zing_phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        // Plucky low-mid bowstring release dropping gently in pitch.
        let twang_freq = 280.0 * (-t * 10.0).exp() + 145.0;
        twang_phase += std::f32::consts::TAU * twang_freq / SAMPLE_RATE as f32;
        let twang_env = (t / 0.002).min(1.0) * (-t * 24.0).exp();
        let twang = (twang_phase.sin() * 0.7 + (twang_phase * 2.0).sin() * 0.3) * twang_env;
        // High crystalline starlight chime sweeping upward.
        let zing_freq = 920.0 + 780.0 * (1.0 - (-t * 28.0).exp());
        zing_phase += std::f32::consts::TAU * zing_freq / SAMPLE_RATE as f32;
        let zing_env = (t / 0.003).min(1.0) * (-t * 18.0).exp() * (1.0 - u);
        let zing = (zing_phase.sin() * 0.65 + (zing_phase * 1.5).sin() * 0.35) * zing_env;
        let s = twang * 0.58 + zing * 0.52;
        pcm.push(((s * 0.90).clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp crystalline starlight spark pop when an arrow impacts a wall or target.
pub(crate) fn synthesize_bow_hit_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.11;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let freq = 1320.0 - 520.0 * u;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let env = (t / 0.002).min(1.0) * (-t * 32.0).exp();
        let s = phase.sin() * 0.6 + (phase * 2.0).sin() * 0.4;
        pcm.push(((s * env * 0.72).clamp(-1.0, 1.0) * 26_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a subtle high star-glint chime when the 1-second Starlight Bow cooldown finishes.
pub(crate) fn synthesize_bow_ready_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.085;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.003).min(1.0) * (-t * 36.0).exp();
        let s = (std::f32::consts::TAU * 1567.98 * t).sin() * 0.65
            + (std::f32::consts::TAU * 2093.00 * t).sin() * 0.35;
        pcm.push(((s * env * 0.42).clamp(-1.0, 1.0) * 22_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp, light stone click-drop when an immediate-drop platform releases.
pub(crate) fn synthesize_platform_drop_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.12;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let freq = 230.0 * (-t * 14.0).exp() + 88.0;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let env = attack * (1.0 - u).powf(1.9);
        let body = phase.sin() * 0.72 + (phase * 2.0).sin() * 0.28;
        let click = if t < 0.012 {
            (std::f32::consts::TAU * 620.0 * t).sin() * (1.0 - t / 0.012) * 0.30
        } else {
            0.0
        };
        let sample = (body * env * 0.58 + click).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a wooden creak/rattle when a shudder platform starts shaking.
pub(crate) fn synthesize_platform_shudder_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.16;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        // Three quick hollow wooden taps.
        let pulse = ((t * 28.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(1.4);
        let freq = 340.0 - 95.0 * u;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.3) * (0.45 + 0.55 * pulse);
        let body = phase.sin() * 0.64 + (phase * 2.5).sin() * 0.26 + (phase * 4.0).sin() * 0.10;
        let sample = (body * env * 0.56).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a short, light 16-bit flick/pop when releasing or kicking a shell.
pub(crate) fn synthesize_release_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.085;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;

        // Quick soft upward flick (250 Hz -> 520 Hz) with a light tap at onset.
        let freq = 250.0 + 270.0 * (1.0 - (-t * 28.0).exp());
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.9);
        let body = phase.sin() * 0.76 + (phase * 2.0).sin() * 0.24;
        let tap = if t < 0.010 {
            (std::f32::consts::TAU * 780.0 * t).sin() * (1.0 - t / 0.010) * 0.24
        } else {
            0.0
        };
        let sample = (body * env * 0.62 + tap).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp, armored 16-bit shell-tuck clack when compacting a roller.
pub(crate) fn synthesize_compact_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.11;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;

        // Snappy hollow-shell clack followed by a quick rising tuck chirp.
        let freq = if t < 0.025 {
            240.0 + (t / 0.025) * 320.0
        } else {
            560.0 * (-(t - 0.025) * 10.0).exp() + 260.0
        };
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let env = attack * (1.0 - u).powf(1.8);
        let body = phase.sin() * 0.68 + (phase * 2.0).sin() * 0.22 + (phase * 3.0).sin() * 0.10;
        let click = if t < 0.012 {
            let p = std::f32::consts::TAU * 1180.0 * t;
            (p.sin() * 0.7 + (p * 1.5).sin() * 0.3) * (1.0 - t / 0.012) * 0.38
        } else {
            0.0
        };
        let sample = (body * env * 0.68 + click).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp, bouncy 16-bit stomp pop as an in-memory WAV.
pub(crate) fn synthesize_stomp_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.12;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        // Quick bouncy drop followed by a warm pop overtone.
        let freq = 460.0 * (-t * 14.0).exp() + 145.0;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.6);
        let body = phase.sin() * 0.78 + (phase * 2.0).sin() * 0.22;
        let snap = if t < 0.018 {
            (std::f32::consts::TAU * 920.0 * t).sin() * (1.0 - t / 0.018) * 0.30
        } else {
            0.0
        };
        let sample = ((body * env * 0.72) + snap).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a punchy 16-bit impact bonk + ascending chime note for shell knock-off kills.
pub(crate) fn synthesize_knock_sfx_wav(combo: usize) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.18;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let base_freq = KNOCK_COMBO_FREQS[combo.min(KNOCK_COMBO_FREQS.len() - 1)];
    let is_peak = combo >= KNOCK_COMBO_FREQS.len() - 1;
    let mut bonk_phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        // Short tactile thwack transient at contact.
        let bonk_freq = 320.0 * (-t * 42.0).exp() + 110.0;
        bonk_phase += std::f32::consts::TAU * bonk_freq / SAMPLE_RATE as f32;
        let bonk_env = if t < 0.035 {
            (1.0 - t / 0.035).powf(2.0)
        } else {
            0.0
        };
        let bonk = bonk_phase.sin() * bonk_env * 0.45;

        // Bright 16-bit ascending note (slight grace step at top combo).
        let note_freq = if is_peak && t >= 0.055 {
            base_freq * 1.5
        } else {
            base_freq
        };
        let attack = (t / 0.004).min(1.0);
        let chime_env = attack * (-t * 15.0).exp();
        let p = std::f32::consts::TAU * note_freq * t;
        let chime =
            (p.sin() * 0.68 + (p * 2.0).sin() * 0.24 + (p * 3.0).sin() * 0.08) * chime_env * 0.62;

        let sample = (bonk + chime).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a punchy 16-bit hit thud + short descending stumble jingle when hit by an enemy.
pub(crate) fn synthesize_player_hit_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.42;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut thud_phase = 0.0f32;
    let mut note_phase = 0.0f32;

    // Short 4-note descending stumble (E5 -> D5 -> C5 -> G4).
    const NOTES: [(f32, f32, f32); 4] = [
        (0.00, 0.08, 659.25),
        (0.08, 0.16, 587.33),
        (0.16, 0.24, 523.25),
        (0.24, 0.42, 392.00),
    ];

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        // Low tactile hit thud at impact.
        let thud_freq = 210.0 * (-t * 28.0).exp() + 72.0;
        thud_phase += std::f32::consts::TAU * thud_freq / SAMPLE_RATE as f32;
        let thud_env = if t < 0.06 {
            (1.0 - t / 0.06).powf(2.0)
        } else {
            0.0
        };
        let thud = thud_phase.sin() * thud_env * 0.55;

        let mut note = 0.0f32;
        for &(start, end, freq) in &NOTES {
            if t >= start && t < end {
                let lt = t - start;
                let dur = end - start;
                let slide = if end >= 0.40 {
                    freq * (1.0 - 0.14 * (lt / dur))
                } else {
                    freq
                };
                note_phase += std::f32::consts::TAU * slide / SAMPLE_RATE as f32;
                let attack = (lt / 0.005).min(1.0);
                let env = attack * (1.0 - lt / dur).powf(1.3);
                // Warm retro triangle/square blend.
                let wave = note_phase.sin() * 0.65
                    + (note_phase * 2.0).sin() * 0.20
                    + (note_phase * 3.0).sin() * 0.15;
                note = wave * env * 0.58;
                break;
            }
        }

        let sample = (thud + note).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a playful falling slide-whistle + soft airy whoosh when falling into a pit.
pub(crate) fn synthesize_pit_fall_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.48;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    let mut rng: u32 = 0xB17E_F00D;
    let mut lp = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;

        // Smooth downward pitch whistle (760 Hz -> 145 Hz) with subtle vibrato.
        let base_freq = 145.0 + 615.0 * (-t * 4.4).exp();
        let vibrato = 1.0 + 0.015 * (std::f32::consts::TAU * 11.0 * t).sin();
        phase += std::f32::consts::TAU * base_freq * vibrato / SAMPLE_RATE as f32;

        let attack = (t / 0.015).min(1.0);
        let env = attack * (1.0 - u).powf(1.25);
        let whistle =
            (phase.sin() * 0.80 + (phase * 2.0).sin() * 0.15 + (phase * 3.0).sin() * 0.05)
                * env
                * 0.60;

        // Soft breeze whoosh layered beneath the fall.
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += 0.08 * (white - lp);
        let breeze = lp * (u * std::f32::consts::PI).sin() * 0.24;

        // Quiet muted thump near the bottom of the fall.
        let plop = if t >= 0.36 {
            let lt = t - 0.36;
            let penv = (1.0 - lt / 0.12).max(0.0).powf(2.2);
            (std::f32::consts::TAU * 105.0 * lt).sin() * penv * 0.28
        } else {
            0.0
        };

        let sample = (whistle + breeze + plop).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a bright 16-bit golden meadow bell strike followed by a short celebratory chime fanfare.
pub(crate) fn synthesize_goal_bell_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 1.60;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);

    // Cheerful ascending D-major bell chime fanfare (start, duration, freq Hz, gain).
    const CHIMES: [(f32, f32, f32, f32); 9] = [
        (0.00, 0.72, 587.33, 0.48),  // D5 bell strike
        (0.14, 0.36, 739.99, 0.32),  // F#5
        (0.27, 0.36, 880.00, 0.34),  // A5
        (0.40, 0.42, 1174.66, 0.38), // D6
        (0.55, 0.30, 987.77, 0.30),  // B5
        (0.67, 0.30, 1108.73, 0.32), // C#6
        (0.80, 0.80, 1174.66, 0.42), // D6 final bell chord root
        (0.80, 0.78, 880.00, 0.24),  // A5 chord fifth
        (0.80, 0.75, 739.99, 0.20),  // F#5 chord third
    ];

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0f32;

        // Initial metallic golden bell ring with inharmonic chime overtones + crisp clapper tap.
        if t < 0.95 {
            let attack = (t / 0.0025).min(1.0);
            let p1 = std::f32::consts::TAU * 587.33 * t;
            let p2 = std::f32::consts::TAU * 1174.66 * t;
            let p3 = std::f32::consts::TAU * 1409.6 * t; // classic bell minor-third/shimmer partial
            let p4 = std::f32::consts::TAU * 1762.0 * t;
            let bell = p1.sin() * (-t * 4.2).exp() * 0.44
                + p2.sin() * (-t * 6.5).exp() * 0.28
                + p3.sin() * (-t * 9.5).exp() * 0.16
                + p4.sin() * (-t * 14.0).exp() * 0.10;
            let clapper = if t < 0.014 {
                (std::f32::consts::TAU * 2640.0 * t).sin() * (1.0 - t / 0.014).powf(2.0) * 0.28
            } else {
                0.0
            };
            mix += attack * (bell * 0.56 + clapper);
        }

        for &(start, dur, freq, gain) in &CHIMES {
            if t >= start && t < start + dur {
                let lt = t - start;
                let attack = (lt / 0.004).min(1.0);
                let decay = (-lt * (4.8 / dur.max(0.25))).exp();
                let fade_out = ((dur - lt) / 0.03).clamp(0.0, 1.0);
                let p = std::f32::consts::TAU * freq * lt;
                let tone = p.sin() * 0.70
                    + (p * 2.0).sin() * 0.20 * (-lt * 6.0).exp()
                    + (p * 3.0).sin() * 0.10 * (-lt * 11.0).exp();
                mix += tone * attack * decay * fade_out * gain;
            }
        }

        let sample = mix.clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp 16-bit two-note coin pickup chime (B5 -> E6).
pub(crate) fn synthesize_coin_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.25;
    const SPLIT_SECS: f32 = 0.055;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let (freq, lt, decay_rate) = if t < SPLIT_SECS {
            (987.77f32, t, 8.0f32) // B5
        } else {
            (1318.51f32, t - SPLIT_SECS, 14.0f32) // E6
        };
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (lt / 0.002).min(1.0);
        let env = attack * (-lt * decay_rate).exp();
        let fade = ((DURATION_SECS - t) / 0.02).clamp(0.0, 1.0);
        let wave = phase.sin() * 0.65
            + (phase * 2.0).sin() * 0.22 * (-lt * 10.0).exp()
            + (phase * 3.0).sin() * 0.10 * (-lt * 18.0).exp();
        let sample = (wave * env * fade * 0.85).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a sparkling 16-bit ascending lunar chime when collecting a big Moon Coin.
pub(crate) fn synthesize_moon_coin_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.62;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);

    const NOTES: [(f32, f32, f32, f32); 5] = [
        (0.00, 0.22, 659.25, 0.36),  // E5
        (0.06, 0.24, 830.61, 0.36),  // G#5
        (0.12, 0.28, 987.77, 0.38),  // B5
        (0.18, 0.44, 1318.51, 0.44), // E6
        (0.18, 0.42, 1661.22, 0.24), // G#6 shimmer
    ];

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0f32;
        for &(start, dur, freq, gain) in &NOTES {
            if t >= start && t < start + dur {
                let lt = t - start;
                let attack = (lt / 0.003).min(1.0);
                let decay = (-lt * (5.2 / dur.max(0.2))).exp();
                let fade = ((dur - lt) / 0.03).clamp(0.0, 1.0);
                let p = std::f32::consts::TAU * freq * lt;
                let tone = p.sin() * 0.68
                    + (p * 2.0).sin() * 0.22 * (-lt * 7.0).exp()
                    + (p * 3.0).sin() * 0.10 * (-lt * 12.0).exp();
                mix += tone * attack * decay * fade * gain;
            }
        }
        let sample = mix.clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

pub(crate) fn embedded_music(name: &str) -> Option<&'static [u8]> {
    embedded::MUSIC
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, bytes)| *bytes)
}

pub(crate) fn load_music_bytes(name: &str) -> Result<Vec<u8>, String> {
    let path = std::path::Path::new("content").join("music").join(name);
    match std::fs::read(&path) {
        Ok(bytes) => Ok(bytes),
        Err(err) => embedded_music(name)
            .map(|b| b.to_vec())
            .ok_or_else(|| format!("{}: {err}", path.display())),
    }
}

pub(crate) fn decode_mp3_to_wav(mp3: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = rmp3::Decoder::new(mp3);
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut pcm: Vec<i16> = Vec::new();
    while let Some(frame) = decoder.next() {
        if let rmp3::Frame::Audio(audio) = frame {
            if sample_rate == 0 {
                sample_rate = audio.sample_rate();
                channels = audio.channels();
            }
            pcm.extend_from_slice(audio.samples());
        }
    }
    if sample_rate == 0 || channels == 0 || pcm.is_empty() {
        return Err("empty or invalid MP3 stream".into());
    }
    let data_bytes = u32::try_from(pcm.len() * 2).map_err(|_| "MP3 too large".to_string())?;
    let byte_rate = sample_rate * u32::from(channels) * 2;
    let block_align = channels * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    Ok(wav)
}

pub(crate) fn prepare_audio_bytes(name: &str, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let is_mp3 = std::path::Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"));
    if is_mp3 {
        decode_mp3_to_wav(&bytes)
    } else {
        Ok(bytes)
    }
}

/// Per-track rhythmic timing metadata for beat-synchronized world animations.
///
/// Future tracks opt into beat-synced visuals automatically by adding an entry
/// to [`TRACK_BEAT_TABLE`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrackBeatInfo {
    /// Track filename matching `Level::music` / `WorldMap::music`.
    pub(crate) track: &'static str,
    /// Tempo in beats per minute (quarter-note pulse).
    pub(crate) bpm: f64,
    /// Number of beats per bar (e.g. `2` for 2/4 time, `4` for 4/4 time).
    pub(crate) beats_per_bar: u32,
    /// Seamless audio loop duration in seconds (`0.0` if non-looping).
    pub(crate) loop_secs: f64,
    /// Optional lead-in offset before beat 1 in seconds.
    pub(crate) phase_offset_secs: f64,
}

/// Data-driven beat timing table for tracks with beat-synced visuals.
pub(crate) const TRACK_BEAT_TABLE: &[TrackBeatInfo] = &[
    // Meadow Trail - Tailwind: 2/4 time, 540 ms/beat (111.111... BPM),
    // 48 bars = 96 beats = 51.84 s exact gapless loop with beat 1 at 0.0 s.
    TrackBeatInfo {
        track: "04-meadow-trail.ogg",
        bpm: 60.0 / 0.54,
        beats_per_bar: 2,
        loop_secs: 51.84,
        phase_offset_secs: 0.0,
    },
    // Meadow Trail - Sky Skip: 64 bars of 2/4, 400 ms per beat.
    TrackBeatInfo {
        track: "05-sky-skip.ogg",
        bpm: 150.0,
        beats_per_bar: 2,
        loop_secs: 51.2,
        phase_offset_secs: 0.0,
    },
    // Meadow Trail - Kite Parade: 64 bars of swung 2/4, 450 ms per beat.
    TrackBeatInfo {
        track: "06-kite-parade.ogg",
        bpm: 60.0 / 0.45,
        beats_per_bar: 2,
        loop_secs: 57.6,
        phase_offset_secs: 0.0,
    },
];

/// Look up rhythmic beat metadata for `track`, if configured.
pub(crate) fn track_beat_info(track: &str) -> Option<&'static TrackBeatInfo> {
    TRACK_BEAT_TABLE.iter().find(|entry| entry.track == track)
}

/// Snapshot of the active music track's rhythmic phase for a rendered frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BeatState {
    /// True when a beat-mapped music track is actively playing.
    pub(crate) active: bool,
    /// Fractional progress within the current beat, in `[0.0, 1.0)`.
    pub(crate) beat_phase: f32,
    /// Zero-based beat index within the current loop.
    pub(crate) beat_index: u32,
    /// Zero-based beat index within the current bar (`0..beats_per_bar`).
    pub(crate) bar_beat: u32,
    /// Snappy ease-out bounce in `[0.0, 1.0]` peaking on every beat downbeat.
    pub(crate) pulse: f32,
    /// Stronger accent in `[0.0, 1.0]` peaking on beat 1 of each bar (`bar_beat == 0`).
    pub(crate) bar_pulse: f32,
    /// Smooth rhythmic alternating sway in `[-1.0, 1.0]`: `+1` on beat 1, `-1` on beat 2.
    pub(crate) sway: f32,
}

impl TrackBeatInfo {
    /// Evaluate the beat phase and rhythmic animation curves at `elapsed_secs` after track start.
    pub(crate) fn beat_state_at(&self, elapsed_secs: f64) -> BeatState {
        if self.bpm <= 0.0 || self.beats_per_bar == 0 || !elapsed_secs.is_finite() {
            return BeatState::default();
        }
        let beat_secs = 60.0 / self.bpm;
        let shifted = if self.loop_secs > 0.0 {
            let loop_pos = elapsed_secs.rem_euclid(self.loop_secs);
            (loop_pos - self.phase_offset_secs).rem_euclid(self.loop_secs)
        } else {
            (elapsed_secs - self.phase_offset_secs).max(0.0)
        };
        let total_beats = shifted / beat_secs;
        let mut beat_index = total_beats.floor() as u32;
        let mut beat_phase = (total_beats - total_beats.floor()) as f32;
        if beat_phase >= 1.0 {
            beat_phase = 0.0;
            beat_index = beat_index.wrapping_add(1);
        }
        if self.loop_secs > 0.0 {
            let loop_beats = (self.loop_secs / beat_secs).round() as u32;
            if loop_beats > 0 {
                beat_index %= loop_beats;
            }
        }
        let bar_beat = beat_index % self.beats_per_bar;
        let pulse = (1.0 - beat_phase).powi(3);
        let bar_pulse = if bar_beat == 0 { pulse } else { 0.0 };
        let two_beat_phase = ((beat_index % 2) as f32 + beat_phase) * 0.5;
        let sway = (two_beat_phase * std::f32::consts::TAU).cos();
        BeatState {
            active: true,
            beat_phase,
            beat_index,
            bar_beat,
            pulse,
            bar_pulse,
            sway,
        }
    }
}

pub(crate) struct MusicPlayer {
    track: Option<String>,
    beat_info: Option<&'static TrackBeatInfo>,
    started_at: Option<f64>,
    sound: Option<Sound>,
    pub(crate) muted: bool,
}

impl MusicPlayer {
    pub(crate) fn new() -> Self {
        Self {
            track: None,
            beat_info: None,
            started_at: None,
            sound: None,
            muted: false,
        }
    }

    pub(crate) async fn set_track(
        &mut self,
        track: Option<&str>,
        force_reload: bool,
    ) -> Result<(), String> {
        if !force_reload && self.track.as_deref() == track {
            return Ok(());
        }
        if let Some(s) = self.sound.take() {
            stop_sound(&s);
        }
        self.track = None;
        self.beat_info = None;
        self.started_at = None;
        let Some(name) = track else {
            return Ok(());
        };
        let raw = load_music_bytes(name)?;
        let bytes = prepare_audio_bytes(name, raw)?;
        let sound = load_sound_from_bytes(&bytes)
            .await
            .map_err(|e| format!("{name}: {e}"))?;
        let volume = if self.muted { 0.0 } else { MUSIC_VOLUME };
        play_sound(
            &sound,
            PlaySoundParams {
                looped: true,
                volume,
            },
        );
        self.track = Some(name.to_string());
        self.beat_info = track_beat_info(name);
        self.started_at = Some(macroquad::time::get_time());
        self.sound = Some(sound);
        Ok(())
    }

    pub(crate) fn stop(&mut self) {
        if let Some(s) = self.sound.take() {
            stop_sound(&s);
        }
        self.track = None;
        self.beat_info = None;
        self.started_at = None;
    }

    /// Return the rhythmic beat state at wall-clock time `now_secs` (from `get_time()`).
    ///
    /// Stays running when muted (since audio continues at volume `0.0`), and returns an
    /// inactive neutral [`BeatState`] when stopped or playing a track without beat metadata.
    pub(crate) fn beat_state(&self, now_secs: f64) -> BeatState {
        let (Some(info), Some(started_at)) = (self.beat_info, self.started_at) else {
            return BeatState::default();
        };
        info.beat_state_at((now_secs - started_at).max(0.0))
    }

    pub(crate) fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        if let Some(s) = &self.sound {
            let volume = if self.muted { 0.0 } else { MUSIC_VOLUME };
            set_sound_volume(s, volume);
        }
        self.muted
    }
}

pub(crate) fn play_sfx(sfx: Option<&Sound>, muted: bool, volume: f32) {
    if !muted && let Some(sound) = sfx {
        play_sound(
            sound,
            PlaySoundParams {
                looped: false,
                volume,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meadow_trail_metadata_and_beat_progression() {
        let info = track_beat_info("04-meadow-trail.ogg").expect("meadow trail has beat info");
        assert_eq!(info.beats_per_bar, 2);
        assert!((info.bpm - 111.111_111_111).abs() < 1e-4);
        assert!((info.loop_secs - 51.84).abs() < 1e-9);
        assert_eq!(info.phase_offset_secs, 0.0);

        // Beat 1 (bar 0, beat 0) downbeat at t = 0.0 s.
        let b0 = info.beat_state_at(0.0);
        assert!(b0.active);
        assert_eq!(b0.beat_index, 0);
        assert_eq!(b0.bar_beat, 0);
        assert!(b0.beat_phase.abs() < 1e-5);
        assert!((b0.pulse - 1.0).abs() < 1e-5);
        assert!((b0.bar_pulse - 1.0).abs() < 1e-5);
        assert!((b0.sway - 1.0).abs() < 1e-5);

        // Midpoint of beat 1 at t = 0.27 s.
        let mid = info.beat_state_at(0.27);
        assert_eq!(mid.beat_index, 0);
        assert_eq!(mid.bar_beat, 0);
        assert!((mid.beat_phase - 0.5).abs() < 1e-4);
        assert!((mid.pulse - 0.125).abs() < 1e-4);
        assert!(mid.sway.abs() < 1e-4);

        // Beat 2 (bar 0, beat 1) downbeat at t = 0.54 s.
        let b1 = info.beat_state_at(0.54);
        assert_eq!(b1.beat_index, 1);
        assert_eq!(b1.bar_beat, 1);
        assert!(b1.beat_phase.abs() < 1e-5);
        assert!((b1.pulse - 1.0).abs() < 1e-5);
        assert_eq!(b1.bar_pulse, 0.0);
        assert!((b1.sway - (-1.0)).abs() < 1e-5);

        // Bar 1 beat 1 at t = 1.08 s.
        let b2 = info.beat_state_at(1.08);
        assert_eq!(b2.beat_index, 2);
        assert_eq!(b2.bar_beat, 0);
        assert!((b2.bar_pulse - 1.0).abs() < 1e-5);
        assert!((b2.sway - 1.0).abs() < 1e-5);
    }

    #[test]
    fn sky_skip_marimba_break_and_loop_land_on_downbeats() {
        let track = "05-sky-skip.ogg";
        assert!(embedded_music(track).unwrap().starts_with(b"OggS"));
        let info = track_beat_info(track).unwrap();
        let solo = info.beat_state_at(32.0);
        assert_eq!((solo.beat_index, solo.bar_beat), (80, 0));
        assert_eq!(info.beat_state_at(51.0).beat_index, 127);
        let restart = info.beat_state_at(51.2);
        assert_eq!(restart.beat_index, 0);
        assert_eq!(restart.bar_pulse, 1.0);
    }

    #[test]
    fn kite_parade_refrain_and_loop_start_on_downbeats() {
        let track = "06-kite-parade.ogg";
        assert!(embedded_music(track).unwrap().starts_with(b"OggS"));
        let info = track_beat_info(track).unwrap();
        let refrain = info.beat_state_at(50.4);
        assert_eq!((refrain.beat_index, refrain.bar_beat), (112, 0));
        assert_eq!(info.beat_state_at(57.5).beat_index, 127);
        let restart = info.beat_state_at(57.6);
        assert_eq!(restart.beat_index, 0);
        assert_eq!(restart.bar_pulse, 1.0);
    }

    #[test]
    fn beat_clock_wraps_cleanly_across_multiple_loops() {
        let info = track_beat_info("04-meadow-trail.ogg").unwrap();

        // Exact loop seam at 1x and 5x loop duration lands cleanly back on beat 0.
        for loops in [1.0, 2.0, 5.0] {
            let seam = info.beat_state_at(info.loop_secs * loops);
            assert!(seam.active);
            assert_eq!(seam.beat_index, 0);
            assert_eq!(seam.bar_beat, 0);
            assert!(seam.beat_phase < 1e-4);
            assert!((seam.sway - 1.0).abs() < 1e-4);
        }

        let c_part = info.beat_state_at(34.56);
        assert_eq!(c_part.beat_index, 64);
        assert_eq!(c_part.bar_beat, 0);

        // Just before the seam, rounding must keep the phase and index in range.
        let near_end = info.beat_state_at(info.loop_secs - 1e-9);
        assert!(near_end.active);
        assert!(near_end.beat_phase >= 0.0 && near_end.beat_phase < 1.0);
        assert!(near_end.beat_index < 96);

        // Mid-loop offset after several loops matches first loop.
        let first = info.beat_state_at(12.96 + 0.18);
        let later = info.beat_state_at(info.loop_secs * 3.0 + 12.96 + 0.18);
        assert_eq!(first.beat_index, later.beat_index);
        assert_eq!(first.bar_beat, later.bar_beat);
        assert!((first.beat_phase - later.beat_phase).abs() < 1e-4);
        assert!((first.sway - later.sway).abs() < 1e-4);
    }

    #[test]
    fn phase_offset_aligns_beat_one_and_wraps_lead_in() {
        let offset_track = TrackBeatInfo {
            track: "test-offset.ogg",
            bpm: 120.0,
            beats_per_bar: 4,
            loop_secs: 8.0,
            phase_offset_secs: 0.25,
        };

        // Beat 0 begins right at phase_offset_secs = 0.25 s.
        let at_start = offset_track.beat_state_at(0.25);
        assert!(at_start.active);
        assert_eq!(at_start.beat_index, 0);
        assert_eq!(at_start.bar_beat, 0);
        assert!(at_start.beat_phase.abs() < 1e-5);

        // One beat later (0.5 s at 120 BPM) -> beat 1 at t = 0.75 s.
        let beat_1 = offset_track.beat_state_at(0.75);
        assert_eq!(beat_1.beat_index, 1);
        assert_eq!(beat_1.bar_beat, 1);
        assert!(beat_1.beat_phase.abs() < 1e-5);

        // During the 0.25 s lead-in (t = 0.0 s), wrapped smoothly to the final half-beat of the loop.
        let lead_in = offset_track.beat_state_at(0.0);
        assert!(lead_in.active);
        assert_eq!(lead_in.beat_index, 15);
        assert_eq!(lead_in.bar_beat, 3);
        assert!((lead_in.beat_phase - 0.5).abs() < 1e-5);
    }

    #[test]
    fn unknown_tracks_and_stopped_player_return_inactive_neutral() {
        assert!(track_beat_info("01-sunny-meadow.mp3").is_none());
        assert!(track_beat_info("unknown.ogg").is_none());

        let mut player = MusicPlayer::new();
        assert_eq!(player.beat_state(10.0), BeatState::default());
        assert!(!player.beat_state(10.0).active);

        // Simulate an active mapped track and verify mute preserves clock while stop resets it.
        player.track = Some("04-meadow-trail.ogg".into());
        player.beat_info = track_beat_info("04-meadow-trail.ogg");
        player.started_at = Some(5.0);
        let playing = player.beat_state(5.54);
        assert!(playing.active);
        assert_eq!(playing.beat_index, 1);
        assert_eq!(playing.bar_beat, 1);

        player.toggle_mute();
        assert!(player.muted);
        let while_muted = player.beat_state(6.08);
        assert!(while_muted.active);
        assert_eq!(while_muted.beat_index, 2);
        assert_eq!(while_muted.bar_beat, 0);

        player.stop();
        assert_eq!(player.beat_state(6.62), BeatState::default());
    }
}

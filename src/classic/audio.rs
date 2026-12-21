use crate::classic::broadcast::Shot;
use raylib_sys as rl;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Deal,
    Check,
    Chips,
    Raise,
    Flip,
    Pot,
    Out,
    Stage,
    AllIn,
}
impl Cue {
    pub fn for_shot(shot: &Shot) -> Self {
        match shot {
            Shot::AllIn(_) => Self::AllIn,
            Shot::Explain => Self::Check,
            Shot::Recap => Self::Pot,
            Shot::Opening | Shot::Advance(_) => Self::Stage,
            Shot::Reveal(_) | Shot::Runout(_) => Self::Flip,
            Shot::Compare(_) => Self::Check,
            Shot::Award(_) => Self::Pot,
            Shot::Exit(_) => Self::Out,
        }
    }
    pub fn samples(self) -> Vec<i16> {
        let recording: &[u8] = match self {
            Self::Chips => include_bytes!("../../assets/chips/call.pcm"),
            Self::Raise => include_bytes!("../../assets/chips/raise.pcm"),
            Self::Pot => include_bytes!("../../assets/chips/collect.pcm"),
            Self::AllIn => include_bytes!("../../assets/chips/push.pcm"),
            _ => &[],
        };
        if !recording.is_empty() {
            return recording
                .chunks_exact(2)
                .map(|bytes| i16::from_le_bytes([bytes[0], bytes[1]]))
                .collect();
        }
        let duration = match self {
            Self::Stage => 1.15,
            Self::Out => 0.8,
            _ => 0.24,
        };
        let mut state = 13u32;
        let mut previous = 0.;
        (0..(24000. * duration) as usize)
            .map(|index| {
                let time = index as f32 / 24000.;
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (state >> 8) as f32 / 8388608. - 1.;
                let high = noise - previous;
                previous = noise;
                let ring = |start: f32, freq: f32, decay: f32| {
                    let age = time - start;
                    if age < 0. {
                        return 0.;
                    }
                    (age * 900.).min(1.)
                        * (-age * decay).exp()
                        * (std::f32::consts::TAU * freq * age).sin()
                };
                let tap = |start: f32, freq: f32| {
                    0.42 * ring(start, freq, 50.)
                        + 0.21 * ring(start, freq * 1.57, 72.)
                        + 0.12 * ring(start, 490., 100.)
                };
                let swish = |offset: f32| {
                    let age = time - offset;
                    if age < 0. {
                        0.
                    } else {
                        high * (age * 120.).min(1.) * (-age * 32.).exp() * 0.27
                    }
                };
                let value = match self {
                    Self::AllIn | Self::Chips | Self::Raise | Self::Pot => {
                        unreachable!("recorded cue")
                    }
                    Self::Deal => swish(0.) + swish(0.085),
                    Self::Flip => swish(0.) + tap(0.095, 860.) * 0.55,
                    Self::Check => tap(0., 330.) * 0.7 + tap(0.095, 310.) * 0.55,
                    Self::Out => 0.42 * ring(0., 196., 6.) + 0.48 * ring(0.17, 146.83, 6.),
                    Self::Stage => {
                        0.30 * ring(0., 392., 5.)
                            + 0.33 * ring(0.15, 493.88, 5.)
                            + 0.38 * ring(0.30, 587.33, 5.)
                            + 0.28 * ring(0.46, 783.99, 5.)
                    }
                };
                (value.clamp(-0.92, 0.92) * 20000.) as i16
            })
            .collect()
    }
}
pub struct Audio {
    sounds: Vec<rl::Sound>,
}
impl Audio {
    pub fn open() -> Self {
        unsafe {
            rl::InitAudioDevice();
            let mut sounds = vec![];
            if rl::IsAudioDeviceReady() {
                for cue in [
                    Cue::Deal,
                    Cue::Check,
                    Cue::Chips,
                    Cue::Raise,
                    Cue::Flip,
                    Cue::Pot,
                    Cue::Out,
                    Cue::Stage,
                    Cue::AllIn,
                ] {
                    let mut pcm = cue.samples();
                    let wave = rl::Wave {
                        frameCount: pcm.len() as u32,
                        sampleRate: 24000,
                        sampleSize: 16,
                        channels: 1,
                        data: pcm.as_mut_ptr().cast(),
                    };
                    sounds.push(rl::LoadSoundFromWave(wave));
                }
            }
            Self { sounds }
        }
    }
    pub fn play(&self, cue: Cue, muted: bool) {
        if !muted {
            if let Some(&sound) = self.sounds.get(cue as usize) {
                unsafe {
                    if rl::IsSoundValid(sound) {
                        rl::PlaySound(sound);
                    }
                }
            }
        }
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            for sound in self.sounds.drain(..) {
                if rl::IsSoundValid(sound) {
                    rl::UnloadSound(sound);
                }
            }
            if rl::IsAudioDeviceReady() {
                rl::CloseAudioDevice();
            }
        }
    }
}

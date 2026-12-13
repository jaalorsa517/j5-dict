use std::collections::VecDeque;
use std::io::Cursor;

use hound::{SampleFormat, WavSpec, WavWriter};

use crate::application::ports::{AppError, VadTrimmedAudio, VoiceActivityPort};

const SAMPLE_RATE: u32 = 16_000;
const EARSHOT_FRAME_LEN: usize = 256; // 16 ms a 16 kHz mono
const PREFILL_FRAMES: usize = 12; // ~192 ms pre-roll para no cortar consonantes iniciales
const ONSET_FRAMES: usize = 2; // ~32 ms consecutivos para confirmar inicio de voz
const HANGOVER_FRAMES: usize = 18; // ~288 ms de cola tras última sílaba

pub struct EarshotVadAdapter;

impl EarshotVadAdapter {
    pub fn new() -> Self {
        Self
    }

    fn encode_pcm16_wav(samples: &[f32]) -> Result<Vec<u8>, AppError> {
        let spec = WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut cursor = Cursor::new(Vec::with_capacity(samples.len() * 2 + 64));
        {
            let mut writer = WavWriter::new(&mut cursor, spec)
                .map_err(|e| AppError::Audio(format!("Error creando buffer WAV: {e}")))?;
            for &s in samples {
                let clamped = if s.is_finite() {
                    s.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let pcm = (clamped * i16::MAX as f32).round() as i16;
                writer
                    .write_sample(pcm)
                    .map_err(|e| AppError::Audio(format!("Error escribiendo sample WAV: {e}")))?;
            }
            writer
                .finalize()
                .map_err(|e| AppError::Audio(format!("Error cerrando buffer WAV: {e}")))?;
        }
        Ok(cursor.into_inner())
    }
}

impl Default for EarshotVadAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceActivityPort for EarshotVadAdapter {
    fn trim_and_encode_wav(
        &self,
        samples_16k: &[f32],
        threshold: f32,
    ) -> Result<VadTrimmedAudio, AppError> {
        if samples_16k.len() < EARSHOT_FRAME_LEN {
            return Ok(VadTrimmedAudio {
                wav_bytes: Vec::new(),
                speech_duration_ms: 0,
                has_speech: false,
            });
        }

        let safe_threshold = threshold.clamp(0.05, 0.95);
        let mut detector = earshot::Detector::default_boxed();
        let mut clamped_frame = [0.0_f32; EARSHOT_FRAME_LEN];
        let mut pre_roll: VecDeque<&[f32]> = VecDeque::with_capacity(PREFILL_FRAMES + 1);

        let mut retained: Vec<f32> = Vec::with_capacity(samples_16k.len());
        let mut in_speech = false;
        let mut onset_count = 0usize;
        let mut hangover_left = 0usize;
        let mut any_speech = false;

        for frame in samples_16k.as_chunks::<EARSHOT_FRAME_LEN>().0 {
            for (dst, &src) in clamped_frame.iter_mut().zip(frame.iter()) {
                *dst = if src.is_finite() {
                    src.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
            }

            let prob = detector.predict_f32(&clamped_frame);
            let rms_energy = (clamped_frame.iter().map(|s| s * s).sum::<f32>()
                / EARSHOT_FRAME_LEN as f32)
                .sqrt();
            let is_voiced = prob >= safe_threshold && rms_energy >= 0.003;

            pre_roll.push_back(frame);
            while pre_roll.len() > PREFILL_FRAMES + 1 {
                pre_roll.pop_front();
            }

            match (in_speech, is_voiced) {
                (false, true) => {
                    onset_count += 1;
                    if onset_count >= ONSET_FRAMES {
                        in_speech = true;
                        any_speech = true;
                        hangover_left = HANGOVER_FRAMES;
                        onset_count = 0;
                        while let Some(buffered) = pre_roll.pop_front() {
                            retained.extend_from_slice(buffered);
                        }
                    }
                }
                (true, true) => {
                    hangover_left = HANGOVER_FRAMES;
                    pre_roll.clear();
                    retained.extend_from_slice(frame);
                }
                (true, false) => {
                    if hangover_left > 0 {
                        hangover_left -= 1;
                        pre_roll.clear();
                        retained.extend_from_slice(frame);
                    } else {
                        in_speech = false;
                    }
                }
                (false, false) => {
                    onset_count = 0;
                }
            }
        }

        if !any_speech || retained.is_empty() {
            return Ok(VadTrimmedAudio {
                wav_bytes: Vec::new(),
                speech_duration_ms: 0,
                has_speech: false,
            });
        }

        let speech_duration_ms = ((retained.len() as u64) * 1000) / SAMPLE_RATE as u64;
        let wav_bytes = Self::encode_pcm16_wav(&retained)?;

        Ok(VadTrimmedAudio {
            wav_bytes,
            speech_duration_ms,
            has_speech: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_pure_silence() {
        let vad = EarshotVadAdapter::new();
        let silence = vec![0.0_f32; 16_000];
        let res = vad.trim_and_encode_wav(&silence, 0.45).unwrap();
        assert!(!res.has_speech);
        assert!(res.wav_bytes.is_empty());
    }

    #[test]
    fn encodes_valid_riff_wav_helper() {
        let samples = vec![0.25_f32; 1600];
        let wav = EarshotVadAdapter::encode_pcm16_wav(&samples).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }
}

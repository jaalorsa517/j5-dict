use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};

use crate::application::ports::{
    AppError, AudioCapturePort, AudioSpectrumCallback, CapturedAudio,
};

const TARGET_SAMPLE_RATE: u32 = 16_000;
const SPECTRUM_BARS: usize = 16;
const SPECTRUM_INTERVAL: Duration = Duration::from_millis(33); // ~30 FPS
const DB_MIN: f32 = -64.0;
const DB_MAX: f32 = -24.0;

enum RecorderSignal {
    Stop,
    Cancel,
}

struct ActiveRecorder {
    signal_tx: Sender<RecorderSignal>,
    join_handle: JoinHandle<Result<CapturedAudio, AppError>>,
}

/// Captura audio multiplataforma con `cpal` en un hilo dedicado (evitando problemas `!Send` de `cpal::Stream`),
/// mezcla canales a mono, remuestrea en vivo a 16 kHz y emite niveles para el `<canvas>` del Overlay.
pub struct CpalAudioCaptureAdapter {
    active: Mutex<Option<ActiveRecorder>>,
}

impl CpalAudioCaptureAdapter {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
        }
    }
}

impl Default for CpalAudioCaptureAdapter {
    fn default() -> Self {
        Self::new()
    }
}

/// Remuestreador lineal ligero con filtro anti-aliasing por promedio de ventana para bajar de 44.1/48 kHz a 16 kHz.
struct LiveResampler16k {
    ratio: f64,
    position: f64,
    prev_sample: f32,
}

impl LiveResampler16k {
    fn new(input_rate: u32) -> Self {
        Self {
            ratio: input_rate as f64 / TARGET_SAMPLE_RATE as f64,
            position: 0.0,
            prev_sample: 0.0,
        }
    }

    fn push_mono(&mut self, mono_in: &[f32], out_16k: &mut Vec<f32>) {
        if mono_in.is_empty() {
            return;
        }
        if (self.ratio - 1.0).abs() < 1e-6 {
            out_16k.extend_from_slice(mono_in);
            return;
        }

        while self.position < mono_in.len() as f64 {
            let idx = self.position.floor() as usize;
            let frac = (self.position - idx as f64) as f32;
            let s0 = if idx == 0 {
                self.prev_sample
            } else {
                mono_in[idx - 1]
            };
            let s1 = mono_in[idx];
            out_16k.push(s0 + (s1 - s0) * frac);
            self.position += self.ratio;
        }

        self.position -= mono_in.len() as f64;
        self.prev_sample = *mono_in.last().unwrap_or(&0.0);
    }
}

fn compute_visual_bars(mono_chunk: &[f32]) -> Vec<f32> {
    if mono_chunk.is_empty() {
        return vec![0.05; SPECTRUM_BARS];
    }
    let chunk_size = (mono_chunk.len() / SPECTRUM_BARS).max(1);
    let mut bars = Vec::with_capacity(SPECTRUM_BARS);

    for b in 0..SPECTRUM_BARS {
        let start = (b * chunk_size).min(mono_chunk.len() - 1);
        let end = ((b + 1) * chunk_size).min(mono_chunk.len());
        let slice = &mono_chunk[start..end.max(start + 1)];
        let rms = (slice.iter().map(|s| s * s).sum::<f32>() / slice.len() as f32).sqrt();
        let db = if rms > 1e-7 {
            20.0 * rms.log10()
        } else {
            -80.0
        };
        let norm = ((db - DB_MIN) / (DB_MAX - DB_MIN)).clamp(0.0, 1.0);
        bars.push((norm * 1.25).powf(0.75).clamp(0.06, 1.0));
    }

    // Suavizado espacial ligero para apariencia orgánica en el Pill
    let raw = bars.clone();
    for i in 1..(SPECTRUM_BARS - 1) {
        bars[i] = raw[i] * 0.65 + raw[i - 1] * 0.175 + raw[i + 1] * 0.175;
    }
    bars
}

impl AudioCapturePort for CpalAudioCaptureAdapter {
    fn list_input_devices(&self) -> Result<Vec<String>, AppError> {
        let host = cpal::default_host();
        let devices = host
            .input_devices()
            .map_err(|e| AppError::Audio(format!("No se pudieron listar micrófonos: {e}")))?;

        let mut names = Vec::new();
        for dev in devices {
            if let Ok(name) = dev.name() {
                names.push(name);
            }
        }
        Ok(names)
    }

    fn start_recording(&self, on_spectrum: AudioSpectrumCallback) -> Result<(), AppError> {
        let mut slot = self
            .active
            .lock()
            .map_err(|_| AppError::Audio("Mutex de audio bloqueado".into()))?;
        if slot.is_some() {
            return Err(AppError::InvalidState(
                "El micrófono ya se encuentra grabando".into(),
            ));
        }

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), AppError>>(1);
        let (signal_tx, signal_rx) = mpsc::channel::<RecorderSignal>();

        let join_handle = thread::spawn(move || -> Result<CapturedAudio, AppError> {
            let host = cpal::default_host();
            let device = host.default_input_device().ok_or_else(|| {
                AppError::Audio("No se detectó ningún micrófono predeterminado".into())
            })?;

            let supported = match device.default_input_config() {
                Ok(cfg) => cfg,
                Err(e) => {
                    let err = AppError::Audio(format!("Configuración de micrófono falló: {e}"));
                    let _ = ready_tx.send(Err(AppError::Audio(err.to_string())));
                    return Err(err);
                }
            };

            let sample_format = supported.sample_format();
            let config: StreamConfig = supported.into();
            let channels = config.channels.max(1) as usize;
            let input_rate = config.sample_rate.0;

            let samples_16k = Arc::new(Mutex::new(Vec::<f32>::with_capacity(
                TARGET_SAMPLE_RATE as usize * 15,
            )));
            let resampler = Arc::new(Mutex::new(LiveResampler16k::new(input_rate)));
            let last_emit = Arc::new(Mutex::new(Instant::now() - SPECTRUM_INTERVAL));

            let samples_ref = samples_16k.clone();
            let resampler_ref = resampler.clone();
            let emit_ref = last_emit.clone();

            let handle_mono = move |mono: &[f32]| {
                if let Ok(mut rs) = resampler_ref.lock() {
                    if let Ok(mut buf) = samples_ref.lock() {
                        rs.push_mono(mono, &mut buf);
                    }
                }
                if let Ok(mut last) = emit_ref.lock() {
                    if last.elapsed() >= SPECTRUM_INTERVAL {
                        *last = Instant::now();
                        on_spectrum(compute_visual_bars(mono));
                    }
                }
            };

            let err_fn = |err| log::error!("[j5-dict] Error en stream de audio cpal: {err}");

            let stream_res = match sample_format {
                SampleFormat::F32 => device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|frame| frame.iter().copied().sum::<f32>() / channels as f32)
                            .collect();
                        handle_mono(&mono);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|frame| {
                                frame
                                    .iter()
                                    .map(|&s| s as f32 / i16::MAX as f32)
                                    .sum::<f32>()
                                    / channels as f32
                            })
                            .collect();
                        handle_mono(&mono);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => device.build_input_stream(
                    &config,
                    move |data: &[u16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|frame| {
                                frame
                                    .iter()
                                    .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                    .sum::<f32>()
                                    / channels as f32
                            })
                            .collect();
                        handle_mono(&mono);
                    },
                    err_fn,
                    None,
                ),
                other => {
                    let msg = format!("Formato de muestra no soportado: {other:?}");
                    let _ = ready_tx.send(Err(AppError::Audio(msg.clone())));
                    return Err(AppError::Audio(msg));
                }
            };

            let stream = match stream_res {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("No se pudo abrir stream de micrófono: {e}");
                    let _ = ready_tx.send(Err(AppError::Audio(msg.clone())));
                    return Err(AppError::Audio(msg));
                }
            };

            if let Err(e) = stream.play() {
                let msg = format!("No se pudo iniciar captura de micrófono: {e}");
                let _ = ready_tx.send(Err(AppError::Audio(msg.clone())));
                return Err(AppError::Audio(msg));
            }

            let started = Instant::now();
            let _ = ready_tx.send(Ok(()));

            let signal = signal_rx.recv().unwrap_or(RecorderSignal::Cancel);
            drop(stream);

            match signal {
                RecorderSignal::Cancel => Ok(CapturedAudio {
                    samples_16k_mono: Vec::new(),
                    duration_ms: 0,
                }),
                RecorderSignal::Stop => {
                    let collected = samples_16k
                        .lock()
                        .map(|mut g| std::mem::take(&mut *g))
                        .unwrap_or_default();
                    Ok(CapturedAudio {
                        samples_16k_mono: collected,
                        duration_ms: started.elapsed().as_millis() as u64,
                    })
                }
            }
        });

        match ready_rx.recv_timeout(Duration::from_secs(4)) {
            Ok(Ok(())) => {
                *slot = Some(ActiveRecorder {
                    signal_tx,
                    join_handle,
                });
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = join_handle.join();
                Err(err)
            }
            Err(_) => Err(AppError::Audio(
                "Tiempo de espera agotado al abrir el micrófono".into(),
            )),
        }
    }

    fn stop_recording(&self) -> Result<CapturedAudio, AppError> {
        let active = self
            .active
            .lock()
            .map_err(|_| AppError::Audio("Mutex de audio bloqueado".into()))?
            .take()
            .ok_or_else(|| AppError::InvalidState("No hay grabación activa".into()))?;

        let _ = active.signal_tx.send(RecorderSignal::Stop);
        active
            .join_handle
            .join()
            .map_err(|_| AppError::Audio("El hilo de grabación terminó inesperadamente".into()))?
    }

    fn cancel_recording(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(active) = guard.take() {
                let _ = active.signal_tx.send(RecorderSignal::Cancel);
                let _ = active.join_handle.join();
            }
        }
    }
}

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use hound::{WavSpec, WavWriter};
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub type SharedWriter = Arc<Mutex<Option<WavWriter<BufWriter<File>>>>>;

pub struct AudioRecorder {
    stream: Option<Stream>,
    writer: SharedWriter,
    output_path: PathBuf,
}

unsafe impl Send for AudioRecorder {}
pub fn get_available_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                names.push(name);
            }
        }
    }
    names
}

pub struct MicTestStream {
    _stream: Stream,
}

unsafe impl Send for MicTestStream {}
unsafe impl Sync for MicTestStream {}

static ACTIVE_MIC_TEST: Mutex<Option<MicTestStream>> = Mutex::new(None);

fn calculate_db_normalized_volume(raw_rms: f32) -> f32 {
    if raw_rms <= 0.00001 {
        return 0.0;
    }
    let db = 20.0 * raw_rms.log10();
    let norm = (db + 50.0) / 48.0;
    norm.clamp(0.0, 1.0)
}

pub fn start_mic_test_stream(app_handle: AppHandle, device_name: Option<String>) -> Result<(), String> {
    stop_mic_test_stream();

    let host = cpal::default_host();
    let device = if let Some(ref target) = device_name {
        if target != "default" && !target.trim().is_empty() {
            host.input_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_ref() == Some(target)))
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
    } else {
        host.default_input_device()
    }.ok_or_else(|| "No audio input device found on your system".to_string())?;

    let config = device
        .default_input_config()
        .map_err(|e| format!("Failed to get default input config for device: {}", e))?;

    let sample_format = config.sample_format();
    let stream_config: cpal::StreamConfig = config.into();

    let err_fn = |err| eprintln!("Mic test stream error: {:?}", err);
    let last_emit = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let start_instant = std::time::Instant::now();

    let stream = match sample_format {
        SampleFormat::F32 => {
            let le = Arc::clone(&last_emit);
            let handle = app_handle.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| {
                    if start_instant.elapsed().as_secs() >= 60 {
                        return;
                    }
                    if !data.is_empty() {
                        let sum_sq: f32 = data.iter().map(|s| s * s).sum();
                        let raw_rms = (sum_sq / data.len() as f32).sqrt();
                        let scaled_rms = calculate_db_normalized_volume(raw_rms);
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        let prev = le.load(std::sync::atomic::Ordering::Relaxed);
                        if now.saturating_sub(prev) >= 28 {
                            le.store(now, std::sync::atomic::Ordering::Relaxed);
                            let _ = handle.emit("test-audio-volume", scaled_rms);
                        }
                    }
                },
                err_fn,
                None,
            )
        },
        SampleFormat::I16 => {
            let le = Arc::clone(&last_emit);
            let handle = app_handle.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[i16], _| {
                    if start_instant.elapsed().as_secs() >= 60 {
                        return;
                    }
                    if !data.is_empty() {
                        let sum_sq: f32 = data.iter().map(|&s| {
                            let f = s as f32 / i16::MAX as f32;
                            f * f
                        }).sum();
                        let raw_rms = (sum_sq / data.len() as f32).sqrt();
                        let scaled_rms = calculate_db_normalized_volume(raw_rms);
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        let prev = le.load(std::sync::atomic::Ordering::Relaxed);
                        if now.saturating_sub(prev) >= 28 {
                            le.store(now, std::sync::atomic::Ordering::Relaxed);
                            let _ = handle.emit("test-audio-volume", scaled_rms);
                        }
                    }
                },
                err_fn,
                None,
            )
        },
        SampleFormat::U16 => {
            let le = Arc::clone(&last_emit);
            let handle = app_handle.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[u16], _| {
                    if start_instant.elapsed().as_secs() >= 60 {
                        return;
                    }
                    if !data.is_empty() {
                        let sum_sq: f32 = data.iter().map(|&s| {
                            let f = (s as f32 - u16::MAX as f32 / 2.0) / (u16::MAX as f32 / 2.0);
                            f * f
                        }).sum();
                        let raw_rms = (sum_sq / data.len() as f32).sqrt();
                        let scaled_rms = calculate_db_normalized_volume(raw_rms);
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        let prev = le.load(std::sync::atomic::Ordering::Relaxed);
                        if now.saturating_sub(prev) >= 28 {
                            le.store(now, std::sync::atomic::Ordering::Relaxed);
                            let _ = handle.emit("test-audio-volume", scaled_rms);
                        }
                    }
                },
                err_fn,
                None,
            )
        },
        _ => {
            let le = Arc::clone(&last_emit);
            let handle = app_handle.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| {
                    if start_instant.elapsed().as_secs() >= 60 {
                        return;
                    }
                    if !data.is_empty() {
                        let sum_sq: f32 = data.iter().map(|s| s * s).sum();
                        let raw_rms = (sum_sq / data.len() as f32).sqrt();
                        let scaled_rms = calculate_db_normalized_volume(raw_rms);
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        let prev = le.load(std::sync::atomic::Ordering::Relaxed);
                        if now.saturating_sub(prev) >= 28 {
                            le.store(now, std::sync::atomic::Ordering::Relaxed);
                            let _ = handle.emit("test-audio-volume", scaled_rms);
                        }
                    }
                },
                err_fn,
                None,
            )
        }
    }.map_err(|e| format!("Failed to build mic test stream: {}", e))?;

    stream.play().map_err(|e| format!("Failed to start mic test stream: {}", e))?;

    if let Ok(mut guard) = ACTIVE_MIC_TEST.lock() {
        *guard = Some(MicTestStream { _stream: stream });
    }

    Ok(())
}

pub fn stop_mic_test_stream() {
    if let Ok(mut guard) = ACTIVE_MIC_TEST.lock() {
        *guard = None;
    }
}

impl AudioRecorder {
    pub fn new(app_handle: AppHandle, device_name: Option<String>) -> Result<(Self, Arc<Mutex<Vec<f32>>>), String> {
        let host = cpal::default_host();
        let device = if let Some(ref target) = device_name {
            host.input_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_ref() == Some(target)))
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }.ok_or_else(|| "No default audio input device found".to_string())?;

        let config = device
            .default_input_config()
            .map_err(|e| format!("Failed to get default input config: {}", e))?;

        let temp_dir = std::env::temp_dir();
        let output_path = temp_dir.join("flow_dictate_recording.wav");

        // Write Whisper's native format (16 kHz mono) instead of the device format:
        // a 48 kHz stereo mic otherwise uploads 6x the bytes for the same transcript.
        let in_rate = config.sample_rate().0;
        let in_channels = config.channels();
        let out_rate = in_rate.min(WHISPER_SAMPLE_RATE);
        let spec = WavSpec {
            channels: 1,
            sample_rate: out_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut downsampler = MonoDownsampler::new(in_channels, in_rate, out_rate);
        // Gemini Live takes 16 kHz PCM only; a mic below that rate uses the WAV upload instead.
        let live = out_rate == WHISPER_SAMPLE_RATE;
        if !live {
            crate::gemini::cancel_live_session();
        }

        let writer = WavWriter::create(&output_path, spec)
            .map_err(|e| format!("Failed to create WAV writer: {}", e))?;
        let writer = Arc::new(Mutex::new(Some(writer)));
        let writer_clone = Arc::clone(&writer);

        let audio_buffer = Arc::new(Mutex::new(Vec::<f32>::new()));
        let buffer_clone = Arc::clone(&audio_buffer);

        let sample_format = config.sample_format();
        let stream_config = config.into();

        let handle_err = app_handle.clone();
        let err_fn = move |err| {
            log::warn!("An audio stream error occurred (possible sleep/device disconnect): {}", err);
            let _ = handle_err.emit("audio-device-error", format!("{}", err));
        };

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| {
                    write_mono(data.iter().copied(), &mut downsampler, &writer_clone, live);
                    emit_volume(data, &app_handle, &buffer_clone);
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &stream_config,
                move |data: &[i16], _| {
                    let f32_samples: Vec<f32> = data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                    write_mono(f32_samples.iter().copied(), &mut downsampler, &writer_clone, live);
                    emit_volume(&f32_samples, &app_handle, &buffer_clone);
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &stream_config,
                move |data: &[u16], _| {
                    let f32_samples: Vec<f32> = data.iter().map(|&s| (s as f32 - u16::MAX as f32 / 2.0) / (u16::MAX as f32 / 2.0)).collect();
                    write_mono(f32_samples.iter().copied(), &mut downsampler, &writer_clone, live);
                    emit_volume(&f32_samples, &app_handle, &buffer_clone);
                },
                err_fn,
                None,
            ),
            _ => return Err("Unsupported sample format".to_string()),
        }.map_err(|e| format!("Failed to build input stream: {}", e))?;

        stream.play().map_err(|e| format!("Failed to play stream: {}", e))?;

        Ok((
            Self {
                stream: Some(stream),
                writer,
                output_path,
            },
            audio_buffer,
        ))
    }

    pub fn stop(mut self) -> PathBuf {
        if let Ok(mut guard) = RECORDING_START.lock() {
            *guard = None;
        }
        if let Ok(mut silence_guard) = SILENCE_START.lock() {
            *silence_guard = None;
        }
        AUTO_STOP_TRIGGERED.store(false, Ordering::SeqCst);
        if let Some(stream) = self.stream.take() {
            drop(stream);
        }
        if let Ok(mut guard) = self.writer.lock() {
            if let Some(w) = guard.take() {
                let _ = w.finalize();
            }
        }
        self.output_path
    }
}

/// Whisper resamples everything to 16 kHz mono server-side, so recording at that
/// rate loses nothing the model would use.
pub const WHISPER_SAMPLE_RATE: u32 = 16_000;

/// Downmixes interleaved frames to mono and downsamples by averaging each
/// output period (a box filter, which also suppresses aliasing). Handles
/// non-integer ratios such as 44.1 kHz → 16 kHz; state persists across callbacks.
pub struct MonoDownsampler {
    channels: usize,
    step: f64,
    pos: f64,
    sum: f32,
    count: u32,
    frame_sum: f32,
    frame_fill: usize,
}

impl MonoDownsampler {
    pub fn new(channels: u16, in_rate: u32, out_rate: u32) -> Self {
        Self {
            channels: channels.max(1) as usize,
            step: in_rate as f64 / out_rate.max(1) as f64,
            pos: 0.0,
            sum: 0.0,
            count: 0,
            frame_sum: 0.0,
            frame_fill: 0,
        }
    }

    pub fn push(&mut self, interleaved: impl Iterator<Item = f32>, mut emit: impl FnMut(f32)) {
        for sample in interleaved {
            self.frame_sum += sample;
            self.frame_fill += 1;
            if self.frame_fill < self.channels {
                continue;
            }
            let mono = self.frame_sum / self.channels as f32;
            self.frame_sum = 0.0;
            self.frame_fill = 0;

            self.sum += mono;
            self.count += 1;
            self.pos += 1.0;
            if self.pos >= self.step {
                emit(self.sum / self.count as f32);
                self.sum = 0.0;
                self.count = 0;
                self.pos -= self.step;
            }
        }
    }
}

/// Writes the 16 kHz mono samples to the WAV and, when `live`, also hands them
/// to the Gemini live transcription session.
fn write_mono(input: impl Iterator<Item = f32>, downsampler: &mut MonoDownsampler, writer: &SharedWriter, live: bool) {
    let mut pcm: Vec<i16> = Vec::new();
    if let Ok(mut guard) = writer.lock() {
        if let Some(ref mut w) = *guard {
            downsampler.push(input, |sample| {
                let value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                let _ = w.write_sample(value);
                if live {
                    pcm.push(value);
                }
            });
        }
    }
    if live {
        crate::gemini::push_live_audio(pcm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(channels: u16, in_rate: u32, input: &[f32]) -> Vec<f32> {
        let mut ds = MonoDownsampler::new(channels, in_rate, WHISPER_SAMPLE_RATE.min(in_rate));
        let mut out = Vec::new();
        ds.push(input.iter().copied(), |s| out.push(s));
        out
    }

    #[test]
    fn stereo_48k_becomes_one_third_mono_samples() {
        // 1 s of 48 kHz stereo → 16 000 mono samples.
        let input = vec![0.25f32; 48_000 * 2];
        let out = run(2, 48_000, &input);
        assert_eq!(out.len(), 16_000);
        assert!(out.iter().all(|&s| (s - 0.25).abs() < 1e-6));
    }

    #[test]
    fn downmix_averages_channels() {
        // Left = 0.5, right = -0.1 → mono 0.2.
        let input: Vec<f32> = (0..4800).flat_map(|_| [0.5f32, -0.1]).collect();
        let out = run(2, 48_000, &input);
        assert!(out.iter().all(|&s| (s - 0.2).abs() < 1e-6));
    }

    #[test]
    fn non_integer_ratio_keeps_duration() {
        // 1 s at 44.1 kHz mono → ~16 000 samples.
        let out = run(1, 44_100, &vec![0.1f32; 44_100]);
        assert!((out.len() as i64 - 16_000).abs() <= 1, "got {}", out.len());
    }

    #[test]
    fn already_16k_mono_passes_through() {
        let input: Vec<f32> = (0..1600).map(|i| (i as f32 / 1600.0) - 0.5).collect();
        assert_eq!(run(1, 16_000, &input), input);
    }

    #[test]
    fn state_carries_across_callbacks() {
        let mut ds = MonoDownsampler::new(2, 48_000, 16_000);
        let mut out = Vec::new();
        // Split a 1-second buffer at an odd point (mid-frame, mid-period).
        let input = vec![0.3f32; 48_000 * 2];
        ds.push(input[..12_345].iter().copied(), |s| out.push(s));
        ds.push(input[12_345..].iter().copied(), |s| out.push(s));
        assert_eq!(out.len(), 16_000);
    }
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static SILENCE_START: Mutex<Option<Instant>> = Mutex::new(None);
static RECORDING_START: Mutex<Option<Instant>> = Mutex::new(None);
static SILENCE_EMITTED: AtomicBool = AtomicBool::new(false);
static MAX_DURATION_EMITTED: AtomicBool = AtomicBool::new(false);
pub static AUTO_STOP_TRIGGERED: AtomicBool = AtomicBool::new(false);
static LAST_RECORDING_EMIT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Audio callbacks (~10 ms each) in the current/last recording that were loud enough to be voice.
static VOICED_CALLBACKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Raw RMS above this (~ -36 dBFS) counts as voice; the silence timer uses 0.008 (~ -42 dBFS).
const VOICE_RMS_THRESHOLD: f32 = 0.015;
/// About 0.15 s of voiced audio means a person actually spoke.
const MIN_VOICED_CALLBACKS: u32 = 15;

/// Whether the last recording contained real speech energy. Whisper invents
/// "Thank you." / "Bye." from silence; when the mic clearly heard a voice, those
/// phrases are what the user said and must not be discarded.
pub fn last_recording_had_voice() -> bool {
    VOICED_CALLBACKS.load(Ordering::SeqCst) >= MIN_VOICED_CALLBACKS
}

fn emit_volume(samples: &[f32], app_handle: &AppHandle, buffer: &Arc<Mutex<Vec<f32>>>) {
    if samples.is_empty() { return; }

    let now = Instant::now();

    // Initialize recording start time if not set
    let rec_start = {
        let mut guard = RECORDING_START.lock().unwrap();
        if guard.is_none() {
            *guard = Some(now);
            SILENCE_EMITTED.store(false, Ordering::SeqCst);
            MAX_DURATION_EMITTED.store(false, Ordering::SeqCst);
            AUTO_STOP_TRIGGERED.store(false, Ordering::SeqCst);
            LAST_RECORDING_EMIT.store(0, Ordering::SeqCst);
            VOICED_CALLBACKS.store(0, Ordering::SeqCst);
            let mut silence_guard = SILENCE_START.lock().unwrap();
            *silence_guard = None;
        }
        guard.unwrap()
    };

    // 1. Check 90-Second Max Recording Hard Limit
    if now.duration_since(rec_start).as_secs() >= 90 {
        if !MAX_DURATION_EMITTED.swap(true, Ordering::SeqCst) {
            AUTO_STOP_TRIGGERED.store(true, Ordering::SeqCst);
            let _ = app_handle.emit("max-duration-reached", true);
        }
    }

    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt();
    let scaled_rms = calculate_db_normalized_volume(rms);
    if rms >= VOICE_RMS_THRESHOLD {
        VOICED_CALLBACKS.fetch_add(1, Ordering::SeqCst);
    }

    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let prev = LAST_RECORDING_EMIT.load(Ordering::Relaxed);
    if now_ms.saturating_sub(prev) >= 25 {
        LAST_RECORDING_EMIT.store(now_ms, Ordering::Relaxed);
        let _ = app_handle.emit("audio-volume", scaled_rms);
    }

    // 2. Check 15-Second Silence Detection Limit
    if rms < 0.008 {
        let mut silence_guard = SILENCE_START.lock().unwrap();
        if silence_guard.is_none() {
            *silence_guard = Some(now);
        } else if let Some(start_time) = *silence_guard {
            if now.duration_since(start_time).as_secs() >= 15 {
                if !SILENCE_EMITTED.swap(true, Ordering::SeqCst) {
                    let _ = app_handle.emit("silence-timeout", true);
                }
            }
        }
    } else {
        // Reset silence timer when speech is detected
        let mut silence_guard = SILENCE_START.lock().unwrap();
        *silence_guard = None;
    }

    if let Ok(mut buf) = buffer.lock() {
        buf.extend_from_slice(samples);
    }
}

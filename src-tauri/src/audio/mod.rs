pub mod decoder;
pub mod dsp;

use crate::audio::decoder::SymphoniaFileSource;
use crate::audio::dsp::{compute_spectrum, DspSource, SpectrumBuffer};
use crate::models::{EqSettings, PlaybackState, RepeatMode, Track};
use crate::online::resolve_track_to_local_file;
use rand::Rng;
use rodio::{OutputStream, Sink, Source};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

enum AudioCmd {
    LoadResolved {
        path: String,
        duration_ms: u64,
        generation: u64,
    },
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(f32),
}

pub struct AudioEngine {
    cmd_tx: Sender<AudioCmd>,
    state: Arc<Mutex<PlaybackState>>,
    eq_settings: Arc<RwLock<EqSettings>>,
    spectrum: Arc<Mutex<SpectrumBuffer>>,
    cache_dir: PathBuf,
    generation: Arc<AtomicU64>,
    app_handle: AppHandle,
}

impl AudioEngine {
    pub fn new(app_handle: AppHandle, cache_dir: PathBuf) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<AudioCmd>();
        let state = Arc::new(Mutex::new(PlaybackState::default()));
        let eq_settings = Arc::new(RwLock::new(EqSettings::default()));
        let spectrum = Arc::new(Mutex::new(SpectrumBuffer::new(44100)));
        let generation = Arc::new(AtomicU64::new(0));

        let state_worker = Arc::clone(&state);
        let eq_worker = Arc::clone(&eq_settings);
        let spec_worker = Arc::clone(&spectrum);
        let tx_worker = cmd_tx.clone();
        let gen_worker = Arc::clone(&generation);
        let cache_worker = cache_dir.clone();
        let app_worker = app_handle.clone();

        thread::spawn(move || {
            run_audio_thread(
                cmd_rx,
                tx_worker,
                state_worker,
                eq_worker,
                spec_worker,
                gen_worker,
                cache_worker,
                app_worker,
            );
        });

        Self {
            cmd_tx,
            state,
            eq_settings,
            spectrum,
            cache_dir,
            generation,
            app_handle,
        }
    }

    pub fn get_state(&self) -> PlaybackState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn get_eq(&self) -> EqSettings {
        self.eq_settings
            .read()
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    pub fn set_eq(&self, settings: EqSettings) -> EqSettings {
        if let Ok(mut guard) = self.eq_settings.write() {
            *guard = settings.clone();
        }
        settings
    }

    fn dispatch_track_load(&self, track: Track) {
        dispatch_track_load_shared(
            track,
            self.cmd_tx.clone(),
            Arc::clone(&self.generation),
            self.cache_dir.clone(),
            Arc::clone(&self.state),
            self.app_handle.clone(),
        );
    }

    pub fn play_queue(&self, tracks: Vec<Track>, start_index: usize) -> Result<PlaybackState, String> {
        if tracks.is_empty() {
            return Err("Queue is empty".to_string());
        }
        let idx = start_index.min(tracks.len() - 1);
        let track = tracks[idx].clone();
        let backend = if track.source == "online" {
            "online".to_string()
        } else {
            "local".to_string()
        };

        {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            st.queue = tracks;
            st.queue_index = idx;
            st.current_track = Some(track.clone());
            st.duration_ms = track.duration_ms;
            st.position_ms = 0;
            st.is_playing = true;
            st.backend = backend;
        }

        // Stop previous audio immediately while loading/resolving next track
        let _ = self.cmd_tx.send(AudioCmd::Stop);
        self.dispatch_track_load(track);

        Ok(self.get_state())
    }

    pub fn add_to_queue(&self, track: Track) -> Result<PlaybackState, String> {
        let mut st = self.state.lock().map_err(|e| e.to_string())?;
        st.queue.push(track);
        Ok(st.clone())
    }

    pub fn toggle_play_pause(&self) -> Result<PlaybackState, String> {
        let is_playing = {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            if st.current_track.is_none() {
                return Ok(st.clone());
            }
            st.is_playing = !st.is_playing;
            st.is_playing
        };
        let cmd = if is_playing {
            AudioCmd::Resume
        } else {
            AudioCmd::Pause
        };
        self.cmd_tx.send(cmd).map_err(|e| e.to_string())?;
        Ok(self.get_state())
    }

    pub fn pause(&self) -> Result<PlaybackState, String> {
        {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            st.is_playing = false;
        }
        self.cmd_tx.send(AudioCmd::Pause).map_err(|e| e.to_string())?;
        Ok(self.get_state())
    }

    pub fn stop(&self) -> Result<PlaybackState, String> {
        self.generation.fetch_add(1, Ordering::SeqCst);
        {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            st.is_playing = false;
            st.position_ms = 0;
        }
        if let Ok(mut spec) = self.spectrum.lock() {
            spec.clear();
        }
        self.cmd_tx.send(AudioCmd::Stop).map_err(|e| e.to_string())?;
        Ok(self.get_state())
    }

    pub fn seek(&self, position_ms: u64) -> Result<PlaybackState, String> {
        {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            let clamped = if st.duration_ms > 0 {
                position_ms.min(st.duration_ms)
            } else {
                position_ms
            };
            st.position_ms = clamped;
        }
        self.cmd_tx
            .send(AudioCmd::Seek(position_ms))
            .map_err(|e| e.to_string())?;
        Ok(self.get_state())
    }

    pub fn set_volume(&self, volume: f32) -> Result<PlaybackState, String> {
        let vol = volume.clamp(0.0, 1.0);
        let effective = {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            st.volume = vol;
            if vol > 0.0 {
                st.muted = false;
            }
            if st.muted { 0.0 } else { st.volume }
        };
        self.cmd_tx
            .send(AudioCmd::SetVolume(effective))
            .map_err(|e| e.to_string())?;
        Ok(self.get_state())
    }

    pub fn toggle_mute(&self) -> Result<PlaybackState, String> {
        let effective = {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            st.muted = !st.muted;
            if st.muted { 0.0 } else { st.volume }
        };
        self.cmd_tx
            .send(AudioCmd::SetVolume(effective))
            .map_err(|e| e.to_string())?;
        Ok(self.get_state())
    }

    pub fn toggle_shuffle(&self) -> Result<PlaybackState, String> {
        let mut st = self.state.lock().map_err(|e| e.to_string())?;
        st.shuffle = !st.shuffle;
        Ok(st.clone())
    }

    pub fn cycle_repeat(&self) -> Result<PlaybackState, String> {
        let mut st = self.state.lock().map_err(|e| e.to_string())?;
        st.repeat_mode = match st.repeat_mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        Ok(st.clone())
    }

    pub fn next_track(&self) -> Result<PlaybackState, String> {
        let next = {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            if st.queue.is_empty() {
                return Ok(st.clone());
            }
            let next_idx = if st.shuffle && st.queue.len() > 1 {
                let mut rng = rand::thread_rng();
                let mut candidate = rng.gen_range(0..st.queue.len());
                if candidate == st.queue_index {
                    candidate = (candidate + 1) % st.queue.len();
                }
                candidate
            } else if st.queue_index + 1 < st.queue.len() {
                st.queue_index + 1
            } else {
                0
            };
            st.queue_index = next_idx;
            let t = st.queue[next_idx].clone();
            st.current_track = Some(t.clone());
            st.duration_ms = t.duration_ms;
            st.position_ms = 0;
            st.is_playing = true;
            st.backend = if t.source == "online" {
                "online".to_string()
            } else {
                "local".to_string()
            };
            t
        };

        let _ = self.cmd_tx.send(AudioCmd::Stop);
        self.dispatch_track_load(next);
        Ok(self.get_state())
    }

    pub fn prev_track(&self) -> Result<PlaybackState, String> {
        let (should_restart, target) = {
            let mut st = self.state.lock().map_err(|e| e.to_string())?;
            if st.queue.is_empty() {
                return Ok(st.clone());
            }
            if st.position_ms > 3000 {
                st.position_ms = 0;
                (true, st.current_track.clone())
            } else {
                let prev_idx = if st.queue_index > 0 {
                    st.queue_index - 1
                } else {
                    st.queue.len() - 1
                };
                st.queue_index = prev_idx;
                let t = st.queue[prev_idx].clone();
                st.current_track = Some(t.clone());
                st.duration_ms = t.duration_ms;
                st.position_ms = 0;
                st.is_playing = true;
                st.backend = if t.source == "online" {
                    "online".to_string()
                } else {
                    "local".to_string()
                };
                (false, Some(t))
            }
        };

        if should_restart {
            let _ = self.cmd_tx.send(AudioCmd::Seek(0));
        } else if let Some(t) = target {
            let _ = self.cmd_tx.send(AudioCmd::Stop);
            self.dispatch_track_load(t);
        }
        Ok(self.get_state())
    }
}

fn dispatch_track_load_shared(
    track: Track,
    cmd_tx: Sender<AudioCmd>,
    generation: Arc<AtomicU64>,
    cache_dir: PathBuf,
    state: Arc<Mutex<PlaybackState>>,
    app_handle: AppHandle,
) {
    let my_gen = generation.fetch_add(1, Ordering::SeqCst) + 1;

    // Fast path for local files (immediate, no extra thread needed)
    if track.source != "online" {
        if let Some(path) = track.file_path {
            let _ = app_handle.emit("audio:buffering", false);
            let _ = cmd_tx.send(AudioCmd::LoadResolved {
                path,
                duration_ms: track.duration_ms,
                generation: my_gen,
            });
        }
        return;
    }

    // Online stream path: resolve in a background thread so UI & audio worker stay responsive
    let _ = app_handle.emit("audio:buffering", true);
    thread::spawn(move || {
        match resolve_track_to_local_file(&track, &cache_dir) {
            Ok(resolved_path) => {
                if generation.load(Ordering::SeqCst) == my_gen {
                    let _ = app_handle.emit("audio:buffering", false);
                    let _ = cmd_tx.send(AudioCmd::LoadResolved {
                        path: resolved_path,
                        duration_ms: track.duration_ms,
                        generation: my_gen,
                    });
                }
            }
            Err(err) => {
                if generation.load(Ordering::SeqCst) == my_gen {
                    let _ = app_handle.emit("audio:buffering", false);
                    let _ = app_handle.emit("audio:error", err);
                    if let Ok(mut st) = state.lock() {
                        st.is_playing = false;
                    }
                }
            }
        }
    });
}

fn run_audio_thread(
    cmd_rx: Receiver<AudioCmd>,
    cmd_tx: Sender<AudioCmd>,
    state: Arc<Mutex<PlaybackState>>,
    eq_settings: Arc<RwLock<EqSettings>>,
    spectrum: Arc<Mutex<SpectrumBuffer>>,
    generation: Arc<AtomicU64>,
    cache_dir: PathBuf,
    app_handle: AppHandle,
) {
    let stream_res = OutputStream::try_default();
    let (_stream, stream_handle) = match stream_res {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("Rustify audio output init failed: {e}");
            return;
        }
    };

    let mut sink: Option<Sink> = None;
    let mut track_started_at: Option<Instant> = None;
    let mut base_offset_ms: u64 = 0;
    let mut last_state_emit = Instant::now();
    let mut has_loaded_track = false;

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                AudioCmd::LoadResolved {
                    path,
                    duration_ms,
                    generation: req_gen,
                } => {
                    if generation.load(Ordering::SeqCst) != req_gen {
                        continue;
                    }
                    if let Some(old_sink) = sink.take() {
                        old_sink.stop();
                    }
                    if let Ok(mut spec) = spectrum.lock() {
                        spec.clear();
                    }
                    match SymphoniaFileSource::open(&path) {
                        Ok(f32_source) => {
                            let detected_dur = f32_source
                                .total_duration()
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(duration_ms);
                            let dsp_source = DspSource::new(
                                f32_source,
                                Arc::clone(&eq_settings),
                                Arc::clone(&spectrum),
                            );
                            if let Ok(new_sink) = Sink::try_new(&stream_handle) {
                                let vol = state
                                    .lock()
                                    .map(|s| if s.muted { 0.0 } else { s.volume })
                                    .unwrap_or(0.8);
                                new_sink.set_volume(vol);
                                new_sink.append(dsp_source);
                                new_sink.play();
                                sink = Some(new_sink);
                                has_loaded_track = true;
                                base_offset_ms = 0;
                                track_started_at = Some(Instant::now());
                                if let Ok(mut st) = state.lock() {
                                    if detected_dur > 0 {
                                        st.duration_ms = detected_dur;
                                    }
                                    st.position_ms = 0;
                                    st.is_playing = true;
                                }
                            }
                        }
                        Err(e) => {
                            let _ = app_handle.emit("audio:error", format!("Decode error: {e}"));
                            if let Ok(mut st) = state.lock() {
                                st.is_playing = false;
                            }
                        }
                    }
                }
                AudioCmd::Pause => {
                    if let Some(s) = &sink {
                        s.pause();
                    }
                    if let Some(started) = track_started_at.take() {
                        base_offset_ms += started.elapsed().as_millis() as u64;
                    }
                }
                AudioCmd::Resume => {
                    if let Some(s) = &sink {
                        s.play();
                    }
                    if track_started_at.is_none() {
                        track_started_at = Some(Instant::now());
                    }
                }
                AudioCmd::Stop => {
                    if let Some(s) = sink.take() {
                        s.stop();
                    }
                    has_loaded_track = false;
                    track_started_at = None;
                    base_offset_ms = 0;
                }
                AudioCmd::Seek(ms) => {
                    if let Some(s) = &sink {
                        if s.try_seek(Duration::from_millis(ms)).is_ok() {
                            base_offset_ms = ms;
                            if track_started_at.is_some() {
                                track_started_at = Some(Instant::now());
                            }
                        }
                    }
                }
                AudioCmd::SetVolume(vol) => {
                    if let Some(s) = &sink {
                        s.set_volume(vol);
                    }
                }
            }
        }

        let is_playing_now = state.lock().map(|s| s.is_playing).unwrap_or(false);
        if is_playing_now && has_loaded_track {
            let current_pos = base_offset_ms
                + track_started_at
                    .map(|t| t.elapsed().as_millis() as u64)
                    .unwrap_or(0);
            if let Ok(mut st) = state.lock() {
                st.position_ms = if st.duration_ms > 0 {
                    current_pos.min(st.duration_ms)
                } else {
                    current_pos
                };
            }

            if let Ok(spec) = spectrum.lock() {
                let (samples, sr) = spec.snapshot();
                let bars = compute_spectrum(&samples, sr, 32);
                let _ = app_handle.emit("audio:spectrum", bars);
            }

            let finished = sink.as_ref().map(|s| s.empty()).unwrap_or(false);
            if finished {
                has_loaded_track = false;
                let auto_next = {
                    let mut st = state.lock().unwrap();
                    if st.queue.is_empty() {
                        st.is_playing = false;
                        None
                    } else {
                        match st.repeat_mode {
                            RepeatMode::One => st.current_track.clone(),
                            RepeatMode::All => {
                                let next_idx = if st.shuffle && st.queue.len() > 1 {
                                    let mut rng = rand::thread_rng();
                                    let mut c = rng.gen_range(0..st.queue.len());
                                    if c == st.queue_index {
                                        c = (c + 1) % st.queue.len();
                                    }
                                    c
                                } else {
                                    (st.queue_index + 1) % st.queue.len()
                                };
                                st.queue_index = next_idx;
                                let t = st.queue[next_idx].clone();
                                st.current_track = Some(t.clone());
                                st.duration_ms = t.duration_ms;
                                st.position_ms = 0;
                                st.backend = if t.source == "online" {
                                    "online".to_string()
                                } else {
                                    "local".to_string()
                                };
                                Some(t)
                            }
                            RepeatMode::Off => {
                                if st.queue_index + 1 < st.queue.len() {
                                    st.queue_index += 1;
                                    let t = st.queue[st.queue_index].clone();
                                    st.current_track = Some(t.clone());
                                    st.duration_ms = t.duration_ms;
                                    st.position_ms = 0;
                                    st.backend = if t.source == "online" {
                                        "online".to_string()
                                    } else {
                                        "local".to_string()
                                    };
                                    Some(t)
                                } else {
                                    st.is_playing = false;
                                    None
                                }
                            }
                        }
                    }
                };

                if let Some(next_t) = auto_next {
                    dispatch_track_load_shared(
                        next_t,
                        cmd_tx.clone(),
                        Arc::clone(&generation),
                        cache_dir.clone(),
                        Arc::clone(&state),
                        app_handle.clone(),
                    );
                }
            }
        }

        if last_state_emit.elapsed() >= Duration::from_millis(250) {
            if let Ok(st) = state.lock() {
                let _ = app_handle.emit("audio:state", st.clone());
            }
            last_state_emit = Instant::now();
        }

        thread::sleep(Duration::from_millis(33));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_cached_files_and_output_stream() {
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        let cache = PathBuf::from(&appdata).join("com.rustify.desktop").join("stream_cache");
        if let Ok(entries) = std::fs::read_dir(&cache) {
            for ent in entries.flatten() {
                let p = ent.path();
                let mut dec = SymphoniaFileSource::open(&p)
                    .unwrap_or_else(|e| panic!("Failed decoding {:?}: {e}", p));
                let ch = dec.channels();
                let sr = dec.sample_rate();
                let dur = dec.total_duration();
                let mut count = 0;
                for _ in 0..2048 {
                    if dec.next().is_some() {
                        count += 1;
                    }
                }
                assert!(count == 2048, "Expected 2048 decoded samples from {:?}", p);
                println!("OK {:?} -> ch={ch}, sr={sr}, dur={dur:?}", p.file_name().unwrap());
            }
        }
    }
}

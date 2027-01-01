//! The sound playback engine: one transport and one mix for the whole application, shared by the timeline and
//! every view that shows sounds. Clips are read from the scene and mixed as mono-to-stereo at the output device's
//! rate. The transport advances by the samples the device plays, or by the wall clock when no device is open, so
//! the timeline and the sound follow the same clock.
//!
//! WAV samples come from `sound::Wave`: PCM at 8, 16, 24 or 32 bits and 32-bit float, mixed to mono. Linear
//! interpolation resamples a file to the device rate.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::sound::Wave;

/// Frames per device block. Small enough that a stop is heard almost at once and that the timeline stays close to
/// the sample clock, large enough to keep the audio thread cheap.
pub const CHUNK_FRAMES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopMode {
    Continuous,
    Once,
    Oscillate,
}

impl LoopMode {
    pub fn from_name(name: &str) -> LoopMode {
        match name {
            "once" => LoopMode::Once,
            "oscillate" => LoopMode::Oscillate,
            _ => LoopMode::Continuous,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransportSettings {
    pub min: f64,
    pub max: f64,
    pub fps: f64,
    pub loop_mode: LoopMode,
    pub speed: f64,
    pub sound_enabled: bool,
}

impl Default for TransportSettings {
    fn default() -> Self {
        Self { min: 1.0, max: 120.0, fps: 24.0, loop_mode: LoopMode::Continuous, speed: 1.0, sound_enabled: true }
    }
}

/// One sound clip as the mixer plays it: a WAV file, the timeline frame it starts on, and its source range in
/// timeline frames at the clip's frame rate. `source_end` is resolved to the end of the file when the node leaves it
/// at 0 or below `source_start`, as `sound::span` reads it.
#[derive(Clone, Debug)]
pub struct PlayableClip {
    pub name: String,
    pub track: i64,
    pub wave: Arc<Wave>,
    pub fps: f64,
    pub offset: f64,
    pub source_start: f64,
    pub source_end: f64,
    pub mute: bool,
}

impl PlayableClip {
    pub fn new(name: String, track: i64, wave: Arc<Wave>, fps: f64, offset: f64, source_start: f64, source_end: f64, mute: bool) -> Self {
        let fps = if fps.is_finite() && fps > 0.0 { fps } else { 24.0 };
        let total = wave.seconds() * fps;
        let start = source_start.clamp(0.0, total);
        let end = if source_end <= start { total } else { source_end.min(total) };
        Self { name, track, wave, fps, offset, source_start: start, source_end: end, mute }
    }

    pub fn length_frames(&self) -> f64 {
        (self.source_end - self.source_start).max(0.0)
    }

    pub fn end_frame(&self) -> f64 {
        self.offset + self.length_frames()
    }

    /// The mono sample at a timeline frame, or None when the clip is muted or not under that frame.
    pub fn sample_at(&self, timeline_frame: f64) -> Option<f32> {
        if self.mute {
            return None;
        }
        let local = timeline_frame - self.offset;
        let length = self.length_frames();
        if local < 0.0 || length <= 0.0 || local >= length {
            return None;
        }
        let source_frame = self.source_start + local;
        let pos = source_frame * self.wave.rate.max(1) as f64 / self.fps;
        if !pos.is_finite() || pos < 0.0 {
            return None;
        }
        let i0 = pos.floor() as usize;
        let frac = (pos - i0 as f64) as f32;
        let samples = &self.wave.samples;
        let s0 = *samples.get(i0)?;
        let s1 = samples.get(i0 + 1).copied().unwrap_or(s0);
        Some(s0 + (s1 - s0) * frac)
    }
}

/// The sum of every audible clip at a timeline frame, before clamping.
pub fn mix_at(clips: &[PlayableClip], timeline_frame: f64) -> f32 {
    clips.iter().filter_map(|c| c.sample_at(timeline_frame)).sum()
}

/// The timeline's playback clock. Frames are the scene's frames; a device sample moves the frame by
/// `fps * speed / sample_rate` in the playing direction.
#[derive(Clone, Debug)]
pub struct Transport {
    pub sample_rate: u32,
    pub playing: bool,
    pub forward: bool,
    pub frame: f64,
    pub min: f64,
    pub max: f64,
    pub fps: f64,
    pub speed: f64,
    pub loop_mode: LoopMode,
    pub sound_enabled: bool,
}

impl Default for Transport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport {
    pub fn new() -> Self {
        let d = TransportSettings::default();
        Self {
            sample_rate: 48000,
            playing: false,
            forward: true,
            frame: d.min,
            min: d.min,
            max: d.max,
            fps: d.fps,
            speed: d.speed,
            loop_mode: d.loop_mode,
            sound_enabled: d.sound_enabled,
        }
    }

    pub fn apply_settings(&mut self, s: &TransportSettings) {
        let lo = s.min.min(s.max);
        let hi = s.min.max(s.max);
        self.min = lo;
        self.max = hi;
        if s.fps.is_finite() && s.fps > 0.0 {
            self.fps = s.fps;
        }
        self.loop_mode = s.loop_mode;
        self.speed = s.speed;
        self.sound_enabled = s.sound_enabled;
    }

    pub fn seek(&mut self, frame: f64) {
        if frame.is_finite() {
            self.frame = frame;
        }
    }

    pub fn start(&mut self, frame: f64, forward: bool) {
        if frame.is_finite() {
            self.frame = frame;
        }
        self.forward = forward;
        self.playing = true;
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    /// Playback speed in timeline frames per real second. `playbackOptions -playbackSpeed 0` (play every frame)
    /// runs at the nominal frame rate here; the timeline polls this clock.
    fn speed_effective(&self) -> f64 {
        if self.speed > 0.0 && self.speed.is_finite() {
            self.speed
        } else {
            1.0
        }
    }

    pub fn advance_frames(&mut self, delta: f64) {
        if !self.playing || !delta.is_finite() || delta == 0.0 {
            return;
        }
        let len = self.max - self.min;
        let mut f = self.frame + delta;
        match self.loop_mode {
            LoopMode::Once => {
                if f > self.max {
                    f = self.max;
                    self.playing = false;
                } else if f < self.min {
                    f = self.min;
                    self.playing = false;
                }
                self.frame = f;
            }
            LoopMode::Continuous => {
                if len <= 1e-12 {
                    self.frame = self.min;
                    return;
                }
                if f > self.max {
                    let over = f - self.max;
                    f = self.min + over % len;
                } else if f < self.min {
                    let under = self.min - f;
                    let rem = under % len;
                    f = if rem == 0.0 { self.max } else { self.max - rem };
                }
                self.frame = f;
            }
            LoopMode::Oscillate => {
                if len <= 1e-12 {
                    self.frame = self.min;
                    self.playing = false;
                    return;
                }
                let mut dir = delta > 0.0;
                let mut f = f;
                for _ in 0..1000 {
                    if dir {
                        if f <= self.max {
                            break;
                        }
                        f = self.max - (f - self.max);
                        dir = false;
                    } else {
                        if f >= self.min {
                            break;
                        }
                        f = self.min + (self.min - f);
                        dir = true;
                    }
                }
                if f < self.min || f > self.max {
                    let span = len * 2.0;
                    f = self.min + (f - self.min).rem_euclid(span);
                    if f > self.max {
                        f = self.max - (f - self.max);
                        dir = !dir;
                    }
                }
                self.forward = dir;
                self.frame = f;
            }
        }
    }

    pub fn advance_seconds(&mut self, seconds: f64) {
        if !self.playing || !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        let dir = if self.forward { 1.0 } else { -1.0 };
        self.advance_frames(seconds * self.fps * self.speed_effective() * dir);
    }

    /// Render interleaved stereo samples and advance the transport by the same number of device samples. When
    /// stopped or when sound is off, the buffer is silent; stopping leaves the frame where it was.
    pub fn render(&mut self, clips: &[PlayableClip], out: &mut [f32]) {
        out.fill(0.0);
        if !self.playing {
            return;
        }
        let frames = out.len() / 2;
        if frames == 0 {
            return;
        }
        let step = self.fps * self.speed_effective() / self.sample_rate.max(1) as f64;
        for i in 0..frames {
            if !self.playing {
                break;
            }
            let s = if self.sound_enabled {
                let x = mix_at(clips, self.frame);
                if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 }
            } else {
                0.0
            };
            out[i * 2] = s;
            out[i * 2 + 1] = s;
            let dir = if self.forward { 1.0 } else { -1.0 };
            self.advance_frames(step * dir);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The application's one engine

#[derive(Clone, Debug, PartialEq)]
pub enum DeviceState {
    Idle,
    Active(u32),
    Unavailable(String),
}

#[derive(Clone, Debug)]
pub struct TransportSnapshot {
    pub playing: bool,
    pub forward: bool,
    pub frame: f64,
    pub device: DeviceState,
}

struct State {
    transport: Transport,
    clips: Vec<PlayableClip>,
    device: DeviceState,
    /// When no device clock is advancing the transport, the wall clock does, from here.
    last_clock: Option<Instant>,
}

struct Shared {
    state: Mutex<State>,
    cv: Condvar,
}

struct Engine {
    shared: Arc<Shared>,
    started: AtomicBool,
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        Engine {
            shared: Arc::new(Shared {
                state: Mutex::new(State { transport: Transport::new(), clips: Vec::new(), device: DeviceState::Idle, last_clock: None }),
                cv: Condvar::new(),
            }),
            started: AtomicBool::new(false),
        }
    })
}

fn ensure_thread(engine: &'static Engine) {
    if engine.started.swap(true, Ordering::SeqCst) {
        return;
    }
    let shared = engine.shared.clone();
    let _ = std::thread::Builder::new().name("aztek-audio".into()).spawn(move || audio_thread(shared));
}

/// Configure range, frame rate, looping, speed and the sound switch without changing the position.
pub fn configure(settings: &TransportSettings) {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    st.transport.apply_settings(settings);
    drop(st);
    e.shared.cv.notify_all();
}

/// Swap in the scene's current clips; when playing, the change is heard on the next block.
pub fn set_clips(clips: Vec<PlayableClip>) {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    st.clips = clips;
    let playing = st.transport.playing;
    drop(st);
    if playing {
        e.shared.cv.notify_all();
    }
}

/// Set only the playback speed, from the shell's preferences where they differ from `playbackOptions`.
pub fn set_speed(speed: f64) {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    st.transport.speed = speed;
}

/// Start or resume playback at `frame`, in the given direction, with the scene's current clips and settings.
pub fn start(frame: f64, forward: bool, settings: &TransportSettings, clips: Vec<PlayableClip>) {
    let e = engine();
    ensure_thread(e);
    let mut st = e.shared.state.lock().unwrap();
    let was_playing = st.transport.playing;
    st.transport.apply_settings(settings);
    st.clips = clips;
    st.transport.start(frame, forward);
    if !was_playing && matches!(st.device, DeviceState::Unavailable(_)) {
        st.device = DeviceState::Idle;
    }
    st.last_clock = Some(Instant::now());
    drop(st);
    e.shared.cv.notify_all();
}

/// Stop every track together, leaving the transport at its last frame.
pub fn stop() {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    st.transport.stop();
    st.last_clock = None;
    drop(st);
    e.shared.cv.notify_all();
}

/// Stop and return the exact frame playback stopped at, or None when it was already stopped. The clock is
/// advanced to now when no device was driving it, and no audio block can advance it after the frame is taken.
pub fn stop_at() -> Option<f64> {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    if !st.transport.playing {
        st.last_clock = None;
        drop(st);
        e.shared.cv.notify_all();
        return None;
    }
    if !matches!(st.device, DeviceState::Active(_)) {
        let now = Instant::now();
        if let Some(prev) = st.last_clock {
            let dt = now.saturating_duration_since(prev).as_secs_f64();
            st.transport.advance_seconds(dt);
        }
    }
    let frame = st.transport.frame;
    st.transport.stop();
    st.last_clock = None;
    drop(st);
    e.shared.cv.notify_all();
    Some(frame)
}

/// Reposition the transport; while playing, the sound jumps to the same moment.
pub fn seek(frame: f64) {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    st.transport.seek(frame);
    if st.transport.playing && !matches!(st.device, DeviceState::Active(_)) {
        st.last_clock = Some(Instant::now());
    }
    drop(st);
    e.shared.cv.notify_all();
}

/// Read the transport, advancing it by elapsed wall time only when no device is driving it.
pub fn tick() -> TransportSnapshot {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    if st.transport.playing && !matches!(st.device, DeviceState::Active(_)) {
        let now = Instant::now();
        if let Some(prev) = st.last_clock {
            let dt = now.saturating_duration_since(prev).as_secs_f64();
            st.transport.advance_seconds(dt);
        }
        st.last_clock = Some(now);
    } else if !st.transport.playing {
        st.last_clock = None;
    }
    snapshot_locked(&st)
}

pub fn snapshot() -> TransportSnapshot {
    let e = engine();
    let st = e.shared.state.lock().unwrap();
    snapshot_locked(&st)
}

fn snapshot_locked(st: &State) -> TransportSnapshot {
    TransportSnapshot { playing: st.transport.playing, forward: st.transport.forward, frame: st.transport.frame, device: st.device.clone() }
}

pub fn is_playing() -> bool {
    snapshot().playing
}

/// Sets the transport back to a stopped state at `frame`, for a new scene or a test.
pub fn reset(frame: f64, settings: &TransportSettings) {
    let e = engine();
    let mut st = e.shared.state.lock().unwrap();
    st.transport.apply_settings(settings);
    st.transport.stop();
    st.transport.seek(frame);
    st.clips.clear();
    st.last_clock = None;
    drop(st);
    e.shared.cv.notify_all();
}

// ---------------------------------------------------------------------------------------------------------------------
// The output device

trait AudioSink {
    fn sample_rate(&self) -> u32;
    fn write(&mut self, samples: &[i16]) -> Result<(), String>;
    fn stop(&mut self);
    fn resume(&mut self) {}
}

fn open_sink() -> Result<Box<dyn AudioSink>, String> {
    platform::open(48000).or_else(|first| platform::open(44100).map_err(|second| format!("{first}; 44100 Hz: {second}")))
}

fn audio_thread(shared: Arc<Shared>) {
    let mut device: Option<Box<dyn AudioSink>> = None;
    let mut paused = false;
    let mut f32_buf = vec![0.0f32; CHUNK_FRAMES * 2];
    loop {
        enum Action {
            Wait,
            Open,
            Resume,
            Write,
            Pause,
        }
        let action = {
            let mut st = shared.state.lock().unwrap();
            if !st.transport.playing {
                if device.is_some() && !paused {
                    Action::Pause
                } else {
                    let _ = shared.cv.wait_timeout(st, Duration::from_millis(100));
                    Action::Wait
                }
            } else if device.is_none() {
                let wants_audio = st.transport.sound_enabled && st.clips.iter().any(|c| !c.mute);
                if !wants_audio || matches!(st.device, DeviceState::Unavailable(_)) {
                    let _ = shared.cv.wait_timeout(st, Duration::from_millis(10));
                    Action::Wait
                } else {
                    Action::Open
                }
            } else if paused {
                Action::Resume
            } else {
                let State { transport, clips, .. } = &mut *st;
                transport.render(clips, &mut f32_buf);
                Action::Write
            }
        };
        match action {
            Action::Wait => continue,
            Action::Pause => {
                if let Some(d) = device.as_mut() {
                    d.stop();
                }
                paused = true;
            }
            Action::Resume => {
                if let Some(d) = device.as_mut() {
                    d.resume();
                }
                paused = false;
            }
            Action::Open => {
                let opened = open_sink();
                let mut st = shared.state.lock().unwrap();
                match opened {
                    Ok(d) => {
                        if st.transport.playing {
                            st.device = DeviceState::Active(d.sample_rate());
                            st.last_clock = None;
                            device = Some(d);
                            paused = false;
                        }
                    }
                    Err(e) => {
                        st.device = DeviceState::Unavailable(e);
                        st.last_clock = Some(Instant::now());
                    }
                }
            }
            Action::Write => {
                let mut i16_buf = [0i16; CHUNK_FRAMES * 2];
                for (dst, src) in i16_buf.iter_mut().zip(f32_buf.iter()) {
                    *dst = (src.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                }
                if let Some(d) = device.as_mut() {
                    if let Err(e) = d.write(&i16_buf) {
                        let mut st = shared.state.lock().unwrap();
                        st.device = DeviceState::Unavailable(e);
                        st.last_clock = Some(Instant::now());
                        device = None;
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Platform output: ALSA through libasound loaded at run time on Linux, WinMM on Windows, AudioQueue on macOS.

#[cfg(target_os = "linux")]
mod platform {
    use super::AudioSink;
    use std::ffi::{c_char, c_int, c_uint, c_void, CStr};

    struct Alsa {
        _lib: libloading::Library,
        handle: *mut c_void,
        writei: unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> isize,
        prepare: unsafe extern "C" fn(*mut c_void) -> c_int,
        drop_pcm: unsafe extern "C" fn(*mut c_void) -> c_int,
        recover: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
        close: unsafe extern "C" fn(*mut c_void) -> c_int,
        strerror: unsafe extern "C" fn(c_int) -> *const c_char,
        rate: u32,
    }

    unsafe impl Send for Alsa {}

    impl Alsa {
        fn message(&self, err: c_int) -> String {
            unsafe {
                let p = (self.strerror)(err);
                if p.is_null() {
                    format!("ALSA error {err}")
                } else {
                    CStr::from_ptr(p).to_string_lossy().into_owned()
                }
            }
        }
    }

    pub(super) fn open(preferred_rate: u32) -> Result<Box<dyn AudioSink>, String> {
        unsafe {
            let lib = libloading::Library::new("libasound.so.2").map_err(|e| format!("libasound.so.2: {e}"))?;
            let open_fn: unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int =
                *lib.get(b"snd_pcm_open\0").map_err(|e| format!("snd_pcm_open: {e}"))?;
            let set_params: unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int =
                *lib.get(b"snd_pcm_set_params\0").map_err(|e| format!("snd_pcm_set_params: {e}"))?;
            let writei: unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> isize =
                *lib.get(b"snd_pcm_writei\0").map_err(|e| format!("snd_pcm_writei: {e}"))?;
            let prepare: unsafe extern "C" fn(*mut c_void) -> c_int =
                *lib.get(b"snd_pcm_prepare\0").map_err(|e| format!("snd_pcm_prepare: {e}"))?;
            let drop_pcm: unsafe extern "C" fn(*mut c_void) -> c_int =
                *lib.get(b"snd_pcm_drop\0").map_err(|e| format!("snd_pcm_drop: {e}"))?;
            let recover: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int =
                *lib.get(b"snd_pcm_recover\0").map_err(|e| format!("snd_pcm_recover: {e}"))?;
            let close: unsafe extern "C" fn(*mut c_void) -> c_int =
                *lib.get(b"snd_pcm_close\0").map_err(|e| format!("snd_pcm_close: {e}"))?;
            let strerror: unsafe extern "C" fn(c_int) -> *const c_char =
                *lib.get(b"snd_strerror\0").map_err(|e| format!("snd_strerror: {e}"))?;
            let mut handle: *mut c_void = std::ptr::null_mut();
            let name = b"default\0";
            let rc = open_fn(&mut handle, name.as_ptr() as *const c_char, 0, 0);
            if rc < 0 {
                let p = strerror(rc);
                let msg = if p.is_null() { format!("ALSA error {rc}") } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
                return Err(format!("snd_pcm_open: {msg}"));
            }
            // SND_PCM_FORMAT_S16_LE = 2, SND_PCM_ACCESS_RW_INTERLEAVED = 3, stereo, 20 ms latency.
            let rc = set_params(handle, 2, 3, 2, preferred_rate, 0, 20_000);
            if rc < 0 {
                let p = strerror(rc);
                let msg = if p.is_null() { format!("ALSA error {rc}") } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
                close(handle);
                return Err(format!("snd_pcm_set_params: {msg}"));
            }
            Ok(Box::new(Alsa { _lib: lib, handle, writei, prepare, drop_pcm, recover, close, strerror, rate: preferred_rate }))
        }
    }

    impl AudioSink for Alsa {
        fn sample_rate(&self) -> u32 {
            self.rate
        }

        fn write(&mut self, samples: &[i16]) -> Result<(), String> {
            let mut offset = 0usize;
            while offset < samples.len() {
                let frames = (samples.len() - offset) / 2;
                let n = unsafe { (self.writei)(self.handle, samples[offset..].as_ptr() as *const c_void, frames) };
                if n < 0 {
                    let rc = unsafe { (self.recover)(self.handle, n as c_int, 0) };
                    if rc < 0 {
                        return Err(self.message(rc));
                    }
                    continue;
                }
                if n == 0 {
                    return Err("ALSA write returned 0 frames".into());
                }
                offset += n as usize * 2;
            }
            Ok(())
        }

        fn stop(&mut self) {
            unsafe {
                (self.drop_pcm)(self.handle);
                (self.prepare)(self.handle);
            }
        }
    }

    impl Drop for Alsa {
        fn drop(&mut self) {
            unsafe {
                (self.close)(self.handle);
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::AudioSink;
    use std::ffi::c_void;
    use std::time::Duration;

    type HANDLE = *mut c_void;
    type MMRESULT = u32;

    const WAVE_MAPPER: u32 = u32::MAX;
    const CALLBACK_NULL: u32 = 0;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WHDR_DONE: u32 = 1;

    #[repr(C)]
    struct WaveFormatEx {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        data: *mut u8,
        buffer_length: u32,
        bytes_recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(handle: *mut HANDLE, device: u32, format: *const WaveFormatEx, callback: usize, instance: usize, flags: u32) -> MMRESULT;
        fn waveOutPrepareHeader(handle: HANDLE, header: *mut WaveHdr, size: u32) -> MMRESULT;
        fn waveOutUnprepareHeader(handle: HANDLE, header: *mut WaveHdr, size: u32) -> MMRESULT;
        fn waveOutWrite(handle: HANDLE, header: *mut WaveHdr, size: u32) -> MMRESULT;
        fn waveOutReset(handle: HANDLE) -> MMRESULT;
        fn waveOutClose(handle: HANDLE) -> MMRESULT;
    }

    struct WinSink {
        handle: HANDLE,
        rate: u32,
    }

    unsafe impl Send for WinSink {}

    pub(super) fn open(preferred_rate: u32) -> Result<Box<dyn AudioSink>, String> {
        let format = WaveFormatEx {
            format_tag: WAVE_FORMAT_PCM,
            channels: 2,
            samples_per_sec: preferred_rate,
            avg_bytes_per_sec: preferred_rate * 4,
            block_align: 4,
            bits_per_sample: 16,
            cb_size: 0,
        };
        let mut handle: HANDLE = std::ptr::null_mut();
        let rc = unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if rc != 0 {
            return Err(format!("waveOutOpen failed: {rc}"));
        }
        Ok(Box::new(WinSink { handle, rate: preferred_rate }))
    }

    impl AudioSink for WinSink {
        fn sample_rate(&self) -> u32 {
            self.rate
        }

        fn write(&mut self, samples: &[i16]) -> Result<(), String> {
            let mut bytes: Vec<u8> = Vec::with_capacity(samples.len() * 2);
            for s in samples {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            let mut header = WaveHdr {
                data: bytes.as_mut_ptr(),
                buffer_length: bytes.len() as u32,
                bytes_recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: std::ptr::null_mut(),
                reserved: 0,
            };
            let size = std::mem::size_of::<WaveHdr>() as u32;
            unsafe {
                let rc = waveOutPrepareHeader(self.handle, &mut header, size);
                if rc != 0 {
                    return Err(format!("waveOutPrepareHeader failed: {rc}"));
                }
                let rc = waveOutWrite(self.handle, &mut header, size);
                if rc != 0 {
                    waveOutUnprepareHeader(self.handle, &mut header, size);
                    return Err(format!("waveOutWrite failed: {rc}"));
                }
                while header.flags & WHDR_DONE == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
                waveOutUnprepareHeader(self.handle, &mut header, size);
            }
            Ok(())
        }

        fn stop(&mut self) {
            unsafe {
                waveOutReset(self.handle);
            }
        }
    }

    impl Drop for WinSink {
        fn drop(&mut self) {
            unsafe {
                waveOutReset(self.handle);
                waveOutClose(self.handle);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{AudioSink, CHUNK_FRAMES};
    use std::ffi::c_void;
    use std::sync::{Arc, Condvar, Mutex};

    type OSStatus = i32;
    type AudioQueueRef = *mut c_void;
    type AudioQueueBufferRef = *mut AudioQueueBuffer;

    #[repr(C)]
    struct AudioStreamBasicDescription {
        sample_rate: f64,
        format_id: u32,
        format_flags: u32,
        bytes_per_packet: u32,
        frames_per_packet: u32,
        bytes_per_frame: u32,
        channels_per_frame: u32,
        bits_per_channel: u32,
        reserved: u32,
    }

    #[repr(C)]
    struct AudioQueueBuffer {
        audio_data_bytes_capacity: u32,
        audio_data: *mut c_void,
        audio_data_bytes_size: u32,
        user_data: *mut c_void,
        packet_description_capacity: u32,
        packet_descriptions: *mut c_void,
        packet_description_count: u32,
    }

    #[link(name = "AudioToolbox", kind = "framework")]
    extern "C" {
        fn AudioQueueNewOutput(
            format: *const AudioStreamBasicDescription,
            callback: Option<unsafe extern "C" fn(*mut c_void, AudioQueueRef, AudioQueueBufferRef)>,
            user_data: *mut c_void,
            run_loop: *const c_void,
            run_loop_mode: *const c_void,
            flags: u32,
            queue: *mut AudioQueueRef,
        ) -> OSStatus;
        fn AudioQueueAllocateBuffer(queue: AudioQueueRef, byte_size: u32, buffer: *mut AudioQueueBufferRef) -> OSStatus;
        fn AudioQueueEnqueueBuffer(queue: AudioQueueRef, buffer: AudioQueueBufferRef, num_packet_descs: u32, descs: *const c_void) -> OSStatus;
        fn AudioQueueStart(queue: AudioQueueRef, start_time: *const c_void) -> OSStatus;
        fn AudioQueueStop(queue: AudioQueueRef, immediate: u8) -> OSStatus;
        fn AudioQueueDispose(queue: AudioQueueRef, immediate: u8) -> OSStatus;
    }

    struct Callback {
        in_flight: Mutex<bool>,
        cv: Condvar,
    }

    unsafe extern "C" fn callback(user: *mut c_void, _queue: AudioQueueRef, _buffer: AudioQueueBufferRef) {
        if user.is_null() {
            return;
        }
        let state = &*(user as *const Callback);
        let mut in_flight = state.in_flight.lock().unwrap();
        *in_flight = false;
        state.cv.notify_all();
    }

    struct MacSink {
        queue: AudioQueueRef,
        buffer: AudioQueueBufferRef,
        callback: Arc<Callback>,
        rate: u32,
    }

    unsafe impl Send for MacSink {}

    pub(super) fn open(preferred_rate: u32) -> Result<Box<dyn AudioSink>, String> {
        // kAudioFormatLinearPCM = 'lpcm', kLinearPCMFormatFlagIsSignedInteger | kLinearPCMFormatFlagIsPacked.
        let format = AudioStreamBasicDescription {
            sample_rate: preferred_rate as f64,
            format_id: 0x6c70_636d,
            format_flags: 0x0c,
            bytes_per_packet: 4,
            frames_per_packet: 1,
            bytes_per_frame: 4,
            channels_per_frame: 2,
            bits_per_channel: 16,
            reserved: 0,
        };
        let callback = Arc::new(Callback { in_flight: Mutex::new(false), cv: Condvar::new() });
        let mut queue: AudioQueueRef = std::ptr::null_mut();
        let rc = unsafe {
            AudioQueueNewOutput(
                &format,
                Some(callback),
                Arc::as_ptr(&callback) as *mut c_void,
                std::ptr::null(),
                std::ptr::null(),
                0,
                &mut queue,
            )
        };
        if rc != 0 || queue.is_null() {
            return Err(format!("AudioQueueNewOutput failed: {rc}"));
        }
        let mut buffer: AudioQueueBufferRef = std::ptr::null_mut();
        let rc = unsafe { AudioQueueAllocateBuffer(queue, (CHUNK_FRAMES * 4) as u32, &mut buffer) };
        if rc != 0 || buffer.is_null() {
            unsafe {
                AudioQueueDispose(queue, 1);
            }
            return Err(format!("AudioQueueAllocateBuffer failed: {rc}"));
        }
        let rc = unsafe { AudioQueueStart(queue, std::ptr::null()) };
        if rc != 0 {
            unsafe {
                AudioQueueDispose(queue, 1);
            }
            return Err(format!("AudioQueueStart failed: {rc}"));
        }
        Ok(Box::new(MacSink { queue, buffer, callback, rate: preferred_rate }))
    }

    impl AudioSink for MacSink {
        fn sample_rate(&self) -> u32 {
            self.rate
        }

        fn write(&mut self, samples: &[i16]) -> Result<(), String> {
            let mut bytes: Vec<u8> = Vec::with_capacity(samples.len() * 2);
            for s in samples {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            let max = (CHUNK_FRAMES * 4) as usize;
            let n = bytes.len().min(max);
            {
                let mut in_flight = self.callback.in_flight.lock().unwrap();
                while *in_flight {
                    in_flight = self.callback.cv.wait(in_flight).unwrap();
                }
                unsafe {
                    let b = &mut *self.buffer;
                    if b.audio_data.is_null() {
                        return Err("AudioQueue buffer has no storage".into());
                    }
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), b.audio_data as *mut u8, n);
                    b.audio_data_bytes_size = n as u32;
                    *in_flight = true;
                }
            }
            let rc = unsafe { AudioQueueEnqueueBuffer(self.queue, self.buffer, 0, std::ptr::null()) };
            if rc != 0 {
                let mut in_flight = self.callback.in_flight.lock().unwrap();
                *in_flight = false;
                return Err(format!("AudioQueueEnqueueBuffer failed: {rc}"));
            }
            let mut in_flight = self.callback.in_flight.lock().unwrap();
            while *in_flight {
                in_flight = self.callback.cv.wait(in_flight).unwrap();
            }
            Ok(())
        }

        fn stop(&mut self) {
            {
                let mut in_flight = self.callback.in_flight.lock().unwrap();
                *in_flight = false;
            }
            unsafe {
                AudioQueueStop(self.queue, 1);
            }
            self.callback.cv.notify_all();
        }

        fn resume(&mut self) {
            unsafe {
                AudioQueueStart(self.queue, std::ptr::null());
            }
        }
    }

    impl Drop for MacSink {
        fn drop(&mut self) {
            unsafe {
                AudioQueueStop(self.queue, 1);
                AudioQueueDispose(self.queue, 1);
            }
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod platform {
    use super::AudioSink;
    pub(super) fn open(_preferred_rate: u32) -> Result<Box<dyn AudioSink>, String> {
        Err("audio output is not supported on this platform".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(rate: u32, samples: Vec<f32>) -> Arc<Wave> {
        Arc::new(Wave { rate, channels: 1, samples })
    }

    #[test]
    fn clips_read_the_right_source_sample_mid_sound() {
        let w = wave(8000, (0..64).map(|i| i as f32 / 64.0).collect());
        let clip = PlayableClip::new("tone".into(), 1, w, 8000.0, 10.0, 4.0, 12.0, false);
        assert_eq!(clip.sample_at(10.0), Some(4.0 / 64.0));
        assert_eq!(clip.sample_at(13.0), Some(7.0 / 64.0));
        assert_eq!(clip.sample_at(9.0), None);
        assert_eq!(clip.sample_at(18.0), None);
    }

    #[test]
    fn render_mixes_tracks_and_wraps() {
        let a = wave(8000, vec![0.25; 4000]);
        let b = wave(8000, vec![0.5; 4000]);
        let clips = vec![
            PlayableClip::new("a".into(), 0, a, 8000.0, 0.0, 0.0, 0.0, false),
            PlayableClip::new("b".into(), 1, b, 8000.0, 0.0, 0.0, 0.0, false),
        ];
        let mut t = Transport::new();
        t.sample_rate = 8000;
        t.apply_settings(&TransportSettings { min: 0.0, max: 2.0, fps: 8000.0, loop_mode: LoopMode::Continuous, speed: 1.0, sound_enabled: true });
        t.start(0.0, true);
        let mut out = vec![0.0f32; 12];
        t.render(&clips, &mut out);
        assert!(out.iter().all(|x| (*x - 0.75).abs() < 1e-6), "{out:?}");
        assert_eq!(t.frame, 2.0, "six steps of one frame from zero wrap over the two-frame range");
    }
}

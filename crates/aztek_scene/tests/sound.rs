//! Sound: an audio node from a WAV file on the timeline, its length and end, the waveform the time slider shows, the
//! multi-track Soundtrack, retiming, scene files, the shared mixer and the playback clock.

use std::sync::{Arc, Mutex};

use aztek_scene::audio::{self, LoopMode, PlayableClip, Transport, TransportSettings};
use aztek_scene::sound::{self, Wave};
use aztek_scene::Session;
use serde_json::{json, Value};

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn reset_time(s: &mut Session) {
    run(s, "currentUnit", json!({"time": "film", "updateAnimation": false}));
}

/// One second of a 300 Hz tone at 8 kHz, 16-bit mono.
fn wav() -> String {
    let rate = 8000u32;
    let samples: Vec<i16> = (0..rate).map(|i| ((i as f64 * 300.0 * std::f64::consts::TAU / rate as f64).sin() * 16000.0) as i16).collect();
    write_wav(rate, &samples)
}

fn write_wav(rate: u32, samples: &[i16]) -> String {
    let data: Vec<u8> = samples.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut b = b"RIFF".to_vec();
    b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), rate.to_le_bytes().to_vec(), (rate * 2).to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
        b.extend(v);
    }
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    b.extend(data);
    let p = std::env::temp_dir().join(format!("sound_{}_{}.wav", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::write(&p, b).unwrap();
    p.to_string_lossy().replace('\\', "/")
}

/// A WAV whose samples are the given values in -1..1.
fn constant_wav(rate: u32, value: f32, frames: usize) -> String {
    write_wav(rate, &vec![(value * 32767.0) as i16; frames])
}

fn ramp_wav(rate: u32, frames: usize) -> String {
    let samples: Vec<i16> = (0..frames).map(|i| ((i as f32 / 1000.0) * 32767.0) as i16).collect();
    write_wav(rate, &samples)
}

#[test]
fn a_wav_on_the_timeline() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Session::new();
    reset_time(&mut s);
    let f = wav();
    let n = run(&mut s, "sound", json!({"file": f, "offset": 10.0, "name": "tone"}));
    assert_eq!(n, json!("tone"));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["length"]})), json!(24.0));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["endTime"]})), json!(34.0));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["track"]})), json!(0));
    run(&mut s, "timeControl", json!({"sound": "tone", "displaySound": true}));
    assert_eq!(run(&mut s, "timeControl", json!({"query": true, "queried": ["sound"]})), json!("tone"));
    let p = run(&mut s, "aztekSoundPeaks", json!({"start": 0.0, "end": 40.0, "count": 40}));
    let p: Vec<(f64, f64)> = p.as_array().unwrap().iter().map(|x| (x[0].as_f64().unwrap(), x[1].as_f64().unwrap())).collect();
    assert_eq!(p.len(), 40);
    assert!(p[..10].iter().all(|x| *x == (0.0, 0.0)));
    assert!(p[11..33].iter().all(|x| x.0 < -0.4 && x.1 > 0.4), "{:?}", &p[11..14]);
    assert!(p[35..].iter().all(|x| *x == (0.0, 0.0)));
    // Half of it, from the file's middle.
    run(&mut s, "sound", json!({"args": ["tone"], "edit": true, "sourceStart": 12.0}));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["length"]})), json!(12.0));
    let path = std::env::temp_dir().join(format!("sound_{}.ma", std::process::id())).to_string_lossy().to_string();
    run(&mut s, "file", json!({"args": [path.clone()], "save": true}));
    let mut t = Session::new();
    run(&mut t, "file", json!({"args": [path], "open": true, "force": true}));
    assert_eq!(run(&mut t, "sound", json!({"args": ["tone"], "query": true, "queried": ["file"]})), json!(f));
    assert_eq!(run(&mut t, "sound", json!({"args": ["tone"], "query": true, "queried": ["endTime"]})), json!(22.0));
    assert!(s.run("sound", json!({"file": "/no/such.wav"})).is_err());
}

#[test]
fn soundtrack_has_multiple_tracks_with_several_clips_each() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Session::new();
    reset_time(&mut s);
    let f = wav();
    run(&mut s, "sound", json!({"file": f, "offset": 10.0, "track": 0, "name": "lead"}));
    run(&mut s, "sound", json!({"file": f, "offset": 12.0, "track": 1, "sourceStart": 12.0, "sourceEnd": 24.0, "name": "step"}));
    run(&mut s, "sound", json!({"file": f, "offset": 20.0, "track": 1, "name": "step2"}));
    run(&mut s, "sound", json!({"file": f, "offset": 30.0, "track": 2, "mute": true, "name": "hum"}));
    assert_eq!(run(&mut s, "sound", json!({"args": ["step"], "query": true, "queried": ["track"]})), json!(1));
    assert_eq!(run(&mut s, "sound", json!({"args": ["hum"], "query": true, "queried": ["mute"]})), json!(true));

    let flat = sound::trax(&s.graph);
    let list = flat.as_array().unwrap();
    assert_eq!(list.len(), 4);
    let track_of = |name: &str| list.iter().find(|v| v["name"] == name).unwrap()["track"].as_i64().unwrap();
    assert_eq!(track_of("lead"), 0);
    assert_eq!(track_of("step"), 1);
    assert_eq!(track_of("step2"), 1);
    assert_eq!(track_of("hum"), 2);

    let tracks = sound::tracks(&s.graph);
    let tracks = tracks.as_array().unwrap();
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[0]["index"], json!(0));
    assert_eq!(tracks[1]["sounds"].as_array().unwrap().len(), 2);
    assert_eq!(tracks[1]["sounds"][0]["name"], json!("step"));
    assert_eq!(tracks[1]["sounds"][1]["name"], json!("step2"));
    assert_eq!(tracks[2]["sounds"].as_array().unwrap().len(), 1);

    // Everything on the soundtrack schedules; mute is carried and the source range is resolved.
    let clips = sound::playable_clips(&s.graph);
    assert_eq!(clips.len(), 4);
    let clip = |name: &str| clips.iter().find(|c| c.name == name).unwrap();
    assert_eq!(clip("lead").track, 0);
    assert_eq!(clip("step").track, 1);
    assert_eq!((clip("step").source_start, clip("step").source_end), (12.0, 24.0));
    assert!((clip("step").end_frame() - 24.0).abs() < 1e-9);
    assert!(clip("hum").mute);
    assert!(!clip("lead").mute);

    // Moving a clip changes its offset and track, and its length stays its source range.
    run(&mut s, "sound", json!({"args": ["step"], "edit": true, "offset": 5.0, "track": 2}));
    assert_eq!(run(&mut s, "sound", json!({"args": ["step"], "query": true, "queried": ["offset"]})), json!(5.0));
    assert_eq!(run(&mut s, "sound", json!({"args": ["step"], "query": true, "queried": ["track"]})), json!(2));
    assert_eq!(run(&mut s, "sound", json!({"args": ["step"], "query": true, "queried": ["length"]})), json!(12.0));
    assert_eq!(run(&mut s, "sound", json!({"args": ["step"], "query": true, "queried": ["endTime"]})), json!(17.0));
    // A negative track is clamped to the first.
    run(&mut s, "sound", json!({"args": ["step2"], "edit": true, "track": -4}));
    assert_eq!(run(&mut s, "sound", json!({"args": ["step2"], "query": true, "queried": ["track"]})), json!(0));

    // Tracks, mute, offsets and source ranges survive a scene save and open.
    let path = std::env::temp_dir().join(format!("sound_tracks_{}.ma", std::process::id())).to_string_lossy().to_string();
    run(&mut s, "file", json!({"args": [path.clone()], "save": true}));
    let mut t = Session::new();
    run(&mut t, "file", json!({"args": [path], "open": true, "force": true}));
    assert_eq!(run(&mut t, "sound", json!({"args": ["lead"], "query": true, "queried": ["track"]})), json!(0));
    assert_eq!(run(&mut t, "sound", json!({"args": ["step"], "query": true, "queried": ["track"]})), json!(2));
    assert_eq!(run(&mut t, "sound", json!({"args": ["step"], "query": true, "queried": ["offset"]})), json!(5.0));
    assert_eq!(run(&mut t, "sound", json!({"args": ["step"], "query": true, "queried": ["sourceStart"]})), json!(12.0));
    assert_eq!(run(&mut t, "sound", json!({"args": ["hum"], "query": true, "queried": ["mute"]})), json!(true));
    assert_eq!(run(&mut t, "sound", json!({"args": ["step2"], "query": true, "queried": ["track"]})), json!(0));
}

#[test]
fn retiming_keeps_sound_at_the_same_seconds() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Session::new();
    reset_time(&mut s);
    let f = wav();
    run(&mut s, "sound", json!({"file": f, "offset": 10.0, "sourceStart": 12.0, "sourceEnd": 24.0, "name": "tone"}));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["length"]})), json!(12.0));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["endTime"]})), json!(22.0));

    // 24 to 25 fps with animation updating: every sound frame scales so 10..22 frames at 24 fps stays the same time.
    run(&mut s, "currentUnit", json!({"time": "pal"}));
    let offset = run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["offset"]})).as_f64().unwrap();
    let ss = run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["sourceStart"]})).as_f64().unwrap();
    let se = run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["sourceEnd"]})).as_f64().unwrap();
    let length = run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["length"]})).as_f64().unwrap();
    let end = run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["endTime"]})).as_f64().unwrap();
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(offset, 10.0 * 25.0 / 24.0), "{offset}");
    assert!(close(ss, 12.0 * 25.0 / 24.0), "{ss}");
    assert!(close(se, 25.0), "{se}");
    assert!(close(length, 12.5), "{length}");
    assert!(close(end, 22.0 * 25.0 / 24.0), "{end}");
    // In seconds, the offset and source range did not move.
    assert!(close(offset / 25.0, 10.0 / 24.0));
    assert!(close(end / 25.0, 22.0 / 24.0));
    assert!(close(ss / 25.0, 12.0 / 24.0));
    assert!(close(se / 25.0, 1.0));
    let t = sound::trax(&s.graph);
    assert!(close(t[0]["start"].as_f64().unwrap(), offset));
    assert!(close(t[0]["end"].as_f64().unwrap(), end));
    run(&mut s, "currentUnit", json!({"time": "film"}));
    assert_eq!(run(&mut s, "sound", json!({"args": ["tone"], "query": true, "queried": ["offset"]})), json!(10.0));
    reset_time(&mut s);
}

#[test]
fn mixer_plays_every_track_with_mute_and_source_range() {
    // 8000 frames a second at 8000 fps makes one timeline frame one sample, so the expected output is exact.
    let rate = 8000u32;
    let ramp = ramp_wav(rate, 400);
    let flat = constant_wav(rate, 0.25, 1000);
    let half = constant_wav(rate, 0.5, 30);
    let mut s = Session::new();
    reset_time(&mut s);
    run(&mut s, "playbackOptions", json!({"framesPerSecond": 8000.0}));
    run(&mut s, "sound", json!({"file": flat, "offset": 0.0, "track": 0, "name": "bed"}));
    run(&mut s, "sound", json!({"file": ramp, "offset": 100.0, "sourceStart": 100.0, "sourceEnd": 104.0, "track": 1, "name": "step"}));
    run(&mut s, "sound", json!({"file": half, "offset": 100.0, "sourceStart": 0.0, "sourceEnd": 4.0, "track": 1, "name": "layer"}));
    run(&mut s, "sound", json!({"file": half, "offset": 100.0, "sourceStart": 100.0, "sourceEnd": 104.0, "track": 2, "mute": true, "name": "silent"}));
    let clips = sound::playable_clips(&s.graph);
    assert_eq!(clips.len(), 4);
    let ramp_wave = Arc::new(Wave { rate, channels: 1, samples: (0..400).map(|i| (i as f32 / 1000.0) * 32767.0 / 32768.0).collect() });
    let expect_ramp = |i: usize| ramp_wave.samples[i];
    let expect = |frame: f64, with_b: bool, with_c: bool| {
        let mut v = 0.25f32;
        if with_b {
            v += expect_ramp(frame as usize);
        }
        if with_c {
            v += 0.5;
        }
        v
    };

    let mut t = Transport::new();
    t.sample_rate = rate;
    t.apply_settings(&TransportSettings { min: 0.0, max: 1000.0, fps: 8000.0, loop_mode: LoopMode::Continuous, speed: 1.0, sound_enabled: true });
    t.seek(100.0);
    t.start(100.0, true);
    let mut out = vec![0.0f32; 10];
    t.render(&clips, &mut out);
    for i in 0..4 {
        let frame = 100.0 + i as f64;
        let want = expect(frame, true, true);
        assert!((out[i * 2] - want).abs() < 1e-4, "frame {frame}: {} vs {want}", out[i * 2]);
        assert_eq!(out[i * 2], out[i * 2 + 1], "mono to both channels");
    }
    assert!((out[8] - 0.25).abs() < 1e-4, "after the source range only the bed plays");
    assert!((out[9] - 0.25).abs() < 1e-4, "and the muted track stays silent");

    // Starting in the middle of a sound starts at the matching source sample.
    let mut mid = Transport::new();
    mid.sample_rate = rate;
    mid.apply_settings(&TransportSettings { min: 0.0, max: 1000.0, fps: 8000.0, loop_mode: LoopMode::Continuous, speed: 1.0, sound_enabled: true });
    mid.start(102.0, true);
    let mut o = vec![0.0f32; 2];
    mid.render(&clips, &mut o);
    let want = expect(102.0, true, true);
    assert!((o[0] - want).abs() < 1e-4, "{} vs {want}", o[0]);

    // Playback range looping keeps the transport and the sound on the same frames.
    let loop_wave = Arc::new(Wave { rate, channels: 1, samples: (0..100).map(|i| i as f32 / 1000.0).collect() });
    let loop_clips = vec![PlayableClip::new("ramp".into(), 0, loop_wave.clone(), 8000.0, 0.0, 0.0, 100.0, false)];
    let mut looped = Transport::new();
    looped.sample_rate = rate;
    looped.apply_settings(&TransportSettings { min: 10.0, max: 14.0, fps: 8000.0, loop_mode: LoopMode::Continuous, speed: 1.0, sound_enabled: true });
    looped.start(12.0, true);
    let mut frames = vec![0.0f32; 12];
    looped.render(&loop_clips, &mut frames);
    // Frames 12, 13, 14, then back through the range: 11, 12, 13.
    for (i, frame) in [12.0, 13.0, 14.0, 11.0, 12.0, 13.0].iter().enumerate() {
        let want = loop_wave.samples[*frame as usize];
        assert!((frames[i * 2] - want).abs() < 1e-4, "loop sample {i} at frame {frame}: {} vs {want}", frames[i * 2]);
    }

    // Seeking repositions the sound, and stopping silences every track at once without moving the frame.
    looped.start(12.0, true);
    looped.seek(13.0);
    let mut seek = vec![0.0f32; 2];
    looped.render(&loop_clips, &mut seek);
    assert!((seek[0] - loop_wave.samples[13]).abs() < 1e-4);
    let before = looped.frame;
    looped.stop();
    let mut stopped = vec![1.0f32; 12];
    looped.render(&loop_clips, &mut stopped);
    assert!(stopped.iter().all(|x| *x == 0.0));
    assert_eq!(looped.frame, before);
    reset_time(&mut s);
    run(&mut s, "playbackOptions", json!({"framesPerSecond": 24.0}));
}

#[test]
fn oscillator_reverses_at_the_range() {
    let mut t = Transport::new();
    t.sample_rate = 8000;
    t.apply_settings(&TransportSettings { min: 10.0, max: 14.0, fps: 8000.0, loop_mode: LoopMode::Oscillate, speed: 1.0, sound_enabled: true });
    t.start(13.0, true);
    t.advance_frames(2.0);
    assert!(!t.forward, "direction flips after the end");
    assert_eq!(t.frame, 13.0, "overshoot reflects at the end");
    t.advance_frames(-2.0);
    assert!(!t.forward);
    assert_eq!(t.frame, 11.0);
    t.advance_frames(-2.0);
    assert_eq!(t.frame, 11.0, "the lower bound was crossed while going back");
    assert!(t.forward);
}

#[test]
fn play_clock_follows_seek_pause_and_stop() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Session::new();
    reset_time(&mut s);
    sound::engine_reset(1.0);
    run(&mut s, "playbackOptions", json!({"minTime": 1.0, "maxTime": 10000.0, "loop": "continuous", "playbackSpeed": 1.0}));
    run(&mut s, "currentTime", json!({"args": [100.0]}));
    run(&mut s, "play", json!({"state": true, "forward": true}));
    assert_eq!(run(&mut s, "play", json!({"query": true, "queried": ["state"]})), json!(true));
    std::thread::sleep(std::time::Duration::from_millis(70));
    let c = run(&mut s, "aztekAudioClock", json!({}));
    let frame = c["frame"].as_f64().unwrap();
    assert!(frame > 100.1 && frame < 1000.0, "the clock advances while playing: {frame}");
    let graph = run(&mut s, "currentTime", json!({"query": true}));
    assert!((graph.as_f64().unwrap() - frame).abs() < 0.01, "the scene follows the audio clock");

    // A seek while playing moves both the clock and the next sound sample.
    run(&mut s, "currentTime", json!({"args": [500.0]}));
    let c = run(&mut s, "aztekAudioClock", json!({}));
    let frame = c["frame"].as_f64().unwrap();
    assert!(frame >= 500.0 && frame < 600.0, "sought to {frame}");

    // Pausing keeps the frame, does not drift while paused, and resumes from there.
    run(&mut s, "play", json!({"state": false, "forward": true}));
    assert_eq!(run(&mut s, "play", json!({"query": true, "queried": ["state"]})), json!(false));
    let paused = run(&mut s, "currentTime", json!({"query": true})).as_f64().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let c = run(&mut s, "aztekAudioClock", json!({}));
    assert!((c["frame"].as_f64().unwrap() - paused).abs() < 1e-9, "stopped clock stays put");
    run(&mut s, "play", json!({"state": true, "forward": true}));
    let c = run(&mut s, "aztekAudioClock", json!({}));
    assert!((c["frame"].as_f64().unwrap() - paused).abs() < 2.0, "resumes from the paused frame");
    std::thread::sleep(std::time::Duration::from_millis(50));
    let after = run(&mut s, "aztekAudioClock", json!({}))["frame"].as_f64().unwrap();
    assert!(after > paused + 0.05, "resumed playback advances from where it stopped: {after} vs {paused}");
    run(&mut s, "play", json!({"state": false, "forward": true}));
    sound::engine_reset(1.0);
}

// Keep the public mixer API referenced from the integration test.
#[test]
fn transport_renders_pure_clips() {
    let wave = Arc::new(Wave { rate: 8000, channels: 1, samples: vec![0.25; 100] });
    let clips = vec![PlayableClip::new("a".into(), 0, wave, 8000.0, 0.0, 0.0, 0.0, false)];
    assert_eq!(audio::mix_at(&clips, 0.0), 0.25);
}

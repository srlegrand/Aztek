//! Movies as file textures: a movie's frames as PNGs in the temporary folder, made a run at a time as they are asked
//! for, so everything that reads a picture reads them. H.264 in an MP4 or QuickTime file is decoded here; anything else
//! goes through ffmpeg when it is on the PATH.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use openh264::formats::YUVSource;

/// The extensions read as movies. Not MPEG streams (.mpg): they have no index, and ffmpeg's seek in one gives other frames
/// than those asked for.
pub const EXTENSIONS: &[&str] = &["mp4", "mov", "m4v", "avi", "mkv", "webm", "wmv"];

/// Frames written at once: a play forward waits once per run rather than at every frame.
const RUN: i64 = 24;

pub fn is_movie(path: &str) -> bool {
    Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The most frames read of a movie, over 40 hours at 24 a second: a broken file can claim any number.
const MOST: u64 = 4_000_000;

/// How long frames nobody asked for stay in the temporary folder.
const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

/// A program on the PATH, by name; Windows' .exe is tried too. An entry of the PATH that is empty or relative is left
/// out: it would find a program lying in the folder Aztek happens to run in.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).filter(|dir| dir.is_absolute()).find_map(|dir| [dir.join(name), dir.join(format!("{name}.exe"))].into_iter().find(|p| p.is_file()))
}

/// Why movies last failed, by file, and when: not tried again at every redraw.
static FAILED: Mutex<Option<HashMap<PathBuf, (Instant, String)>>> = Mutex::new(None);

/// Why a movie's frame could not be read, for a warning.
pub fn failure(movie: &Path) -> Option<String> {
    FAILED.lock().unwrap().as_ref()?.get(movie).map(|x| x.1.clone())
}

/// The picture of a movie's frame, 1 the first. Before it the first stands, past the end the last.
pub fn frame(movie: &Path, number: i64) -> Option<PathBuf> {
    // One at a time: a view and a render may ask for the same run.
    static BUSY: Mutex<()> = Mutex::new(());
    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    if FAILED.lock().unwrap().as_ref().and_then(|f| f.get(movie)).is_some_and(|x| x.0.elapsed() < Duration::from_secs(10)) {
        return None;
    }
    let made = folder(movie).and_then(|dir| frame_in(movie, &dir, number.max(1), find_program("ffmpeg").as_deref()));
    let mut failed = FAILED.lock().unwrap();
    let failed = failed.get_or_insert_with(HashMap::new);
    match made {
        Ok(p) => {
            failed.remove(movie);
            Some(p)
        }
        Err(e) => {
            failed.insert(movie.to_path_buf(), (Instant::now(), e));
            None
        }
    }
}

/// Where a movie's frames go: another folder once the file is saved over.
fn folder(movie: &Path) -> Result<PathBuf, String> {
    use std::hash::{Hash, Hasher};
    let meta = std::fs::metadata(movie).map_err(|e| e.to_string())?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    movie.hash(&mut h);
    meta.len().hash(&mut h);
    meta.modified().ok().hash(&mut h);
    let stem: String = movie.file_stem().and_then(|x| x.to_str()).unwrap_or("movie").chars().take(60).collect();
    let all = std::env::temp_dir().join("aztek-movies");
    static CLEARED: std::sync::Once = std::sync::Once::new();
    CLEARED.call_once(|| clear_old(&all, KEPT));
    let dir = all.join(format!("{stem}_{:016x}", h.finish()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Removes the movies' folders no frame was written to for `kept`.
fn clear_old(all: &Path, kept: Duration) {
    for entry in std::fs::read_dir(all).into_iter().flatten().flatten() {
        // Of the entry itself: a link to a folder is not one.
        let old = entry.metadata().is_ok_and(|m| m.is_dir() && m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|e| e > kept)));
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn picture(dir: &Path, number: i64) -> PathBuf {
    dir.join(format!("frame.{number:06}.png"))
}

fn frame_in(movie: &Path, dir: &Path, number: i64, ffmpeg: Option<&Path>) -> Result<PathBuf, String> {
    // How many frames there are, known once an end was met.
    let count_file = dir.join("count");
    let count = std::fs::read_to_string(&count_file).ok().and_then(|s| s.trim().parse::<i64>().ok());
    let number = count.map_or(number, |n| number.min(n));
    if picture(dir, number).is_file() {
        return Ok(picture(dir, number));
    }
    // A broken file fails as one: what reads it is not all ours.
    let decoded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decode(movie, dir, number)));
    let count = match decoded.unwrap_or_else(|_| Err("it is damaged".into())) {
        Ok(n) => n,
        Err(why) => match ffmpeg {
            Some(program) => run_ffmpeg(program, movie, dir, number)?,
            None => return Err(format!("{why}; ffmpeg on the PATH reads other movies than H.264 in .mp4 and .mov")),
        },
    };
    if let Some(n) = count {
        let _ = std::fs::write(&count_file, n.to_string());
    }
    let number = count.map_or(number, |n| number.min(n));
    Some(picture(dir, number)).filter(|p| p.is_file()).ok_or_else(|| format!("no frame {number} could be read"))
}

/// Written beside and renamed, so a file with a frame's name is whole.
fn keep(dir: &Path, number: i64, rgb: &[u8], w: usize, h: usize) -> Result<(), String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let part = dir.join(format!("part.{}.{number}", std::process::id()));
    let file = std::io::BufWriter::new(std::fs::File::create(&part).map_err(|e| e.to_string())?);
    PngEncoder::new_with_quality(file, CompressionType::Fast, FilterType::Sub).write_image(rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    std::fs::rename(&part, picture(dir, number)).map_err(|e| e.to_string())
}

/// When each sample shows, by the runs of (samples, duration) in the movie's table, and the time they end at. `stored` is
/// how many samples the movie holds.
fn sample_times(runs: impl Iterator<Item = (u32, u32)> + Clone, stored: u32) -> Result<(Vec<i64>, i64), String> {
    let claimed: u64 = runs.clone().map(|r| r.0 as u64).sum();
    if claimed > MOST.min(stored as u64) {
        return Err(format!("it is damaged: it times {claimed} frames and holds {stored}"));
    }
    let (mut shown, mut at) = (Vec::with_capacity(claimed as usize), 0i64);
    for (samples, duration) in runs {
        for _ in 0..samples {
            shown.push(at);
            at += duration as i64;
        }
    }
    Ok((shown, at))
}

/// The run from a frame on, decoded from the key frame before it. Gives the movie's length in frames.
fn decode(movie: &Path, dir: &Path, number: i64) -> Result<Option<i64>, String> {
    let file = std::fs::File::open(movie).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    let mut reader = mp4::Mp4Reader::read_header(std::io::BufReader::new(file), size).map_err(|e| format!("not a movie this reads itself ({e})"))?;
    let track = reader.moov.traks.iter().find(|t| t.mdia.minf.stbl.stsd.avc1.is_some()).ok_or("no H.264 video in it")?;
    let id = track.tkhd.track_id;
    let table = &track.mdia.minf.stbl;
    let avc = &table.stsd.avc1.as_ref().unwrap().avcc;
    let prefix = avc.length_size_minus_one as usize % 4 + 1;
    let mut head = Vec::new();
    for n in avc.sequence_parameter_sets.iter().chain(&avc.picture_parameter_sets) {
        head.extend([0, 0, 0, 1]);
        head.extend(&n.bytes);
    }
    // When each sample shows, in the order they are decoded.
    let (mut shown, at) = sample_times(table.stts.entries.iter().map(|e| (e.sample_count, e.sample_delta)), table.stsz.sample_count)?;
    // Each is read into memory whole, at the size the table gives.
    let largest = table.stsz.sample_sizes.iter().copied().max().unwrap_or(0).max(table.stsz.sample_size);
    if largest as u64 > size {
        return Err("it is damaged: a frame is larger than the file".into());
    }
    if let Some(c) = &table.ctts {
        let late = c.entries.iter().flat_map(|e| std::iter::repeat_n(e.sample_offset as i64, e.sample_count as usize));
        for (s, l) in shown.iter_mut().zip(late) {
            *s += l;
        }
    }
    let first = *shown.iter().min().ok_or("no frames in it")?;
    shown.iter_mut().for_each(|s| *s -= first);
    // A frame dropped where nothing moved leaves the one before standing, so frames go by time.
    let step = table.stts.entries.iter().filter(|e| e.sample_delta > 0).map(|e| e.sample_delta as i64).min().unwrap_or(1);
    let count = (at / step).max(1);
    let from = number.min(count);
    let mut order = shown.clone();
    order.sort_unstable();
    let shown_at = |n: i64| order[order.partition_point(|&t| t <= (n - 1) * step).max(1) - 1];
    // Frame numbers by the sample each shows.
    let mut want: HashMap<i64, Vec<i64>> = HashMap::new();
    for n in from..(from + RUN).min(count + 1) {
        want.entry(shown_at(n)).or_default().push(n);
    }
    let earliest = shown.iter().position(|t| *t == shown_at(from)).unwrap_or(0);
    let start = match &table.stss {
        Some(s) => s.entries.iter().map(|&k| k.max(1) as usize - 1).filter(|&k| k <= earliest).max().unwrap_or(0),
        None => earliest,
    };
    // Pictures come out in the order they show.
    let mut next = shown[start..].to_vec();
    next.sort_unstable();
    let mut next = next.into_iter();

    // Nothing is given out of turn: each picture leaves as the decoder's reordering lets it.
    let mut decoder = openh264::decoder::Decoder::with_api_config(openh264::OpenH264API::from_source(), openh264::decoder::DecoderConfig::new().flush_after_decode(openh264::decoder::Flush::NoFlush)).map_err(|e| e.to_string())?;
    let mut take = |yuv: &openh264::decoder::DecodedYUV| -> Result<(), String> {
        if let Some(numbers) = next.next().and_then(|t| want.remove(&t)) {
            let (w, h, rgb) = to_rgb(yuv);
            for n in numbers {
                keep(dir, n, &rgb, w, h)?;
            }
        }
        Ok(())
    };
    let mut packet = head;
    for k in start..shown.len() {
        let sample = reader.read_sample(id, k as u32 + 1).map_err(|e| e.to_string())?.ok_or("a frame is missing in it")?;
        let mut b = &sample.bytes[..];
        while b.len() > prefix {
            let len = b[..prefix].iter().fold(0usize, |a, &x| a << 8 | x as usize);
            let Some(unit) = b.get(prefix..prefix + len) else { break };
            packet.extend([0, 0, 0, 1]);
            packet.extend(unit);
            b = &b[prefix + len..];
        }
        if let Some(yuv) = decoder.decode(&packet).map_err(|e| format!("its H.264 could not be decoded ({e})"))? {
            take(&yuv)?;
        }
        packet.clear();
        if (from..(from + RUN).min(count + 1)).all(|n| picture(dir, n).is_file()) {
            return Ok(Some(count));
        }
    }
    for yuv in decoder.flush_remaining().map_err(|e| e.to_string())? {
        take(&yuv)?;
    }
    Ok(Some(count))
}

/// Limited range YUV as video carries it: Rec.709 from 720 lines up, Rec.601 below, as players take it.
fn to_rgb(yuv: &openh264::decoder::DecodedYUV) -> (usize, usize, Vec<u8>) {
    let (w, h) = yuv.dimensions();
    let (sy, su, sv) = yuv.strides();
    let (y, u, v) = (yuv.y(), yuv.u(), yuv.v());
    let (kr, kb) = if h >= 720 { (0.2126f32, 0.0722) } else { (0.299, 0.114) };
    let kg = 1.0 - kr - kb;
    let mut rgb = Vec::with_capacity(w * h * 3);
    for j in 0..h {
        for i in 0..w {
            let l = (y[j * sy + i] as f32 - 16.0) * 255.0 / 219.0;
            let cb = (u[j / 2 * su + i / 2] as f32 - 128.0) * 255.0 / 224.0;
            let cr = (v[j / 2 * sv + i / 2] as f32 - 128.0) * 255.0 / 224.0;
            let r = l + 2.0 * (1.0 - kr) * cr;
            let b = l + 2.0 * (1.0 - kb) * cb;
            let g = (l - kr * r - kb * b) / kg;
            rgb.extend([r, g, b].map(|c| (c + 0.5).clamp(0.0, 255.0) as u8));
        }
    }
    (w, h, rgb)
}

/// ffmpeg's arguments for reading a movie: that file and no other kind of source. Some formats are lists of addresses,
/// which it would open whatever the file is called.
fn input(movie: &Path) -> Vec<std::ffi::OsString> {
    let mut file = std::ffi::OsString::from("file:");
    file.push(movie);
    vec!["-protocol_whitelist".into(), "file".into(), "-i".into(), file]
}

fn quiet(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(std::process::Stdio::null());
    // No console window of its own.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

/// The frame rate in what ffmpeg says of a file, whose rounded broadcast rates stand for the exact ones.
fn rate_of(said: &str) -> Option<f64> {
    let line = said.lines().find(|l| l.contains("Video:"))?;
    let fps: f64 = line.split(',').find_map(|p| p.trim().strip_suffix(" fps"))?.trim().parse().ok()?;
    let exact = [24.0, 30.0, 60.0, 120.0].map(|n: f64| n * 1000.0 / 1001.0);
    Some(exact.into_iter().find(|e| (e - fps).abs() < 0.006).unwrap_or(fps)).filter(|f| *f > 0.0)
}

/// The run from a frame on by ffmpeg. Gives the movie's length when the run met its end.
fn run_ffmpeg(program: &Path, movie: &Path, dir: &Path, number: i64) -> Result<Option<i64>, String> {
    let movie = &std::path::absolute(movie).map_err(|e| e.to_string())?;
    let said = quiet(program).arg("-hide_banner").args(input(movie)).output().map_err(|e| format!("could not run ffmpeg: {e}"))?;
    let rate = rate_of(&String::from_utf8_lossy(&said.stderr)).ok_or("ffmpeg finds no video in it")?;
    let out = dir.join(format!("run.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let run = |seek: &[String], count: &[String]| -> Result<Vec<PathBuf>, String> {
        let mut c = quiet(program);
        // Run in the folder: a % in its name would be read as part of the pattern.
        c.current_dir(&out).args(["-v", "error", "-y"]).args(seek).args(input(movie)).args(["-map", "0:v:0", "-an", "-r", &rate.to_string()]).args(count).args(["-pix_fmt", "rgb24", "-compression_level", "1", "-start_number", "0", "%06d.png"]);
        let done = c.output().map_err(|e| format!("could not run ffmpeg: {e}"))?;
        let mut made: Vec<PathBuf> = std::fs::read_dir(&out).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
        made.sort();
        if made.is_empty() && !done.status.success() {
            return Err(format!("ffmpeg: {}", String::from_utf8_lossy(&done.stderr).lines().last().unwrap_or("failed").trim()));
        }
        Ok(made)
    };
    // Half a frame early, so rounding never skips the one asked for.
    let seek = if number > 1 { vec!["-ss".to_string(), format!("{:.6}", (number as f64 - 1.5) / rate)] } else { Vec::new() };
    let mut made = run(&seek, &["-frames:v".into(), RUN.to_string()])?;
    let (mut first, mut count) = (number, None);
    if (made.len() as i64) < RUN {
        // It met the end, and the movie is read through to count its frames. Unless the run holds just those from the one
        // asked for to the last, the seek landed elsewhere or past the end: the one frame is then read from the start.
        let counted = quiet(program).arg("-hide_banner").args(input(movie)).args(["-map", "0:v:0", "-r", &rate.to_string(), "-f", "null", "-"]).output().map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&counted.stderr).replace('\r', "\n");
        count = text.lines().rev().find_map(|l| l.trim().strip_prefix("frame=")?.split_whitespace().next()?.parse::<i64>().ok());
        if count.is_none_or(|n| made.is_empty() || number + made.len() as i64 - 1 != n) {
            for p in &made {
                std::fs::remove_file(p).map_err(|e| e.to_string())?;
            }
            first = count.unwrap_or(number).clamp(1, number);
            made = run(&[], &["-frames:v".into(), first.to_string(), "-update".into(), "1".into()])?;
        }
    }
    for (k, p) in made.iter().enumerate() {
        std::fs::rename(p, picture(dir, first + k as i64)).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_dir_all(&out);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_as_ffmpeg_says_them() {
        let said = |r: &str| format!("  Duration: 00:00:05.00\n  Stream #0:0(und): Video: h264 (High), yuv420p(progressive), 640x360, 20 kb/s, {r} fps, 24 tbr (default)\n");
        assert_eq!(rate_of(&said("24")), Some(24.0));
        assert_eq!(rate_of(&said("12.5")), Some(12.5));
        assert!((rate_of(&said("23.98")).unwrap() - 24000.0 / 1001.0).abs() < 1e-9);
        assert!((rate_of(&said("29.97")).unwrap() - 30000.0 / 1001.0).abs() < 1e-9);
        assert_eq!(rate_of("Stream #0:0: Audio: aac"), None);
    }

    #[test]
    fn a_broken_table_is_refused() {
        assert_eq!(sample_times([(2, 10), (1, 5)].into_iter(), 3), Ok((vec![0, 10, 20], 25)));
        // More frames than are stored, and more than any movie has.
        assert!(sample_times([(u32::MAX, 1)].into_iter(), 3).is_err());
        assert!(sample_times([(u32::MAX, 1); 1000].into_iter(), u32::MAX).is_err());
    }

    #[test]
    fn a_file_that_is_no_movie_says_so() {
        let dir = std::env::temp_dir().join(format!("aztek_no_movie_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (k, bytes) in [&b""[..], b"#EXTM3U\nhttp://127.0.0.1:9/a.ts\n", b"\0\0\0\x08moov", &[0xff; 4096]].into_iter().enumerate() {
            let movie = dir.join(format!("m{k}.mp4"));
            std::fs::write(&movie, bytes).unwrap();
            assert!(frame_in(&movie, &dir, 1, None).is_err(), "{k}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ffmpeg_reads_files_only() {
        let args = input(Path::new("/m/a.avi"));
        assert_eq!(args, ["-protocol_whitelist", "file", "-i", "file:/m/a.avi"]);
    }

    #[test]
    fn old_frames_are_cleared() {
        let all = std::env::temp_dir().join(format!("aztek_old_movies_{}", std::process::id()));
        std::fs::create_dir_all(all.join("a")).unwrap();
        std::fs::write(all.join("a/frame.000001.png"), b"x").unwrap();
        std::fs::write(all.join("not_a_folder"), b"x").unwrap();
        clear_old(&all, KEPT);
        assert!(all.join("a/frame.000001.png").is_file());
        std::thread::sleep(Duration::from_millis(30));
        clear_old(&all, Duration::ZERO);
        assert!(!all.join("a").exists() && all.join("not_a_folder").is_file());
        let _ = std::fs::remove_dir_all(&all);
    }

    /// Movies named in AZTEK_TEST_MOVIES (separated by ;), each of 120 frames of an even grey that brightens by 1.5 a
    /// frame from 16: frames come back right, in any order. Nothing to check without the variable.
    #[test]
    fn frames_of_given_movies() {
        let Ok(list) = std::env::var("AZTEK_TEST_MOVIES") else { return };
        for movie in list.split(';') {
            let movie = Path::new(movie);
            let dir = std::env::temp_dir().join(format!("aztek_movie_test_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            for (ask, is) in [(1, 1), (60, 60), (61, 61), (7, 7), (500, 120), (119, 119), (120, 120), (100, 100)] {
                let p = frame_in(movie, &dir, ask, find_program("ffmpeg").as_deref()).unwrap_or_else(|e| panic!("{}: {e}", movie.display()));
                let grey = image::open(&p).unwrap().to_rgb8().get_pixel(100, 100).0[0] as f64;
                let want = (16.0 + (is - 1) as f64 * 1.5 - 16.0) * 255.0 / 219.0;
                assert!((grey - want).abs() < 3.0, "{}: frame {ask} is {grey}, not {want}", movie.display());
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

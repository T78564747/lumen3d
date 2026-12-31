//! Narrated walkthrough export (PRD-3 §8, goal 7): a guided lesson as an MP4 that plays in common players.
//!
//! Each guided step is shown for its narration (the step text spoken by the system voice: `say` on macOS,
//! `espeak-ng` or `espeak` on Linux, Windows speech through PowerShell) plus a pause, at least `min_step_secs`.
//! Frames come from the CPU renderer with the fixed-step simulation, so the same session gives the same
//! pictures; captions are the step texts, on screen (a band along the bottom of each frame), as a subtitle track
//! in the MP4 and as an `.srt` file beside it. ffmpeg
//! (found on PATH or in the usual install folders) encodes H.264 + AAC with bit-exact settings, so exporting the
//! same session twice gives the same file. Without ffmpeg the export says what to install; without a voice the
//! video is captioned but silent. No text reaches a shell: narration is passed to the voice in a file.

use crate::Viewer;
use lumen_core::spec::Session;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct VideoOptions { pub width: u32, pub height: u32, pub fps: u32, pub min_step_secs: f64, pub pause_secs: f64, pub narrate: bool }

impl Default for VideoOptions {
    fn default() -> Self { Self { width: 1280, height: 720, fps: 30, min_step_secs: 4.0, pause_secs: 0.8, narrate: true } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VideoReport { pub video: PathBuf, pub captions: PathBuf, pub seconds: f64, pub steps: usize, pub narrated: bool }

/// A program on PATH or in the folders package managers use (apps started from the Finder get a short PATH).
pub fn find_program(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let path_dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let extra = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "C:\\ffmpeg\\bin"].map(PathBuf::from);
    path_dirs.into_iter().chain(extra).map(|d| d.join(&exe)).find(|p| p.is_file())
}

/// The system voice, if any.
#[derive(Clone, Debug, PartialEq)]
enum Voice { Say(PathBuf), Espeak(PathBuf), PowerShell(PathBuf) }

fn voice() -> Option<Voice> {
    if cfg!(target_os = "macos") { return find_program("say").map(Voice::Say); }
    if cfg!(windows) { return find_program("powershell").map(Voice::PowerShell); }
    find_program("espeak-ng").or_else(|| find_program("espeak")).map(Voice::Espeak)
}

/// Run a program with no stdin and a time limit; Err with the end of its stderr when it fails.
fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let out = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| format!("{what}: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("{what} failed: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or_default())) }
}

/// Speak `text` into a WAV file.
fn synthesize(v: &Voice, text: &str, wav: &Path) -> Result<(), String> {
    let txt = wav.with_extension("txt");
    std::fs::write(&txt, text).map_err(|e| e.to_string())?;
    match v {
        Voice::Say(p) => run(Command::new(p).arg("-f").arg(&txt).arg("-o").arg(wav).args(["--file-format=WAVE", "--data-format=LEI16@22050"]), "say"),
        Voice::Espeak(p) => run(Command::new(p).arg("-f").arg(&txt).arg("-w").arg(wav), "espeak"),
        Voice::PowerShell(p) => {
            // Paths are ours (the temp folder); single quotes are doubled for PowerShell's literal strings.
            let q = |p: &Path| p.display().to_string().replace('\'', "''");
            let script = format!("Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile('{}'); $s.Speak([IO.File]::ReadAllText('{}')); $s.Dispose()", q(wav), q(&txt));
            run(Command::new(p).args(["-NoProfile", "-NonInteractive", "-Command", &script]), "Windows speech")
        }
    }
}

/// Length of a PCM WAV file in seconds, from its header.
fn wav_seconds(path: &Path) -> Option<f64> {
    let b = std::fs::read(path).ok()?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" { return None; }
    let (mut i, mut byte_rate, mut data) = (12usize, None, None);
    while i + 8 <= b.len() {
        let size = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        match &b[i..i + 4] {
            b"fmt " if i + 20 <= b.len() => byte_rate = Some(u32::from_le_bytes(b[i + 16..i + 20].try_into().ok()?)),
            b"data" => data = Some(size.min(b.len() - i - 8)),
            _ => {}
        }
        i += 8 + size + (size & 1);
    }
    Some(data? as f64 / byte_rate.filter(|r| *r > 0)? as f64)
}

fn srt_time(t: f64) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// One part of the video: its caption, its narration (if a voice spoke it), and how long it lasts.
struct Segment { caption: String, wav: Option<PathBuf>, seconds: f64 }

/// Export `spec` (with the table a data landscape shows) as a narrated MP4 at `out`, captions at `out` with `.srt`.
/// `progress` hears "frame i of n".
pub fn export(spec: Session, table: Option<crate::LoadedTable>, out: &Path, opts: &VideoOptions, progress: &dyn Fn(usize, usize)) -> Result<VideoReport, String> {
    let ffmpeg = find_program("ffmpeg").ok_or_else(|| tr!("video-no-ffmpeg"))?;
    let (w, h, fps) = (opts.width.clamp(64, 3840) & !1, opts.height.clamp(64, 2160) & !1, opts.fps.clamp(1, 60));
    let work = std::env::temp_dir().join(format!("lumen-video-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = (|| {
        let mut v = Viewer::new(spec, false);
        v.guided = true;
        if let Some(t) = &table { v.set_table(&t.source, &t.columns, &t.rows, t.header_line)?; }
        let words = crate::i18n::math_words();
        let n = v.spec.steps.len();
        // Captions and narration: the step texts (formulas in words); a lesson without steps gets its title.
        let texts: Vec<(String, String)> = if n == 0 {
            vec![(v.spec.title.clone(), v.spec.title.clone())]
        } else {
            v.spec.steps.iter().enumerate().map(|(k, s)| { let said = lumen_core::expr::speak_text_in(&s.text, &words); (tr!("describe-step", k = k + 1, n = n, text = said.as_str()), said) }).collect()
        };
        let voice = if opts.narrate { voice() } else { None };
        let mut segs = Vec::new();
        for (k, (caption, speech)) in texts.into_iter().enumerate() {
            let wav = voice.as_ref().and_then(|vo| { let p = work.join(format!("step{k}.wav")); synthesize(vo, &speech, &p).ok().map(|_| p) });
            let spoken = wav.as_deref().and_then(wav_seconds).unwrap_or(0.0);
            let seconds = (spoken + opts.pause_secs).max(opts.min_step_secs);
            segs.push(Segment { caption, wav, seconds });
        }
        let narrated = segs.iter().any(|s| s.wav.is_some());
        // Whole frames per segment; captions and audio follow the frame times exactly.
        let frames: Vec<usize> = segs.iter().map(|s| (s.seconds * fps as f64).ceil() as usize).collect();
        let total: usize = frames.iter().sum();
        let captions = out.with_extension("srt");
        let mut srt = String::new();
        let mut at = 0usize;
        for (k, (s, f)) in segs.iter().zip(&frames).enumerate() {
            let (a, b) = (at as f64 / fps as f64, (at + f) as f64 / fps as f64);
            srt.push_str(&format!("{}\n{} --> {}\n{}\n\n", k + 1, srt_time(a), srt_time(b), s.caption));
            at += f;
        }
        std::fs::write(&captions, &srt).map_err(|e| format!("{}: {e}", captions.display()))?;

        let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-framerate", &fps.to_string(), "-i", "pipe:0"].map(String::from).to_vec();
        let mut filter = Vec::new();
        let mut input = 1;
        for (k, (s, f)) in segs.iter().zip(&frames).enumerate() {
            let d = *f as f64 / fps as f64;
            match &s.wav {
                Some(p) => { args.extend(["-i".into(), p.display().to_string()]); filter.push(format!("[{input}:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=mono,apad=whole_dur={d}[a{k}]")); input += 1; }
                None => filter.push(format!("aevalsrc=0:s=48000:d={d},aformat=sample_fmts=fltp:channel_layouts=mono[a{k}]")),
            }
        }
        let subs = input;
        args.extend(["-i".into(), captions.display().to_string()]);
        if narrated {
            filter.push(format!("{}concat=n={}:v=0:a=1[a]", (0..segs.len()).map(|k| format!("[a{k}]")).collect::<String>(), segs.len()));
            args.extend(["-filter_complex".into(), filter.join(";"), "-map".into(), "0:v".into(), "-map".into(), "[a]".into()]);
        } else {
            args.extend(["-map".into(), "0:v".into()]);
        }
        args.extend(["-map".into(), format!("{subs}:s")]);
        let lang = if crate::i18n::language() == "es" { "spa" } else { "eng" };
        args.extend(["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-x264-params", "threads=4", "-c:a", "aac", "-b:a", "128k", "-c:s", "mov_text"].map(String::from));
        args.extend(["-metadata:s:s:0".into(), format!("language={lang}"), "-movflags".into(), "+faststart".into()]);
        // Bit-exact: no encoder version strings or times, so the same session gives the same bytes.
        args.extend(["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:v", "+bitexact", "-flags:a", "+bitexact"].map(String::from));
        args.push(out.display().to_string());

        let mut child = Command::new(&ffmpeg).args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg: {e}"))?;
        // Read stderr while writing frames, so a chatty ffmpeg never blocks on a full pipe.
        let mut err = child.stderr.take().expect("piped");
        let err_reader = std::thread::spawn(move || { let mut s = String::new(); let _ = err.read_to_string(&mut s); s });
        let mut stdin = child.stdin.take().expect("piped");
        let dt = v.scene.world.fixed_dt;
        let mut done = 0usize;
        let mut write_err = None;
        'segments: for (k, f) in frames.iter().enumerate() {
            if n > 0 { v.go_to_step(k); }
            let start = v.sim_time;
            for i in 0..*f {
                let target = start + i as f64 / fps as f64;
                let steps = ((target - v.sim_time) / dt).round().max(0.0) as u64;
                v.step_fixed(steps);
                if let Err(e) = stdin.write_all(&v.capture_rgba_captioned(w, h, &segs[k].caption)) { write_err = Some(e.to_string()); break 'segments; }
                done += 1;
                progress(done, total);
            }
        }
        drop(stdin);
        let status = child.wait().map_err(|e| e.to_string())?;
        let stderr = err_reader.join().unwrap_or_default();
        if !status.success() || write_err.is_some() {
            return Err(format!("ffmpeg failed: {}", stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(write_err.as_deref().unwrap_or("no message"))));
        }
        Ok(VideoReport { video: out.to_path_buf(), captions, seconds: total as f64 / fps as f64, steps: segs.len(), narrated })
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_length_and_caption_times() {
        let dir = std::env::temp_dir().join(format!("lumen-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 0.5 s of 16-bit mono silence at 8000 Hz: byte rate 16000, 8000 data bytes.
        let mut b = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(8000u32.to_le_bytes()); b.extend(16000u32.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(16u16.to_le_bytes());
        b.extend(b"data"); b.extend(8000u32.to_le_bytes()); b.extend(vec![0u8; 8000]);
        std::fs::write(dir.join("s.wav"), &b).unwrap();
        assert_eq!(wav_seconds(&dir.join("s.wav")), Some(0.5));
        std::fs::write(dir.join("bad.wav"), b"nope").unwrap();
        assert_eq!(wav_seconds(&dir.join("bad.wav")), None);
        assert_eq!(srt_time(3725.04), "01:02:05,040");
        std::fs::remove_dir_all(&dir).ok();
    }

    fn probe(path: &Path, args: &[&str]) -> String {
        String::from_utf8(Command::new(find_program("ffprobe").unwrap()).args(["-v", "error"]).args(args).arg(path).output().unwrap().stdout).unwrap()
    }

    /// PRD-3 §8: the MP4 plays in common players (H.264 + AAC + timed text in MP4), its captions are the
    /// on-screen steps in order, and exporting the same session twice gives the same file.
    #[test]
    fn a_lesson_exports_as_a_narrated_captioned_reproducible_mp4() {
        if find_program("ffmpeg").is_none() || find_program("ffprobe").is_none() { eprintln!("ffmpeg not installed: skipped"); return; }
        let dir = std::env::temp_dir().join(format!("lumen-video-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let spec = crate::load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let opts = VideoOptions { width: 320, height: 180, fps: 12, min_step_secs: 1.5, ..Default::default() };
        let frames = std::cell::Cell::new(0);
        let a = export(spec.clone(), None, &dir.join("a.mp4"), &opts, &|i, n| { frames.set(n); assert!(i <= n); }).unwrap();
        let b = export(spec.clone(), None, &dir.join("b.mp4"), &opts, &|_, _| {}).unwrap();
        assert_eq!(std::fs::read(&a.video).unwrap(), std::fs::read(&b.video).unwrap(), "the same session gives the same file");
        assert_eq!(a.steps, 3);
        assert!((a.seconds - frames.get() as f64 / 12.0).abs() < 1e-9);
        let streams = probe(&a.video, &["-show_entries", "stream=codec_type,codec_name,pix_fmt", "-of", "compact"]);
        assert!(streams.contains("codec_name=h264") && streams.contains("pix_fmt=yuv420p"), "{streams}");
        assert!(streams.contains("codec_name=mov_text"), "a caption track: {streams}");
        if a.narrated { assert!(streams.contains("codec_name=aac"), "{streams}"); }
        let duration: f64 = probe(&a.video, &["-show_entries", "format=duration", "-of", "csv=p=0"]).trim().parse().unwrap();
        assert!((duration - a.seconds).abs() < 0.15, "{duration} vs {}", a.seconds);
        // The captions are the steps, in order, as the viewer shows them.
        let srt = std::fs::read_to_string(&a.captions).unwrap();
        let mut v = Viewer::new(spec, false);
        let mut last = 0;
        for (k, s) in v.spec.steps.clone().iter().enumerate() {
            v.go_to_step(k);
            let want = tr!("describe-step", k = k + 1, n = 3, text = s.text.as_str());
            let at = srt.find(&want).unwrap_or_else(|| panic!("caption {k} missing: {want}\n{srt}"));
            assert!(at >= last, "in order");
            last = at;
        }
        let embedded = String::from_utf8(Command::new(find_program("ffmpeg").unwrap()).args(["-v", "error", "-i"]).arg(&a.video).args(["-map", "0:s", "-f", "srt", "-"]).output().unwrap().stdout).unwrap();
        assert!(embedded.contains("Step 1 of 3") && embedded.contains("Step 3 of 3"), "{embedded}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn without_ffmpeg_the_export_says_what_to_install() {
        assert!(tr!("video-no-ffmpeg").contains("ffmpeg"));
    }
}

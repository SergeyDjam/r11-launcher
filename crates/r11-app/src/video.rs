//! Inline video playback backed by an external decoder process (`ffmpeg`).
//!
//! Pure Rust: the decoder emits an MJPEG stream (`image2pipe`), which is
//! split into JPEG frames and decoded with `r11-icons` (the `image` crate).
//! No FFI or native media libraries are linked; when no decoder process is
//! available the runtime falls back to the `media-video` plugin / external
//! application as before.

#![forbid(unsafe_code)]

use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;

use r11_render::Image;

pub const DECODER_PROGRAM: &str = "ffmpeg";
/// Optional override for the inline-video decoder executable.
pub const DECODER_ENV: &str = "R11_VIDEO_DECODER";

fn resolve_decoder_program(value: Option<String>) -> String {
    value
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DECODER_PROGRAM.to_string())
}

/// Decoder program to spawn: `R11_VIDEO_DECODER` if set, else `ffmpeg`.
pub fn decoder_program() -> String {
    resolve_decoder_program(std::env::var(DECODER_ENV).ok())
}

/// Arguments passed to the decoder to emit ~10 fps MJPEG frames on stdout.
pub fn decoder_args(path: &Path) -> Vec<String> {
    vec![
        "-v".to_string(),
        "error".to_string(),
        "-re".to_string(),
        "-i".to_string(),
        path.to_string_lossy().into_owned(),
        "-an".to_string(),
        "-vf".to_string(),
        "fps=10,scale=320:-2".to_string(),
        "-q:v".to_string(),
        "5".to_string(),
        "-f".to_string(),
        "image2pipe".to_string(),
        "-vcodec".to_string(),
        "mjpeg".to_string(),
        "-".to_string(),
    ]
}

/// Split a byte stream into JPEG frames (SOI `FF D8` … EOI `FF D9`) and
/// decode each one into an RGBA image, forwarding frames to the UI thread.
fn drain_frames(buf: &mut Vec<u8>, tx: &SyncSender<Image>) -> bool {
    loop {
        let Some(start) = find_marker(buf, 0, &[0xff, 0xd8]) else {
            // Keep a trailing 0xFF in case SOI is split across reads.
            let keep = usize::from(buf.last() == Some(&0xff));
            let drop = buf.len().saturating_sub(keep);
            buf.drain(..drop);
            return true;
        };
        if start > 0 {
            buf.drain(..start);
        }
        let Some(end) = find_marker(buf, 2, &[0xff, 0xd9]) else {
            return true;
        };
        let frame_end = end + 2;
        let jpeg = buf[..frame_end].to_vec();
        buf.drain(..frame_end);
        if let Ok(image) = r11_icons::load_image_bytes(&jpeg) {
            if tx.send(image).is_err() {
                return false;
            }
        }
    }
}

fn find_marker(buf: &[u8], from: usize, marker: &[u8; 2]) -> Option<usize> {
    if buf.len() < 2 || from >= buf.len() {
        return None;
    }
    (from..buf.len() - 1).find(|&i| buf[i] == marker[0] && buf[i + 1] == marker[1])
}

fn read_frames<R: Read>(mut reader: R, tx: SyncSender<Image>) {
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if !drain_frames(&mut buf, &tx) {
                    return;
                }
            }
            Err(_) => break,
        }
    }
}

/// One active inline video decoder session. Dropping the session terminates
/// the decoder process and closes its stdout pipe.
pub struct VideoPlayer {
    child: Child,
    rx: Receiver<Image>,
}

impl VideoPlayer {
    /// Spawn the configured decoder (`ffmpeg` or `R11_VIDEO_DECODER`).
    pub fn spawn(path: &Path) -> io::Result<Self> {
        let args = decoder_args(path);
        Self::spawn_with_program(&decoder_program(), &args)
    }

    /// Spawn an arbitrary decoder command (used by tests/mock decoders).
    pub fn spawn_with_program(program: &str, args: &[String]) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("decoder stdout unavailable"))?;
        // A small bounded queue provides natural backpressure when paused.
        let (tx, rx) = sync_channel(1);
        thread::spawn(move || read_frames(stdout, tx));
        Ok(Self { child, rx })
    }

    /// Drain the next decoded frame if one is ready (non-blocking).
    pub fn try_next_frame(&self) -> Option<Image> {
        self.rx.try_recv().ok()
    }

    /// Whether the decoder process has already terminated.
    pub fn has_exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn tiny_jpeg(r: u8, g: u8, b: u8) -> Vec<u8> {
        let mut buf = Vec::new();
        let img = image::RgbImage::from_fn(4, 3, |_, _| image::Rgb([r, g, b]));
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut buf),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        buf
    }

    #[test]
    fn decoder_args_emit_mjpeg_pipe() {
        let args = decoder_args(Path::new("/tmp/clip.mp4"));
        assert!(args.contains(&"image2pipe".to_string()));
        assert!(args.contains(&"mjpeg".to_string()));
        assert!(args.contains(&"/tmp/clip.mp4".to_string()));
        // Missing decoder programs surface as spawn errors so the runtime
        // can fall back to media-video / external opening.
        assert!(VideoPlayer::spawn_with_program("r11-launcher-no-such-decoder", &[]).is_err());
        // Decoder override resolution.
        assert_eq!(resolve_decoder_program(None), "ffmpeg");
        assert_eq!(resolve_decoder_program(Some("   ".into())), "ffmpeg");
        assert_eq!(
            resolve_decoder_program(Some("/opt/bin/ffmpeg".into())),
            "/opt/bin/ffmpeg"
        );
    }

    #[test]
    fn detects_finished_decoder_process() {
        let mut player =
            VideoPlayer::spawn_with_program("sh", &["-c".to_string(), "exit 0".to_string()])
                .unwrap();
        for _ in 0..100 {
            if player.has_exited() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(player.has_exited());
    }

    #[test]
    fn splits_and_decodes_concatenated_jpeg_frames() {
        // Two concatenated JPEG frames with garbage/partial bytes around them.
        let mut stream = vec![0x00, 0xff];
        stream.extend_from_slice(&tiny_jpeg(200, 10, 10));
        stream.extend_from_slice(&[0x11, 0x22]);
        stream.extend_from_slice(&tiny_jpeg(10, 200, 10));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("frames.jpg");
        std::fs::write(&file, &stream).unwrap();
        let script = format!("cat '{}'", file.display());
        let player = VideoPlayer::spawn_with_program("sh", &["-c".to_string(), script]).unwrap();
        let mut frames = Vec::new();
        for _ in 0..100 {
            while let Some(frame) = player.try_next_frame() {
                frames.push(frame);
            }
            if frames.len() >= 2 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(frames.len(), 2, "decoded frame count");
        assert_eq!((frames[0].width, frames[0].height), (4, 3));
        let center = frames[0].pixel(2, 1);
        assert!(center.r > 150 && center.g < 80, "first frame color");
        let center2 = frames[1].pixel(2, 1);
        assert!(center2.g > 150 && center2.r < 80, "second frame color");
    }
}

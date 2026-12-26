// Usage from project root: prepare <BSDS500/data/images> <output directory>
use std::{
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
fn main() {
    let args: Vec<_> = env::args().collect();
    let root = Path::new(&args[1]);
    let out = Path::new(&args[2]);
    fs::create_dir_all(out).unwrap();
    for (group, n) in [("train", 200), ("val", 100), ("test", 200)] {
        let mut files = fs::read_dir(root.join(group))
            .unwrap()
            .map(|x| x.unwrap().path())
            .filter(|p| p.extension().is_some_and(|s| s == "jpg"))
            .collect::<Vec<_>>();
        files.sort();
        assert_eq!(files.len(), n);
        let hr = out.join(format!("{group}.hr"));
        // Read the center of each photo without stretching portrait images.
        let mut child = Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "image2pipe",
                "-c:v",
                "mjpeg",
                "-i",
                "-",
                "-vf",
                "crop=320:320,format=gray",
                "-fps_mode",
                "passthrough",
                "-f",
                "rawvideo",
            ])
            .arg(&hr)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        for p in files {
            pipe.write_all(&fs::read(p).unwrap()).unwrap()
        }
        drop(pipe);
        assert!(child.wait().unwrap().success());
        assert_eq!(fs::metadata(&hr).unwrap().len(), n as u64 * 320 * 320);
        for (q, filter) in [
            (21, "scale=160:160:flags=lanczos"),
            (28, "scale=160:160:flags=bicubic"),
            (34, "gblur=sigma=0.55,scale=160:160:flags=bicubic"),
        ] {
            let packed = out.join(format!("{group}{q}.mp4"));
            let decoded = out.join(format!("{group}{q}.lr"));
            assert!(
                Command::new("ffmpeg")
                    .args([
                        "-y",
                        "-loglevel",
                        "error",
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        "gray",
                        "-s",
                        "320x320",
                        "-i"
                    ])
                    .arg(&hr)
                    .args([
                        "-vf",
                        filter,
                        "-pix_fmt",
                        "yuv420p",
                        "-c:v",
                        "libx264",
                        "-g",
                        "1",
                        "-preset",
                        "medium",
                        "-crf",
                        &q.to_string()
                    ])
                    .arg(&packed)
                    .status()
                    .unwrap()
                    .success()
            );
            assert!(
                Command::new("ffmpeg")
                    .args(["-y", "-loglevel", "error", "-i"])
                    .arg(packed)
                    .args(["-pix_fmt", "gray", "-f", "rawvideo"])
                    .arg(&decoded)
                    .status()
                    .unwrap()
                    .success()
            );
            assert_eq!(fs::metadata(decoded).unwrap().len(), n as u64 * 160 * 160);
            println!("{group}: {n} photos CRF {q}");
        }
    }
}

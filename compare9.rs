// Local Real-ESRGAN x4plus versus a matched RTX VSR capture.
// Run from a directory containing nv6/<microseconds>.bmp and lr6/<microseconds>.png.
use std::{fs, path::Path, process::Command};
fn run(cmd: &mut Command) {
    assert!(
        cmd.status()
            .expect("failed to start external program")
            .success()
    );
}
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let preview = mode == "preview";
    let mut ids = fs::read_dir("lr6")
        .unwrap()
        .map(|f| {
            f.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
        })
        .collect::<Vec<_>>();
    ids.sort();
    assert_eq!(ids.len(), 150);
    assert!(
        ids.windows(2)
            .all(|a| (41707..=41710).contains(&(a[1] - a[0])))
    );
    if preview {
        ids.truncate(15);
    }
    for (dir, ext) in [("nv6", "bmp"), ("sr9", "png")] {
        let list = ids
            .iter()
            .map(|id| {
                let f = format!("{dir}/{id}.{ext}");
                assert!(Path::new(&f).is_file(), "{f}");
                format!("file '{f}'\n")
            })
            .collect::<String>();
        fs::write(format!("{dir}.txt"), list).unwrap();
    }
    let dir = std::env::args().nth(2).unwrap_or(".".into());
    for full in [false, true] {
        let (w, h, margin, top, font, tag) = if full {
            (1920, 1080, 0, 96, 36, "full")
        } else {
            (952, 936, 8, 84, 30, "detail")
        };
        let width = 2 * w + 2 * margin;
        let sub = if full { 0 } else { 60 };
        let crop = if full {
            String::from("null")
        } else {
            String::from("crop=952:936:'if(lt(n,61),810,if(lt(n,91),220,680))':32")
        };
        let title = |x, text: &str, color: &str| {
            format!(
                "drawtext=fontfile='C\\:/Windows/Fonts/segoeuib.ttf':text='{text}':fontsize={font}:fontcolor={color}:x={x}:y={}",
                (top - font) / 2
            )
        };
        let footer = if full {
            String::new()
        } else {
            String::from(
                ",drawtext=fontfile='C\\:/Windows/Fonts/segoeui.ttf':text='KITCHEN NIGHTMARES   /   S06E11                    RTX 3070     •     360p to 1080p     •     Matched crops at native size':fontcolor=0xc6d1e0:fontsize=23:x=30:y=1036",
            )
        };
        let graph = format!(
            "[0:v]format=gbrp,{crop}[a];[1:v]scale=1920:1080:flags=lanczos,format=gbrp,{crop}[b];[a]pad={width}:{}:0:{top}:color=0x101822[bg];[bg][b]overlay={}:{top}:format=rgb:shortest=1,{},{title2}{footer},scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            h + top + sub,
            width - w,
            title(30, "NVIDIA RTX VSR", "white"),
            title2 = title(
                width - w + 30,
                "StreamSharp 0.8   /   Cinema",
                "0x7cf0d8"
            )
        );
        let out = format!("{dir}/StreamSharp-0.8-VSR-{tag}.mp4");
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "error", "-y", "-filter_complex_threads", "4"]);
        for list in ["nv6.txt", "sr9.txt"] {
            c.args(["-r", "24000/1001", "-f", "concat", "-safe", "0", "-i", list]);
        }
        run(c.args([
            "-filter_complex",
            &graph,
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-threads",
            "6",
            "-crf",
            "13",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-movflags",
            "+faststart",
            &out,
        ]));
    }
}




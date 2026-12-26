use std::{env, fs, io, path::PathBuf, process::Command};
// Explicit local batch mode. The HTTP player never launches external tools.
pub fn batch(args: &[String]) -> io::Result<()> {
    if args.len() != 4 {
        return Err(io::Error::other(
            "Use --x4plus input_frames new_output_folder",
        ));
    }
    let home = env::current_exe()?.parent().unwrap().join("real6");
    let exe = home.join("realesrgan-ncnn-vulkan.exe");
    if !exe.is_file() || !home.join("models/realesrgan-x4plus.bin").is_file() {
        return Err(io::Error::other("Missing local Real-ESRGAN runtime"));
    }
    let src = std::path::absolute(&args[2])?;
    let mut n = 0;
    for f in fs::read_dir(&src)? {
        let p = f?.path();
        if !p.is_file() || p.extension().is_none_or(|s| s != "png") {
            return Err(io::Error::other("Expected only PNG frames"));
        }
        n += 1;
    }
    if n == 0 {
        return Err(io::Error::other("No input frames"));
    }
    let dst = PathBuf::from(&args[3]);
    fs::create_dir(&dst)?;
    let timer = std::time::Instant::now();
    let result = Command::new(exe)
        .current_dir(home)
        .arg("-i")
        .arg(src)
        .arg("-o")
        .arg(std::path::absolute(&dst)?)
        .args([
            "-n",
            "realesrgan-x4plus",
            "-s",
            "4",
            "-g",
            "0",
            "-t",
            "640",
            "-j",
            "2:1:2",
            "-f",
            "png",
        ])
        .output()?;
    let actual = fs::read_dir(&dst)?.count();
    if !result.status.success() || actual != n {
        fs::write(dst.join("failure.log"), result.stderr)?;
        return Err(io::Error::other("Incomplete render"));
    }
    fs::write(
        dst.join("timing.txt"),
        format!("{n} images in {:.3} seconds", timer.elapsed().as_secs_f64()),
    )
}

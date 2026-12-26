use std::{
    env, fs,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::PathBuf,
    process::Command,
    time::Instant,
};
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileMappingW(
        h: isize,
        attr: usize,
        prot: u32,
        hi: u32,
        size: u32,
        name: usize,
    ) -> usize;
    fn SetHandleInformation(h: usize, mask: u32, flags: u32) -> i32;
    fn MapViewOfFile(h: usize, access: u32, high: u32, low: u32, len: usize) -> *mut u8;
}
fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() != 2 {
        println!("Drop one local WebM or MP4 onto StreamSharp-NR.exe");
        return;
    }
    let home = PathBuf::from(
        env::var_os("VEYRA_APP").expect("Set VEYRA_APP to the Veyra 2.2.7 app directory"),
    );
    assert!(
        home.is_absolute() && home.join("veyra_qml_ui.exe").is_file(),
        "Check VEYRA_APP"
    );
    let bytes: &[u8; 278120] = include_bytes!("nrFace.bin");
    let v = [278120usize, 62392, 259576, 259612, 261676];
    let src = std::path::absolute(&args[1]).unwrap();
    let dest = src.with_extension("StreamSharp-NR.mp4");
    let temp = dest.with_extension("mp4.partial");
    assert!(src.is_file() && !dest.exists() && !temp.exists());
    let start = Instant::now();
    unsafe {
        let h = CreateFileMappingW(-1, 0, 4, 0, bytes.len() as u32, 0);
        assert_ne!(h, 0);
        assert_ne!(SetHandleInformation(h, 1, 1), 0);
        let p = MapViewOfFile(h, 0xf001f, 0, 0, bytes.len());
        assert!(!p.is_null());
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        for (i, path) in [&src, &dest, &temp].iter().enumerate() {
            let s: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            assert!(s.len() < 32768);
            std::ptr::copy_nonoverlapping(s.as_ptr(), p.add(v[1] + 65536 * i).cast(), s.len());
        }
        fs::File::create_new(&temp).unwrap();
        let mut child = Command::new(home.join("veyra_qml_ui.exe"))
            .current_dir(&home)
            .creation_flags(0x08000000)
            .arg("--export-worker")
            .arg(h.to_string())
            .spawn()
            .unwrap();
        println!("worker {}", child.id());
        let status = child.wait().unwrap();
        let stats = std::slice::from_raw_parts(p.add(v[2]).cast::<i64>(), 4);
        let msg = std::slice::from_raw_parts(p.add(v[3]).cast::<u16>(), 1024);
        println!(
            "exit={status} seconds={:.3} counts={stats:?} result={}",
            start.elapsed().as_secs_f64(),
            String::from_utf16_lossy(msg.split(|x| *x == 0).next().unwrap())
        );
        assert!(status.success() && dest.is_file() && stats[3] > 0)
    }
}

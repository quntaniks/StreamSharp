mod gpu;
use gpu::*;
use std::{
    fs::{self, File},
    io::{Read, Write},
};
fn main() {
    const L: usize = 640 * 360;
    const H: usize = 1920 * 1080;
    let dev = Device::new(concat!("#define DIRECT360\n", include_str!("poly21.cu")));
    let kernel = dev.kernel("apply");
    let bytes = fs::read("weights.bin").unwrap();
    assert_eq!(bytes.len(), 45 * 36 * 4);
    let weights: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let (src, w, dst) = (alloc(L), alloc(weights.len()), alloc(H));
    write(w, &weights);
    let mut input = File::open("episode.lr").unwrap();
    let mut output = File::create("episode.y").unwrap();
    let mut lr = vec![0u8; L * 3 / 2];
    let len = input.metadata().unwrap().len() as usize;
    assert_eq!(len % lr.len(), 0);
    for _ in 0..len / lr.len() {
        input.read_exact(&mut lr).unwrap();
        write(src, &lr[..L].iter().map(|&v| v as f32).collect::<Vec<_>>());
        kernel.run(H / 128, &mut [src, w, dst]);
        output
            .write_all(
                &read(dst, H)
                    .into_iter()
                    .map(|x| x.round() as u8)
                    .collect::<Vec<_>>(),
            )
            .unwrap();
    }
}

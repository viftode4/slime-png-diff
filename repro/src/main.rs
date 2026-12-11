//! Differential decode: image-png (Rust) vs libpng (classic API), both to RGBA8,
//! no gamma, checksums ignored on both sides.  Abort only on classes that are
//! plausibly bugs; set PNGDIFF_LOG=1 to print every divergence.

use std::os::raw::{c_char, c_int};

extern "C" {
    fn lp_decode(data: *const u8, len: usize, max_pixels: u64, out: *mut *mut u8,
                 w: *mut u32, h: *mut u32, meta: *mut u32,
                 err: *mut c_char, warn: *mut c_char, nwarn: *mut c_int) -> c_int;
    fn lp_free(b: *mut u8);
}

const MAX_PIXELS: u64 = 1 << 22;

fn cstr(b: &[c_char]) -> String {
    let v: Vec<u8> = b.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&v).into_owned()
}

fn rust_decode(data: &[u8]) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(data));
    d.ignore_checksums(true);
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut r = d.read_info().map_err(|e| format!("info: {e}"))?;
    let (w, h) = (r.info().width, r.info().height);
    if (w as u64) * (h as u64) > MAX_PIXELS { return Ok(None); }
    let sz = r.output_buffer_size().ok_or("no buffer size")?;
    let mut buf = vec![0u8; sz];
    let oi = r.next_frame(&mut buf).map_err(|e| format!("frame: {e}"))?;
    let (ct, bd) = r.output_color_type();
    if bd != png::BitDepth::Eight { return Err(format!("HARNESS bit depth {bd:?}")); }
    let mut out = Vec::with_capacity((oi.width * oi.height * 4) as usize);
    for y in 0..oi.height as usize {
        let row = &buf[y * oi.line_size..y * oi.line_size + oi.line_size];
        match ct {
            png::ColorType::Rgba => out.extend_from_slice(&row[..oi.width as usize * 4]),
            png::ColorType::GrayscaleAlpha => for p in row[..oi.width as usize * 2].chunks(2) {
                out.extend_from_slice(&[p[0], p[0], p[0], p[1]]) },
            c => return Err(format!("HARNESS color {c:?}")),
        }
    }
    Ok(Some((oi.width, oi.height, out)))
}

fn run(data: &[u8]) {
    let log = std::env::var_os("PNGDIFF_LOG").is_some();
    let (mut out, mut w, mut h, mut meta, mut nwarn) = (std::ptr::null_mut(), 0u32, 0u32, 0u32, 0 as c_int);
    let (mut err, mut warn) = ([0 as c_char; 256], [0 as c_char; 256]);
    let rc = unsafe { lp_decode(data.as_ptr(), data.len(), MAX_PIXELS, &mut out, &mut w, &mut h,
                                &mut meta, err.as_mut_ptr(), warn.as_mut_ptr(), &mut nwarn) };
    let lp = if rc == 0 {
        let v = unsafe { std::slice::from_raw_parts(out, (w as usize) * (h as usize) * 4) }.to_vec();
        unsafe { lp_free(out) };
        Some((w, h, v))
    } else { None };
    if rc == 2 { return; }
    let rs = rust_decode(data);
    let (lerr, lwarn) = (cstr(&err), cstr(&warn));
    match (&rs, &lp) {
        (Ok(None), _) => {}
        (Ok(Some((rw, rh, rv))), Some((lw, lh, lv))) => {
            if (rw, rh) != (lw, lh) {
                panic!("DIMS rust {rw}x{rh} libpng {lw}x{lh} meta={meta:#x} warn={lwarn:?}");
            }
            // Known, reported: gray/RGB tRNS of the wrong length (image-rs/image-png#725).
            if rv != lv && lwarn == "tRNS: invalid" { return; }
            if rv != lv {
                let i = rv.iter().zip(lv.iter()).position(|(a, b)| a != b).unwrap();
                let px = i / 4;
                panic!("PIXELS {rw}x{rh} meta={meta:#x} first diff px ({},{}) rust {:?} libpng {:?} nwarn={nwarn} warn={lwarn:?}",
                       px % *rw as usize, px / *rw as usize, &rv[px*4..px*4+4], &lv[px*4..px*4+4]);
            }
        }
        (Err(e), Some(_)) => {
            if e.starts_with("HARNESS") { panic!("{e}"); }
            // APNG chunks are not validated by libpng at all; skip those rejects.
            let apng = ["Sub frame", "fdAT", "fcTL", "Sequence", "frame control", "acTL"];
            // Known, reported: invalid cICP values fail read_info (image-rs/image-png#720).
            if e == "info: invalid data" && data.windows(4).any(|w| w == b"cICP") { return; }
            if apng.iter().any(|k| e.contains(k)) { return; }
            if nwarn == 0 { panic!("RUST_REJECTS libpng-clean meta={meta:#x}: {e}"); }
            if log { eprintln!("rust_rejects(libpng warned {lwarn:?}): {e}"); }
        }
        (Ok(Some(_)), None) => { if log { eprintln!("libpng_rejects: {lerr}"); } }
        (Err(e), None) => { if log { eprintln!("both_reject: rust {e} | libpng {lerr}"); } }
    }
}
fn main(){ let d=std::fs::read(std::env::args().nth(1).unwrap()).unwrap(); run(&d); println!("ok"); }

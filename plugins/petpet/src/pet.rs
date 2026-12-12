//! The pictures behind /petpet: decoding a picture, squashing it under the
//! hand, choosing 255 colours and writing the GIF.
//!
//! The maths follows Vencord's petpet (GPL-3.0): ten frames, the picture
//! 0.8 of the GIF wide and tall at rest, widening 0.02 and shortening 0.05 a
//! step at the deepest press, its box nudged 0.1 across and 0.08 up, the
//! hand's frame laid over it. Its colours come from one palette of 255 made
//! from the first frame, the 256th being clear.
//!
//! The work is cut into [`Maker::step`]s so no one call of the plugin runs
//! long: the helper gives an event a quarter of a second.

use std::borrow::Cow;
use std::io::Cursor;

/// Frames in one pet.
pub const FRAMES: usize = 10;

/// The hand's frames, as Vencord's petpet repository draws them (112 x 112).
const HANDS: [&[u8]; FRAMES] = [
    include_bytes!("../frames/pet0.gif"),
    include_bytes!("../frames/pet1.gif"),
    include_bytes!("../frames/pet2.gif"),
    include_bytes!("../frames/pet3.gif"),
    include_bytes!("../frames/pet4.gif"),
    include_bytes!("../frames/pet5.gif"),
    include_bytes!("../frames/pet6.gif"),
    include_bytes!("../frames/pet7.gif"),
    include_bytes!("../frames/pet8.gif"),
    include_bytes!("../frames/pet9.gif"),
];

/// The most pixels a picture may have before it is decoded: its RGBA copy and
/// the decoder's own buffer must fit the plugin's memory.
pub const MAX_PIXELS: usize = 2_000_000;

/// The clear index of a GIF with a see-through background.
const CLEAR: u8 = 255;

/// RGBA pixels, straight (not premultiplied) alpha, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Rgba {
    pub fn new(w: usize, h: usize) -> Self {
        Rgba { w, h, px: vec![0; w * h * 4] }
    }

    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.w + x) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
}

fn check_size(w: usize, h: usize) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("that picture is empty".to_owned());
    }
    if w * h > MAX_PIXELS {
        return Err(format!(
            "that picture is {w} x {h}, more than the {} million pixels this plugin can hold at once; use a smaller one",
            MAX_PIXELS / 1_000_000
        ));
    }
    Ok(())
}

/// A picture's pixels, from a PNG, JPEG, GIF (its first frame) or WebP (its
/// first frame) file.
pub fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    if bytes.starts_with(b"\x89PNG") {
        decode_png(bytes)
    } else if bytes.starts_with(b"GIF8") {
        decode_gif(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(bytes)
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        decode_webp(bytes)
    } else {
        Err("that isn't a PNG, JPEG, GIF or WebP picture".to_owned())
    }
}

fn decode_png(bytes: &[u8]) -> Result<Rgba, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("couldn't read that PNG: {e}"))?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    check_size(w, h)?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("that PNG is too big")?];
    let info = reader.next_frame(&mut data).map_err(|e| format!("couldn't read that PNG: {e}"))?;
    let data = &data[..info.buffer_size()];
    let mut out = Rgba::new(w, h);
    let pixels = out.px.chunks_exact_mut(4);
    match info.color_type {
        png::ColorType::Rgba => pixels.zip(data.chunks_exact(4)).for_each(|(o, p)| o.copy_from_slice(p)),
        png::ColorType::Rgb => pixels.zip(data.chunks_exact(3)).for_each(|(o, p)| o.copy_from_slice(&[p[0], p[1], p[2], 255])),
        png::ColorType::GrayscaleAlpha => pixels.zip(data.chunks_exact(2)).for_each(|(o, p)| o.copy_from_slice(&[p[0], p[0], p[0], p[1]])),
        png::ColorType::Grayscale => pixels.zip(data.iter()).for_each(|(o, &v)| o.copy_from_slice(&[v, v, v, 255])),
        png::ColorType::Indexed => return Err("couldn't read that PNG's palette".to_owned()),
    }
    Ok(out)
}

fn decode_gif(bytes: &[u8]) -> Result<Rgba, String> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).map_err(|e| format!("couldn't read that GIF: {e}"))?;
    let (w, h) = (usize::from(decoder.width()), usize::from(decoder.height()));
    check_size(w, h)?;
    let frame = decoder
        .read_next_frame()
        .map_err(|e| format!("couldn't read that GIF: {e}"))?
        .ok_or("that GIF has no frames")?;
    let mut out = Rgba::new(w, h);
    let (left, top, fw, fh) = (usize::from(frame.left), usize::from(frame.top), usize::from(frame.width), usize::from(frame.height));
    for y in 0..fh.min(h.saturating_sub(top)) {
        for x in 0..fw.min(w.saturating_sub(left)) {
            let from = (y * fw + x) * 4;
            let to = ((top + y) * w + left + x) * 4;
            out.px[to..to + 4].copy_from_slice(&frame.buffer[from..from + 4]);
        }
    }
    Ok(out)
}

fn decode_jpeg(bytes: &[u8]) -> Result<Rgba, String> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB).set_max_width(8192).set_max_height(8192);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(bytes, options);
    decoder.decode_headers().map_err(|e| format!("couldn't read that JPEG: {e:?}"))?;
    let info = decoder.info().ok_or("couldn't read that JPEG's size")?;
    let (w, h) = (usize::from(info.width), usize::from(info.height));
    check_size(w, h)?;
    let data = decoder.decode().map_err(|e| format!("couldn't read that JPEG: {e:?}"))?;
    let mut out = Rgba::new(w, h);
    match data.len() {
        n if n == w * h * 3 => out.px.chunks_exact_mut(4).zip(data.chunks_exact(3)).for_each(|(o, p)| o.copy_from_slice(&[p[0], p[1], p[2], 255])),
        n if n == w * h => out.px.chunks_exact_mut(4).zip(data.iter()).for_each(|(o, &v)| o.copy_from_slice(&[v, v, v, 255])),
        _ => return Err("that JPEG came out in a colour layout this plugin doesn't read".to_owned()),
    }
    Ok(out)
}

fn decode_webp(bytes: &[u8]) -> Result<Rgba, String> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|e| format!("couldn't read that WebP: {e}"))?;
    let (w, h) = decoder.dimensions();
    let (w, h) = (w as usize, h as usize);
    check_size(w, h)?;
    let alpha = decoder.has_alpha();
    let mut data = vec![0; decoder.output_buffer_size().ok_or("that WebP is too big")?];
    if decoder.is_animated() {
        decoder.read_frame(&mut data).map_err(|e| format!("couldn't read that WebP: {e}"))?;
    } else {
        decoder.read_image(&mut data).map_err(|e| format!("couldn't read that WebP: {e}"))?;
    }
    let mut out = Rgba::new(w, h);
    if alpha || data.len() == w * h * 4 {
        out.px.copy_from_slice(&data[..w * h * 4]);
    } else {
        out.px.chunks_exact_mut(4).zip(data.chunks_exact(3)).for_each(|(o, p)| o.copy_from_slice(&[p[0], p[1], p[2], 255]));
    }
    Ok(out)
}

// ---- resampling ----

/// `src` shrunk to `tw` x `th` by averaging the pixels each one covers (in
/// premultiplied colour, so clear pixels add no colour). Only ever shrinks:
/// a side that is already no bigger stays as it is.
pub fn shrink(src: &Rgba, tw: usize, th: usize) -> Rgba {
    let (tw, th) = (tw.clamp(1, src.w), th.clamp(1, src.h));
    if tw == src.w && th == src.h {
        return src.clone();
    }
    let mut out = Rgba::new(tw, th);
    shrink_rows(src, &mut out, 0, th);
    out
}

/// Rows `y0..y1` of `out`, which is `src` shrunk to its size.
fn shrink_rows(src: &Rgba, out: &mut Rgba, y0: usize, y1: usize) {
    let (tw, th) = (out.w, out.h);
    for y in y0..y1 {
        let (sy0, sy1) = (y * src.h / th, ((y + 1) * src.h).div_ceil(th).max(y * src.h / th + 1));
        for x in 0..tw {
            let (x0, x1) = (x * src.w / tw, ((x + 1) * src.w).div_ceil(tw).max(x * src.w / tw + 1));
            let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for sy in sy0..sy1.min(src.h) {
                for sx in x0..x1.min(src.w) {
                    let [pr, pg, pb, pa] = src.at(sx, sy);
                    let pa = u32::from(pa);
                    r += u32::from(pr) * pa;
                    g += u32::from(pg) * pa;
                    b += u32::from(pb) * pa;
                    a += pa;
                    n += 1;
                }
            }
            let i = (y * tw + x) * 4;
            if a > 0 {
                out.px[i] = (r / a) as u8;
                out.px[i + 1] = (g / a) as u8;
                out.px[i + 2] = (b / a) as u8;
                out.px[i + 3] = (a / n.max(1)) as u8;
            }
        }
    }
}

/// The pixel at a fractional place, bilinear, clamped at the edges, as
/// premultiplied floats.
fn sample(src: &Rgba, fx: f32, fy: f32) -> [f32; 4] {
    let fx = fx.clamp(0.0, (src.w - 1) as f32);
    let fy = fy.clamp(0.0, (src.h - 1) as f32);
    let (x0, y0) = (fx as usize, fy as usize);
    let (x1, y1) = ((x0 + 1).min(src.w - 1), (y0 + 1).min(src.h - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let mut out = [0f32; 4];
    for (px, weight) in [(src.at(x0, y0), (1.0 - tx) * (1.0 - ty)), (src.at(x1, y0), tx * (1.0 - ty)), (src.at(x0, y1), (1.0 - tx) * ty), (src.at(x1, y1), tx * ty)] {
        let a = f32::from(px[3]);
        out[0] += f32::from(px[0]) * a * weight;
        out[1] += f32::from(px[1]) * a * weight;
        out[2] += f32::from(px[2]) * a * weight;
        out[3] += a * weight;
    }
    out
}

/// `src` at `tw` x `th`, shrunk by averaging and enlarged bilinearly.
pub fn resize(src: &Rgba, tw: usize, th: usize) -> Rgba {
    let small = shrink(src, tw, th);
    if small.w == tw && small.h == th {
        return small;
    }
    let mut out = Rgba::new(tw, th);
    for y in 0..th {
        for x in 0..tw {
            let p = sample(&small, (x as f32 + 0.5) * small.w as f32 / tw as f32 - 0.5, (y as f32 + 0.5) * small.h as f32 / th as f32 - 0.5);
            put(&mut out, x, y, p, 1.0);
        }
    }
    out
}

/// A premultiplied sample, scaled by `cover`, laid over what is at (x, y).
fn put(canvas: &mut Rgba, x: usize, y: usize, premultiplied: [f32; 4], cover: f32) {
    let a = premultiplied[3] * cover;
    if a < 0.5 {
        return;
    }
    let i = (y * canvas.w + x) * 4;
    let top = [premultiplied[0] / premultiplied[3], premultiplied[1] / premultiplied[3], premultiplied[2] / premultiplied[3]];
    let under_a = f32::from(canvas.px[i + 3]);
    let out_a = a + under_a * (1.0 - a / 255.0);
    for c in 0..3 {
        let under = f32::from(canvas.px[i + c]);
        let mixed = (top[c] * a + under * under_a * (1.0 - a / 255.0)) / out_a;
        canvas.px[i + c] = mixed.round().clamp(0.0, 255.0) as u8;
    }
    canvas.px[i + 3] = out_a.round().clamp(0.0, 255.0) as u8;
}

/// The canvas rows the box `ry`..`ry + rh` touches.
fn box_rows(ry: f32, rh: f32, canvas_h: usize) -> (usize, usize) {
    (ry.floor().max(0.0) as usize, ((ry + rh).ceil().max(0.0) as usize).min(canvas_h))
}

/// Rows `ya..yb` of `src` stretched into the box (`rx`, `ry`, `rw`, `rh`) of
/// `canvas`, in canvas pixels that may be fractions, with the box's edges
/// anti-aliased.
fn draw_rows(canvas: &mut Rgba, src: &Rgba, (rx, ry, rw, rh): (f32, f32, f32, f32), ya: usize, yb: usize) {
    let x0 = rx.floor().max(0.0) as usize;
    let x1 = ((rx + rw).ceil().max(0.0) as usize).min(canvas.w);
    for y in ya..yb {
        let cover_y = ((y as f32 + 1.0).min(ry + rh) - (y as f32).max(ry)).clamp(0.0, 1.0);
        let fy = ((y as f32 + 0.5 - ry) / rh * src.h as f32 - 0.5).clamp(0.0, src.h as f32 - 1.0);
        for x in x0..x1 {
            let cover_x = ((x as f32 + 1.0).min(rx + rw) - (x as f32).max(rx)).clamp(0.0, 1.0);
            let fx = (x as f32 + 0.5 - rx) / rw * src.w as f32 - 0.5;
            put(canvas, x, y, sample(src, fx, fy), cover_x * cover_y);
        }
    }
}

/// Rows `y0..y1` of `top` over `canvas`, both the same size.
fn lay_rows(canvas: &mut Rgba, top: &Rgba, y0: usize, y1: usize) {
    for y in y0..y1 {
        for x in 0..canvas.w {
            let [r, g, b, a] = top.at(x, y);
            if a == 0 {
                continue;
            }
            let af = f32::from(a);
            put(canvas, x, y, [f32::from(r) * af, f32::from(g) * af, f32::from(b) * af, af], 1.0);
        }
    }
}

/// Rows `y0..y1` of the hand's 112-pixel frame enlarged bilinearly to `out`.
fn hand_rows(src: &Rgba, out: &mut Rgba, y0: usize, y1: usize) {
    let (tw, th) = (out.w, out.h);
    for y in y0..y1 {
        let fy = (y as f32 + 0.5) * src.h as f32 / th as f32 - 0.5;
        for x in 0..tw {
            let p = sample(src, (x as f32 + 0.5) * src.w as f32 / tw as f32 - 0.5, fy);
            put(out, x, y, p, 1.0);
        }
    }
}

// ---- colours ----

#[derive(Clone, Copy)]
struct Bin {
    rgb: [u8; 3],
    n: u32,
}

/// The opaque pixels of some pictures, counted by 15-bit colour.
pub struct Hist {
    sums: Vec<[u64; 4]>,
}

impl Default for Hist {
    fn default() -> Self {
        Hist { sums: vec![[0u64; 4]; 1 << 15] }
    }
}

impl Hist {
    pub fn add(&mut self, image: &Rgba) {
        for p in image.px.chunks_exact(4) {
            if p[3] < 128 {
                continue;
            }
            let key = (usize::from(p[0] >> 3) << 10) | (usize::from(p[1] >> 3) << 5) | usize::from(p[2] >> 3);
            let bin = &mut self.sums[key];
            bin[0] += u64::from(p[0]);
            bin[1] += u64::from(p[1]);
            bin[2] += u64::from(p[2]);
            bin[3] += 1;
        }
    }

    /// Up to `most` colours standing for what was added: the histogram's
    /// colours split by median cut, each box one colour.
    pub fn palette(&self, most: usize) -> Vec<[u8; 3]> {
        palette_from(&self.sums, most)
    }
}

/// Up to `most` colours standing for the opaque pixels of `images`.
pub fn palette_of(images: &[&Rgba], most: usize) -> Vec<[u8; 3]> {
    let mut hist = Hist::default();
    for image in images {
        hist.add(image);
    }
    hist.palette(most)
}

fn palette_from(sums: &[[u64; 4]], most: usize) -> Vec<[u8; 3]> {
    let bins: Vec<Bin> = sums
        .iter()
        .filter(|s| s[3] > 0)
        .map(|s| Bin { rgb: [(s[0] / s[3]) as u8, (s[1] / s[3]) as u8, (s[2] / s[3]) as u8], n: s[3] as u32 })
        .collect();
    if bins.len() <= most {
        return bins.iter().map(|b| b.rgb).collect();
    }
    let mut boxes = vec![bins];
    while boxes.len() < most {
        // The box with the most pixels over the widest colour range is cut.
        let mut best: Option<(usize, u64, usize)> = None;
        for (i, one) in boxes.iter().enumerate() {
            if one.len() < 2 {
                continue;
            }
            let (range, channel) = widest(one);
            let weight = u64::from(range) * one.iter().map(|b| u64::from(b.n)).sum::<u64>();
            if best.is_none_or(|(_, w, _)| weight > w) {
                best = Some((i, weight, channel));
            }
        }
        let Some((at, _, channel)) = best else { break };
        let mut one = boxes.swap_remove(at);
        one.sort_by_key(|b| b.rgb[channel]);
        let total: u64 = one.iter().map(|b| u64::from(b.n)).sum();
        let (mut seen, mut cut) = (0u64, 1);
        for (i, b) in one.iter().enumerate() {
            seen += u64::from(b.n);
            if seen * 2 >= total {
                cut = (i + 1).clamp(1, one.len() - 1);
                break;
            }
        }
        let right = one.split_off(cut);
        boxes.push(one);
        boxes.push(right);
    }
    boxes
        .iter()
        .map(|one| {
            let total: u64 = one.iter().map(|b| u64::from(b.n)).sum::<u64>().max(1);
            let mean = |c: usize| (one.iter().map(|b| u64::from(b.rgb[c]) * u64::from(b.n)).sum::<u64>() / total) as u8;
            [mean(0), mean(1), mean(2)]
        })
        .collect()
}

fn widest(bins: &[Bin]) -> (u8, usize) {
    let mut best = (0u8, 0usize);
    for c in 0..3 {
        let lo = bins.iter().map(|b| b.rgb[c]).min().unwrap_or(0);
        let hi = bins.iter().map(|b| b.rgb[c]).max().unwrap_or(0);
        if hi - lo > best.0 {
            best = (hi - lo, c);
        }
    }
    best
}

fn nearest(palette: &[[u8; 3]], rgb: [u8; 3]) -> u8 {
    let mut best = (u32::MAX, 0usize);
    for (i, p) in palette.iter().enumerate() {
        let d = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
        let dist = d(p[0], rgb[0]) * 3 + d(p[1], rgb[1]) * 4 + d(p[2], rgb[2]) * 2;
        if dist < best.0 {
            best = (dist, i);
        }
    }
    best.1 as u8
}

// ---- making the GIF ----

/// The shape the picture is cut to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Square,
    Circle,
    Rounded,
}

impl Shape {
    pub fn parse(text: &str) -> Shape {
        match text {
            "circle" => Shape::Circle,
            "rounded" => Shape::Rounded,
            _ => Shape::Square,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    /// The GIF's side in pixels.
    pub resolution: usize,
    /// One frame's time in hundredths of a second.
    pub delay_cs: u16,
    /// The picture's side at rest, as a share of the GIF's (0.8 in Vencord).
    pub size: f32,
    /// How far the press squashes it, 1.0 as Vencord's.
    pub squish: f32,
    pub shape: Shape,
    /// A solid ground, or none for a see-through one.
    pub background: Option<[u8; 3]>,
    /// Times it plays; 0 forever.
    pub loops: u16,
    /// The hand on the other side.
    pub mirror: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { resolution: 128, delay_cs: 2, size: 0.8, squish: 1.0, shape: Shape::Square, background: None, loops: 0, mirror: false }
    }
}

/// Where the picture sits in frame `i`: (x, y, width, height) as shares of
/// the GIF, Vencord's numbers.
pub fn pose(i: usize, size: f32, squish: f32) -> (f32, f32, f32, f32) {
    let j = if i < FRAMES / 2 { i } else { FRAMES - i } as f32;
    let width = size + j * 0.02 * squish;
    let height = size - j * 0.05 * squish;
    let x = (1.0 - width) * 0.5 + 0.1;
    let y = 1.0 - height - 0.08;
    (x, y, width, height)
}

/// The picture cut to `shape` (its alpha), at the size it will be drawn.
#[cfg(test)]
fn shaped(picture: &Rgba, shape: Shape) -> Rgba {
    let mut out = picture.clone();
    let rows = out.h;
    shape_rows(&mut out, shape, 0, rows);
    out
}

/// Rows `y0..y1` of the picture cut to `shape`.
fn shape_rows(out: &mut Rgba, shape: Shape, y0: usize, y1: usize) {
    if shape == Shape::Square {
        return;
    }
    let (w, h) = (out.w as f32, out.h as f32);
    for y in y0..y1 {
        for x in 0..out.w {
            // How far inside the shape the pixel's centre is, in pixels.
            let (px, py) = (x as f32 + 0.5 - w / 2.0, y as f32 + 0.5 - h / 2.0);
            let inside = match shape {
                Shape::Circle => {
                    let (rx, ry) = (w / 2.0, h / 2.0);
                    let d = ((px / rx).powi(2) + (py / ry).powi(2)).sqrt();
                    (1.0 - d) * rx.min(ry)
                }
                _ => {
                    let radius = w.min(h) * 0.2;
                    let (qx, qy) = (px.abs() - (w / 2.0 - radius), py.abs() - (h / 2.0 - radius));
                    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0);
                    radius - outside
                }
            };
            let cover = (inside + 0.5).clamp(0.0, 1.0);
            let i = (y * out.w + x) * 4 + 3;
            out.px[i] = (f32::from(out.px[i]) * cover).round() as u8;
        }
    }
}

/// A hand frame, flipped when asked.
fn flipped(image: &Rgba) -> Rgba {
    let mut out = image.clone();
    for y in 0..image.h {
        for x in 0..image.w {
            let from = (y * image.w + x) * 4;
            let to = (y * image.w + (image.w - 1 - x)) * 4;
            out.px[to..to + 4].copy_from_slice(&image.px[from..from + 4]);
        }
    }
    out
}

/// The work one step does, in pixels touched. The helper gives a call a
/// quarter of a second and a plugin's code runs several times slower than
/// native, so a step is kept to what takes a small part of that.
pub const BUDGET: usize = 150_000;
/// A step ends after this many new colours were matched to the palette.
const MOST_MISSES: usize = 3_000;
/// The palette's colours are chosen from frames this big, however big the GIF.
const SAMPLE_SIDE: usize = 160;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Hand,
    Avatar,
    Lay,
    Done,
}

/// One frame being drawn a band of rows at a time: the hand enlarged, the
/// picture squashed under it, the hand over it.
struct Renderer {
    side: usize,
    size: f32,
    squish: f32,
    mirror: bool,
    background: Option<[u8; 3]>,
    avatar: Rgba,
    hand_src: Rgba,
    hand: Rgba,
    pub canvas: Rgba,
    i: usize,
    part: Part,
    row: usize,
    rows: (usize, usize),
}

impl Renderer {
    fn new(side: usize, options: &Options, avatar: Rgba) -> Renderer {
        Renderer {
            side,
            size: options.size,
            squish: options.squish,
            mirror: options.mirror,
            background: options.background,
            avatar,
            hand_src: Rgba::new(0, 0),
            hand: Rgba::new(side, side),
            canvas: Rgba::new(side, side),
            i: 0,
            part: Part::Done,
            row: 0,
            rows: (0, 0),
        }
    }

    fn pose(&self) -> (f32, f32, f32, f32) {
        let (x, y, w, h) = pose(self.i, self.size, self.squish);
        let s = self.side as f32;
        (x * s, y * s, w * s, h * s)
    }

    /// Starts frame `i`.
    fn begin(&mut self, i: usize) -> Result<(), String> {
        self.i = i;
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(HANDS[i]).map_err(|e| format!("the hand's frame {i}: {e}"))?;
        let (w, h) = (usize::from(decoder.width()), usize::from(decoder.height()));
        let frame = decoder.read_next_frame().map_err(|e| format!("the hand's frame {i}: {e}"))?.ok_or("the hand has no frame")?;
        let mut src = Rgba::new(w, h);
        let n = frame.buffer.len().min(w * h * 4);
        src.px[..n].copy_from_slice(&frame.buffer[..n]);
        self.hand_src = if self.mirror { flipped(&src) } else { src };
        match self.background {
            Some([r, g, b]) => self.canvas.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[r, g, b, 255])),
            None => self.canvas.px.fill(0),
        }
        self.hand.px.fill(0);
        let (_, ry, _, rh) = self.pose();
        self.rows = box_rows(ry, rh, self.side);
        if self.side <= self.hand_src.w {
            // Small: the hand is shrunk whole.
            self.hand = resize(&self.hand_src, self.side, self.side);
            self.part = Part::Avatar;
            self.row = self.rows.0;
        } else {
            self.part = Part::Hand;
            self.row = 0;
        }
        Ok(())
    }

    fn done(&self) -> bool {
        self.part == Part::Done
    }

    /// Draws bands of rows while the budget lasts.
    fn work(&mut self, budget: &mut usize) {
        while *budget > 0 && self.part != Part::Done {
            let rows = (*budget / self.side).max(1);
            match self.part {
                Part::Hand => {
                    let end = (self.row + rows).min(self.side);
                    hand_rows(&self.hand_src, &mut self.hand, self.row, end);
                    *budget = budget.saturating_sub((end - self.row) * self.side);
                    self.row = end;
                    if end == self.side {
                        self.part = Part::Avatar;
                        self.row = self.rows.0;
                    }
                }
                Part::Avatar => {
                    let end = (self.row + rows).min(self.rows.1);
                    let pose = self.pose();
                    draw_rows(&mut self.canvas, &self.avatar, pose, self.row, end);
                    *budget = budget.saturating_sub(((end - self.row) * self.side).max(1));
                    self.row = end;
                    if end >= self.rows.1 {
                        self.part = Part::Lay;
                        self.row = 0;
                    }
                }
                Part::Lay => {
                    let end = (self.row + rows).min(self.side);
                    lay_rows(&mut self.canvas, &self.hand, self.row, end);
                    *budget = budget.saturating_sub((end - self.row) * self.side);
                    self.row = end;
                    if end == self.side {
                        self.part = Part::Done;
                    }
                }
                Part::Done => {}
            }
        }
    }
}

enum Stage {
    /// The picture shrunk to what is drawn and cut to its shape, by rows.
    Prepare { out: Rgba, row: usize },
    /// A small frame drawn to choose colours from: frame 0, then the deepest press.
    Sample { renderer: Box<Renderer>, which: usize },
    /// The colours chosen, and the GIF begun.
    Quantize,
    /// Frame `i` drawn.
    Render(usize),
    /// Frame `i`'s pixels matched to the palette, from `row`.
    Map(usize, usize),
    /// Frame `i` written.
    Encode(usize),
    Finished,
}

/// A GIF in the making, a [`step`](Maker::step) at a time.
pub struct Maker {
    options: Options,
    source: Rgba,
    avatar: Rgba,
    hist: Hist,
    renderer: Option<Renderer>,
    palette: Vec<[u8; 3]>,
    lut: Vec<u16>,
    indices: Vec<u8>,
    encoder: Option<gif::Encoder<Vec<u8>>>,
    stage: Stage,
    steps: usize,
}

impl Maker {
    pub fn new(picture: Rgba, options: Options) -> Maker {
        // The picture is drawn at most as big as it gets: its box at the widest press.
        let drawn = (options.resolution as f32 * (options.size + 0.1 * options.squish)).ceil().max(1.0) as usize;
        let (w, h) = (drawn.clamp(1, picture.w), drawn.clamp(1, picture.h));
        Maker {
            options,
            stage: Stage::Prepare { out: Rgba::new(w, h), row: 0 },
            source: picture,
            avatar: Rgba::new(0, 0),
            hist: Hist::default(),
            renderer: None,
            palette: Vec::new(),
            lut: Vec::new(),
            indices: Vec::new(),
            encoder: None,
            steps: 0,
        }
    }

    /// How many steps have run.
    pub fn done(&self) -> usize {
        self.steps
    }

    /// The same picture made again with other options, from the start.
    pub fn restart(self, options: Options) -> Maker {
        Maker::new(self.source, options)
    }

    /// Does one step of the work. `Ok(None)` while there is more; the GIF's
    /// bytes when the last step is done.
    pub fn step(&mut self) -> Result<Option<Vec<u8>>, String> {
        self.steps += 1;
        let mut budget = BUDGET;
        let side = self.options.resolution;
        while budget > 0 {
            match &mut self.stage {
                Stage::Prepare { out, row } => {
                    let per_row = (self.source.w * self.source.h / out.h.max(1)).max(1);
                    let rows = (budget / per_row).max(1);
                    let end = (*row + rows).min(out.h);
                    if out.w == self.source.w && out.h == self.source.h {
                        out.px.copy_from_slice(&self.source.px);
                        *row = out.h;
                    } else {
                        shrink_rows(&self.source, out, *row, end);
                        *row = end;
                    }
                    budget = budget.saturating_sub(rows * per_row);
                    if *row >= out.h {
                        shape_rows(out, self.options.shape, 0, out.h);
                        budget = budget.saturating_sub(out.w * out.h);
                        self.avatar = std::mem::replace(out, Rgba::new(0, 0));
                        let small = SAMPLE_SIDE.min(side);
                        let drawn = (small as f32 * (self.options.size + 0.1 * self.options.squish)).ceil().max(1.0) as usize;
                        let mut renderer = Renderer::new(small, &self.options, shrink(&self.avatar, drawn, drawn));
                        renderer.begin(0)?;
                        self.stage = Stage::Sample { renderer: Box::new(renderer), which: 0 };
                    }
                }
                Stage::Sample { renderer, which } => {
                    renderer.work(&mut budget);
                    if renderer.done() {
                        self.hist.add(&renderer.canvas);
                        if *which == 0 {
                            *which = 1;
                            renderer.begin(FRAMES / 2)?;
                        } else {
                            self.stage = Stage::Quantize;
                        }
                    }
                }
                Stage::Quantize => {
                    let most = if self.options.background.is_some() { 256 } else { 255 };
                    self.palette = self.hist.palette(most);
                    if self.palette.is_empty() {
                        self.palette.push([0, 0, 0]);
                    }
                    self.hist = Hist { sums: Vec::new() };
                    self.lut = vec![u16::MAX; 1 << 16];
                    let mut flat: Vec<u8> = self.palette.iter().flatten().copied().collect();
                    flat.resize(256 * 3, 0);
                    let mut encoder = gif::Encoder::new(Vec::new(), side as u16, side as u16, &flat).map_err(|e| e.to_string())?;
                    // Plays forever, or N times in all: the loop block counts the plays
                    // after the first, and a GIF with no block plays once.
                    match self.options.loops {
                        0 => encoder.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?,
                        1 => {}
                        n => encoder.set_repeat(gif::Repeat::Finite(n - 1)).map_err(|e| e.to_string())?,
                    }
                    self.encoder = Some(encoder);
                    let avatar = std::mem::replace(&mut self.avatar, Rgba::new(0, 0));
                    let mut renderer = Renderer::new(side, &self.options, avatar);
                    renderer.begin(0)?;
                    self.renderer = Some(renderer);
                    self.indices = Vec::with_capacity(side * side);
                    self.stage = Stage::Render(0);
                    budget = budget.saturating_sub(40_000);
                }
                Stage::Render(i) => {
                    let i = *i;
                    let renderer = self.renderer.as_mut().ok_or("no frame is being drawn")?;
                    renderer.work(&mut budget);
                    if renderer.done() {
                        self.indices.clear();
                        self.stage = Stage::Map(i, 0);
                    }
                }
                Stage::Map(i, row) => {
                    let (i, from) = (*i, *row);
                    let renderer = self.renderer.as_ref().ok_or("no frame is being drawn")?;
                    let clear = self.options.background.is_none();
                    let mut misses = 0;
                    let mut y = from;
                    while y < side && misses < MOST_MISSES && budget > 0 {
                        for p in renderer.canvas.px[y * side * 4..(y + 1) * side * 4].chunks_exact(4) {
                            if clear && p[3] < 128 {
                                self.indices.push(CLEAR);
                                continue;
                            }
                            let key = (usize::from(p[0] >> 3) << 11) | (usize::from(p[1] >> 2) << 5) | usize::from(p[2] >> 3);
                            let mut found = self.lut[key];
                            if found == u16::MAX {
                                let centre = [(p[0] & 0xF8) | 4, (p[1] & 0xFC) | 2, (p[2] & 0xF8) | 4];
                                found = u16::from(nearest(&self.palette, centre));
                                self.lut[key] = found;
                                misses += 1;
                            }
                            self.indices.push(found as u8);
                        }
                        y += 1;
                        budget = budget.saturating_sub(side);
                    }
                    if misses >= MOST_MISSES {
                        budget = 0;
                    }
                    self.stage = if y >= side { Stage::Encode(i) } else { Stage::Map(i, y) };
                }
                Stage::Encode(i) => {
                    let i = *i;
                    let frame = gif::Frame {
                        delay: self.options.delay_cs,
                        dispose: gif::DisposalMethod::Background,
                        transparent: self.options.background.is_none().then_some(CLEAR),
                        width: side as u16,
                        height: side as u16,
                        buffer: Cow::Borrowed(&self.indices),
                        ..gif::Frame::default()
                    };
                    self.encoder.as_mut().ok_or("the GIF was never begun")?.write_frame(&frame).map_err(|e| e.to_string())?;
                    budget = budget.saturating_sub(side * side);
                    if i + 1 < FRAMES {
                        let renderer = self.renderer.as_mut().ok_or("no frame is being drawn")?;
                        renderer.begin(i + 1)?;
                        self.stage = Stage::Render(i + 1);
                    } else {
                        let encoder = self.encoder.take().ok_or("the GIF was never begun")?;
                        self.stage = Stage::Finished;
                        return Ok(Some(encoder.into_inner().map_err(|e| e.to_string())?));
                    }
                }
                Stage::Finished => return Err("the GIF was already made".to_owned()),
            }
        }
        Ok(None)
    }
}

/// A whole GIF at once, for tests.
pub fn make(picture: Rgba, options: Options) -> Result<Vec<u8>, String> {
    let mut maker = Maker::new(picture, options);
    loop {
        if let Some(bytes) = maker.step()? {
            return Ok(bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avatar(w: usize, h: usize) -> Rgba {
        let mut image = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                image.px[i..i + 4].copy_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 90, 255]);
            }
        }
        image
    }

    #[test]
    fn the_pose_is_vencords() {
        let (x, y, w, h) = pose(0, 0.8, 1.0);
        assert!((w - 0.8).abs() < 1e-6 && (h - 0.8).abs() < 1e-6);
        assert!((x - 0.2).abs() < 1e-6 && (y - 0.12).abs() < 1e-6);
        // The deepest press, frame 5: j = 5.
        let (_, _, w, h) = pose(5, 0.8, 1.0);
        assert!((w - 0.9).abs() < 1e-6 && (h - 0.55).abs() < 1e-6);
        // Frame 9 is as frame 1.
        assert_eq!(pose(9, 0.8, 1.0), pose(1, 0.8, 1.0));
        // No squish keeps the size.
        let (_, _, w, h) = pose(5, 0.8, 0.0);
        assert!((w - 0.8).abs() < 1e-6 && (h - 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_gif_has_ten_looping_frames_of_the_asked_size() {
        let bytes = make(avatar(40, 30), Options { resolution: 64, delay_cs: 3, ..Options::default() }).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(&bytes[..]).unwrap();
        assert_eq!((decoder.width(), decoder.height()), (64, 64));
        let mut count = 0;
        let mut see_through = false;
        while let Some(frame) = decoder.read_next_frame().unwrap() {
            assert_eq!(frame.delay, 3);
            see_through |= frame.buffer.chunks(4).any(|p| p[3] == 0);
            count += 1;
        }
        assert_eq!(count, FRAMES);
        assert!(see_through, "a clear background shows through");
        assert!(bytes.windows(11).any(|w| w == b"NETSCAPE2.0"), "plays forever by default");
    }

    #[test]
    fn loops_count_the_plays() {
        let loop_block = |loops: u16| {
            let bytes = make(avatar(20, 20), Options { resolution: 32, loops, ..Options::default() }).unwrap();
            let at = bytes.windows(11).position(|w| w == b"NETSCAPE2.0");
            at.map(|at| u16::from_le_bytes([bytes[at + 11 + 2], bytes[at + 11 + 3]]))
        };
        assert_eq!(loop_block(0), Some(0));
        assert_eq!(loop_block(1), None, "once: no block at all");
        assert_eq!(loop_block(3), Some(2), "three plays: two repeats");
    }

    #[test]
    fn a_solid_background_has_no_clear_pixel() {
        let options = Options { resolution: 48, background: Some([10, 20, 30]), ..Options::default() };
        let bytes = make(avatar(20, 20), options).unwrap();
        let mut decoder = gif::DecodeOptions::new().read_info(&bytes[..]).unwrap();
        let frame = decoder.read_next_frame().unwrap().unwrap();
        assert_eq!(frame.transparent, None);
    }

    #[test]
    fn a_circle_has_clear_corners_and_a_square_has_none() {
        let round = shaped(&avatar(32, 32), Shape::Circle);
        assert_eq!(round.at(0, 0)[3], 0);
        assert_eq!(round.at(16, 16)[3], 255);
        let rounded = shaped(&avatar(32, 32), Shape::Rounded);
        assert_eq!(rounded.at(0, 0)[3], 0);
        assert_eq!(rounded.at(16, 0)[3], 255);
        assert_eq!(shaped(&avatar(32, 32), Shape::Square), avatar(32, 32));
    }

    #[test]
    fn the_palette_keeps_few_colours_exactly_and_cuts_many() {
        let two = Rgba { w: 2, h: 1, px: vec![255, 0, 0, 255, 0, 0, 255, 255] };
        assert_eq!(palette_of(&[&two], 255).len(), 2);
        let many = avatar(200, 200);
        let palette = palette_of(&[&many], 255);
        assert!(palette.len() <= 255 && palette.len() > 100);
        assert_eq!(palette_of(&[&Rgba::new(4, 4)], 255).len(), 0, "clear pixels have no colour");
    }

    #[test]
    fn shrinking_averages_and_resizing_enlarges() {
        let mut checker = Rgba::new(2, 2);
        for (i, v) in [0u8, 255, 255, 0].iter().enumerate() {
            checker.px[i * 4..i * 4 + 4].copy_from_slice(&[*v, *v, *v, 255]);
        }
        assert_eq!(shrink(&checker, 1, 1).px, vec![127, 127, 127, 255]);
        let big = resize(&checker, 8, 8);
        assert_eq!((big.w, big.h), (8, 8));
        assert_eq!(shrink(&checker, 5, 5), checker, "never enlarges");
    }

    #[test]
    fn decodes_png_gif_and_refuses_other_files() {
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, 3, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[200, 10, 20, 255].repeat(6)).unwrap();
        }
        let image = decode(&png_bytes).unwrap();
        assert_eq!((image.w, image.h, image.at(2, 1)), (3, 2, [200, 10, 20, 255]));
        let hand = decode(HANDS[3]).unwrap();
        assert_eq!((hand.w, hand.h), (112, 112));
        assert!(hand.px.chunks(4).any(|p| p[3] == 0) && hand.px.chunks(4).any(|p| p[3] == 255));
        assert!(decode(b"not a picture at all, no").unwrap_err().contains("isn't a PNG"));
        assert!(decode(&png_bytes[..20]).is_err());
    }

    #[test]
    fn a_huge_picture_is_refused_before_it_is_read() {
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, 4000, 1000);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![7u8; 4_000_000]).unwrap();
        }
        assert!(decode(&png_bytes).unwrap_err().contains("4000 x 1000"));
    }

    #[test]
    fn decodes_jpeg_and_webp() {
        use image::{ImageEncoder, codecs};
        let mut flat = vec![0u8; 24 * 16 * 3];
        for p in flat.chunks_mut(3) {
            p.copy_from_slice(&[200, 40, 40]);
        }
        let mut jpeg = Vec::new();
        codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95).write_image(&flat, 24, 16, image::ExtendedColorType::Rgb8).unwrap();
        let image = decode(&jpeg).unwrap();
        assert_eq!((image.w, image.h), (24, 16));
        let [r, g, b, a] = image.at(12, 8);
        assert!(r > 180 && g < 70 && b < 70 && a == 255, "{r} {g} {b}");
        let mut rgba = vec![0u8; 10 * 6 * 4];
        for p in rgba.chunks_mut(4) {
            p.copy_from_slice(&[10, 200, 30, 128]);
        }
        let mut webp = Vec::new();
        codecs::webp::WebPEncoder::new_lossless(&mut webp).write_image(&rgba, 10, 6, image::ExtendedColorType::Rgba8).unwrap();
        let image = decode(&webp).unwrap();
        assert_eq!((image.w, image.h, image.at(3, 3)), (10, 6, [10, 200, 30, 128]));
        let mut plain = vec![0u8; 10 * 6 * 3];
        for p in plain.chunks_mut(3) {
            p.copy_from_slice(&[1, 2, 3]);
        }
        let mut webp = Vec::new();
        codecs::webp::WebPEncoder::new_lossless(&mut webp).write_image(&plain, 10, 6, image::ExtendedColorType::Rgb8).unwrap();
        assert_eq!(decode(&webp).unwrap().at(0, 0), [1, 2, 3, 255]);
    }

    #[test]
    fn every_hand_frame_is_there() {
        for i in 0..FRAMES {
            let hand = decode(HANDS[i]).unwrap();
            assert_eq!((hand.w, hand.h), (112, 112), "frame {i}");
        }
    }
}

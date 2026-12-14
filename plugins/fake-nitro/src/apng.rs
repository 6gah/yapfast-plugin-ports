//! The original's `sendAnimatedSticker`: an animated (APNG) sticker drawn frame
//! by frame onto a square canvas the size of the Sticker size setting (the
//! sticker scaled to fit, from the top left), each frame quantized to a palette
//! of its own and written as a GIF frame with its delay, transparency kept, the
//! GIF looping forever. APNG's blend (`source`, `over`) and dispose
//! (`none`, `background`, `previous`) work as the original's canvas does them.
//!
//! Done a few frames at a time ([`Converter::step`]), so no plugin call runs
//! long.

use std::io::Cursor;

/// One step's work: frames decoded, drawn and quantized.
pub const FRAMES_PER_STEP: usize = 6;
/// The largest side read: a canvas this size is 4 MiB, and the plugin's
/// memory (16 MiB) holds a few of them. Discord's stickers are 320 at most.
const MOST_SIDE: u32 = 1024;

/// A sticker on its way from APNG to GIF.
pub struct Converter {
    reader: png::Reader<Cursor<Vec<u8>>>,
    /// The APNG's canvas, straight RGBA.
    canvas: Vec<u8>,
    width: usize,
    height: usize,
    /// One frame's pixels as the decoder writes them.
    buf: Vec<u8>,
    /// The square GIF's side: the Sticker size setting.
    side: usize,
    encoder: Option<gif::Encoder<Vec<u8>>>,
    /// What the frame before asked done with its region once shown.
    after: Option<(Region, png::DisposeOp, Option<Vec<u8>>)>,
    frames: u32,
}

/// A frame's place on the canvas.
#[derive(Clone, Copy, Debug)]
struct Region {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Converter {
    /// Starts on `bytes`, an APNG, for a GIF `side` pixels square.
    pub fn new(bytes: Vec<u8>, side: u32) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
        let reader = decoder.read_info().map_err(|e| format!("couldn't read the sticker: {e}"))?;
        let (width, height) = (reader.info().width, reader.info().height);
        if width == 0 || height == 0 || width > MOST_SIDE || height > MOST_SIDE {
            return Err(format!("the sticker is {width}x{height}, past what it reads"));
        }
        let size = reader.output_buffer_size().ok_or("the sticker is too large")?;
        let side = side.clamp(16, MOST_SIDE) as usize;
        let mut encoder = gif::Encoder::new(Vec::new(), side as u16, side as u16, &[]).map_err(|e| e.to_string())?;
        encoder.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Converter {
            reader,
            canvas: vec![0; width as usize * height as usize * 4],
            width: width as usize,
            height: height as usize,
            buf: vec![0; size],
            side,
            encoder: Some(encoder),
            after: None,
            frames: 0,
        })
    }

    /// Does one step; the GIF's bytes once the last frame is written.
    pub fn step(&mut self) -> Result<Option<Vec<u8>>, String> {
        for _ in 0..FRAMES_PER_STEP {
            if !self.next()? {
                return self.finish().map(Some);
            }
        }
        Ok(None)
    }

    /// The GIF's bytes so far.
    pub fn written(&self) -> usize {
        self.encoder.as_ref().map_or(0, |encoder| encoder.get_ref().len())
    }

    /// The GIF, once every frame is in.
    fn finish(&mut self) -> Result<Vec<u8>, String> {
        if self.frames == 0 {
            return Err("the sticker has no frames".to_owned());
        }
        let encoder = self.encoder.take().ok_or("the GIF was already made")?;
        encoder.into_inner().map_err(|e| e.to_string())
    }

    /// Reads, draws and writes the next frame; false when there is none.
    fn next(&mut self) -> Result<bool, String> {
        let info = match self.reader.next_frame(&mut self.buf) {
            Ok(info) => info,
            Err(png::DecodingError::Parameter(_)) => return Ok(false),
            Err(e) => return Err(format!("couldn't read the sticker: {e}")),
        };
        // An APNG whose default image isn't one of its frames: skipped, as the
        // original's parser skips it. A still PNG is one frame.
        let control = match self.reader.info().frame_control() {
            Some(control) => *control,
            None if self.reader.info().animation_control().is_some() => return Ok(true),
            None => png::FrameControl {
                width: info.width,
                height: info.height,
                ..png::FrameControl::default()
            },
        };
        let rgba = to_rgba(&self.buf[..info.buffer_size()], info.color_type)?;
        let region = Region {
            x: control.x_offset as usize,
            y: control.y_offset as usize,
            w: info.width as usize,
            h: info.height as usize,
        };
        if region.x + region.w > self.width || region.y + region.h > self.height || rgba.len() != region.w * region.h * 4 {
            return Err("a frame of the sticker lies outside it".to_owned());
        }
        // What the frame before asked done once it had been shown.
        if let Some((before, dispose, saved)) = self.after.take() {
            match (dispose, saved) {
                (png::DisposeOp::Background, _) => self.clear(before),
                (png::DisposeOp::Previous, Some(saved)) => self.put(before, &saved),
                _ => {}
            }
        }
        // The first frame's `previous` is `background`, as APNG has it.
        let dispose = match control.dispose_op {
            png::DisposeOp::Previous if self.frames == 0 => png::DisposeOp::Background,
            other => other,
        };
        let saved = (dispose == png::DisposeOp::Previous).then(|| self.take(region));
        // The first frame replaces the canvas whatever its blend says.
        if control.blend_op == png::BlendOp::Source || self.frames == 0 {
            self.put(region, &rgba);
        } else {
            self.over(region, &rgba);
        }
        let mut frame_pixels = fit(&self.canvas, self.width, self.height, self.side);
        let mut frame = gif::Frame::from_rgba_speed(self.side as u16, self.side as u16, &mut frame_pixels, 10);
        frame.delay = delay_cs(control.delay_num, control.delay_den);
        frame.dispose = gif::DisposalMethod::Background;
        self.encoder.as_mut().ok_or("the GIF was already made")?.write_frame(&frame).map_err(|e| e.to_string())?;
        self.after = Some((region, dispose, saved));
        self.frames += 1;
        Ok(true)
    }

    fn rows(&self, region: Region) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (width, x) = (self.width, region.x);
        (0..region.h).map(move |row| (row, ((region.y + row) * width + x) * 4))
    }

    fn clear(&mut self, region: Region) {
        for (_, at) in self.rows(region).collect::<Vec<_>>() {
            self.canvas[at..at + region.w * 4].fill(0);
        }
    }

    fn take(&self, region: Region) -> Vec<u8> {
        let mut out = Vec::with_capacity(region.w * region.h * 4);
        for (_, at) in self.rows(region) {
            out.extend_from_slice(&self.canvas[at..at + region.w * 4]);
        }
        out
    }

    fn put(&mut self, region: Region, pixels: &[u8]) {
        let line = region.w * 4;
        for (row, at) in self.rows(region).collect::<Vec<_>>() {
            self.canvas[at..at + line].copy_from_slice(&pixels[row * line..(row + 1) * line]);
        }
    }

    /// `pixels` drawn over the canvas, as a canvas draws an image.
    fn over(&mut self, region: Region, pixels: &[u8]) {
        let line = region.w * 4;
        for (row, at) in self.rows(region).collect::<Vec<_>>() {
            let source = &pixels[row * line..(row + 1) * line];
            let target = &mut self.canvas[at..at + line];
            for (s, t) in source.chunks_exact(4).zip(target.chunks_exact_mut(4)) {
                let sa = s[3] as f32 / 255.0;
                if sa >= 1.0 {
                    t.copy_from_slice(s);
                    continue;
                }
                if sa <= 0.0 {
                    continue;
                }
                let ta = t[3] as f32 / 255.0;
                let a = sa + ta * (1.0 - sa);
                for c in 0..3 {
                    let value = (s[c] as f32 * sa + t[c] as f32 * ta * (1.0 - sa)) / a;
                    t[c] = value.round().clamp(0.0, 255.0) as u8;
                }
                t[3] = (a * 255.0).round() as u8;
            }
        }
    }
}

/// A frame's delay in GIF's hundredths of a second, from APNG's fraction of
/// one (a denominator of 0 meaning 100), as the original's milliseconds
/// rounded to tens.
pub fn delay_cs(numerator: u16, denominator: u16) -> u16 {
    let denominator = if denominator == 0 { 100 } else { denominator };
    let ms = numerator as f64 * 1000.0 / denominator as f64;
    (ms / 10.0).round().min(u16::MAX as f64) as u16
}

/// Pixels in any 8-bit colour the decoder answers, as straight RGBA.
fn to_rgba(data: &[u8], color: png::ColorType) -> Result<Vec<u8>, String> {
    Ok(match color {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::Indexed => return Err("couldn't read the sticker's palette".to_owned()),
    })
}

/// The canvas on a `side`-pixel square, scaled to fit from its top left as
/// the original's canvas scales it, sampled with its neighbours' weights
/// (alpha-weighted, so no dark fringes) as a browser draws a scaled image.
pub fn fit(canvas: &[u8], width: usize, height: usize, side: usize) -> Vec<u8> {
    let mut out = vec![0u8; side * side * 4];
    let scale = side as f32 / width.max(height) as f32;
    let (out_w, out_h) = (((width as f32 * scale).round() as usize).min(side), ((height as f32 * scale).round() as usize).min(side));
    let pixel = |x: usize, y: usize| -> [f32; 4] {
        let at = (y * width + x) * 4;
        let a = canvas[at + 3] as f32;
        [canvas[at] as f32 * a, canvas[at + 1] as f32 * a, canvas[at + 2] as f32 * a, a]
    };
    for oy in 0..out_h {
        for ox in 0..out_w {
            // The output pixel's span in the source, every source pixel in it
            // counted by how much of it falls inside.
            let (x0, x1) = (ox as f32 / scale, (ox + 1) as f32 / scale);
            let (y0, y1) = (oy as f32 / scale, (oy + 1) as f32 / scale);
            let mut sum = [0f32; 4];
            let mut weight = 0f32;
            let mut sy = y0.floor() as usize;
            while (sy as f32) < y1 && sy < height {
                let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                let mut sx = x0.floor() as usize;
                while (sx as f32) < x1 && sx < width {
                    let wx = (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                    let w = wx * wy;
                    let p = pixel(sx, sy);
                    for c in 0..4 {
                        sum[c] += p[c] * w;
                    }
                    weight += w;
                    sx += 1;
                }
                sy += 1;
            }
            if weight <= 0.0 || sum[3] <= 0.0 {
                continue;
            }
            let at = (oy * side + ox) * 4;
            for c in 0..3 {
                out[at + c] = (sum[c] / sum[3]).round().clamp(0.0, 255.0) as u8;
            }
            out[at + 3] = (sum[3] / weight).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// The whole of [`Converter`] in one go.
pub fn convert(bytes: Vec<u8>, side: u32) -> Result<Vec<u8>, String> {
    let mut converter = Converter::new(bytes, side)?;
    loop {
        if let Some(gif) = converter.step()? {
            return Ok(gif);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A two-frame APNG, 8 by 8: red, then a blue square over its top left
    /// (`over`), 100 ms and 250 ms.
    fn apng() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 8, 8);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_animated(2, 0).unwrap();
            encoder.set_frame_delay(1, 10).unwrap();
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[255, 0, 0, 255].repeat(64)).unwrap();
            writer.set_frame_delay(25, 100).unwrap();
            writer.set_frame_dimension(4, 4).unwrap();
            writer.set_frame_position(0, 0).unwrap();
            writer.set_blend_op(png::BlendOp::Over).unwrap();
            writer.write_image_data(&[0, 0, 255, 255].repeat(16)).unwrap();
            writer.finish().unwrap();
        }
        out
    }

    #[test]
    fn an_apng_becomes_a_looping_gif_of_its_frames() {
        let gif = convert(apng(), 16).unwrap();
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(Cursor::new(gif)).unwrap();
        assert_eq!((decoder.width(), decoder.height()), (16, 16), "the canvas is the setting's size");
        let mut delays = Vec::new();
        let mut last = Vec::new();
        while let Some(frame) = decoder.read_next_frame().unwrap() {
            delays.push(frame.delay);
            last = frame.buffer.to_vec();
        }
        assert_eq!(delays, [10, 25]);
        // The second frame: blue at the top left, red elsewhere.
        let at = |x: usize, y: usize| &last[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4];
        assert!(at(1, 1)[2] > 200 && at(1, 1)[0] < 50, "{:?}", at(1, 1));
        assert!(at(14, 14)[0] > 200 && at(14, 14)[2] < 50, "{:?}", at(14, 14));
    }

    #[test]
    fn delays_round_as_the_original_does() {
        assert_eq!(delay_cs(1, 10), 10);
        assert_eq!(delay_cs(33, 1000), 3);
        assert_eq!(delay_cs(5, 0), 5, "no denominator is hundredths");
    }

    #[test]
    fn a_wide_sticker_fits_from_the_top_left() {
        let canvas = [255u8, 255, 255, 255].repeat(4 * 2);
        let out = fit(&canvas, 4, 2, 4);
        assert_eq!(out[3], 255, "the top left is drawn");
        assert_eq!(out[(3 * 4) * 4 + 3], 0, "the bottom rows stay clear");
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(Converter::new(b"not a png".to_vec(), 160).is_err());
    }
}

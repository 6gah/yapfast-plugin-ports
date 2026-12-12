//! Oneko: the classic Neko cat chasing the pointer, 1:1 with oneko.js.
//!
//! A port of oneko.js (https://github.com/adryd325/oneko.js, MIT, © 2022 adryd)
//! as Vencord's oneko plugin loads it (commit c4ee663, sheet 14bab15): the same
//! sprite sheet, shipped as an asset, the same sprite coordinates, the 100 ms
//! tick, `nekoSpeed` 10, the alert before running, the idle animations with
//! the same chances and frame counts, the same 48 px distance and the same
//! starting place. Yapfast's overlay asks for frames at the pace the plugin
//! sets and draws the sheet with nearest-neighbour filtering, as oneko.js's
//! `image-rendering: pixelated` does.

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// Where each packed variant is: its atlas asset and the sheet's corner in it.
const VARIANTS: &str = include_str!("../sheets/variants.json");

/// One variant as the page shows it.
#[derive(Clone, Debug)]
pub struct Variant {
    pub key: String,
    pub name: String,
    /// The sheet's picture, as a widget names it: `asset:<path>`.
    pub src: String,
    pub origin: (u32, u32),
    /// Where it comes from, shown by the chosen one.
    pub source: String,
}

/// Every variant, by source, in the page's order.
pub fn catalogue() -> Vec<(String, Vec<Variant>)> {
    let classic = [
        ("classic.neko", "Neko", "asset:oneko.gif"),
        ("classic.tora", "Tora", "asset:sheets/tora.png"),
        ("classic.dog", "Dog", "asset:sheets/dog.png"),
        ("classic.kuroneko", "Kuroneko", "asset:sheets/kuroneko.png"),
        ("custom", "Your own", "asset:sheets/custom.png"),
    ]
    .iter()
    .map(|(key, name, src)| Variant { key: (*key).into(), name: (*name).into(), src: (*src).into(), origin: (0, 0), source: "Classic".into() })
    .collect();
    let mut out = vec![("Classic".to_owned(), classic)];
    let index: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(VARIANTS).unwrap_or_default();
    for group in index["groups"].as_array().into_iter().flatten() {
        let title = group["title"].as_str().unwrap_or_default().to_owned();
        let src = format!("asset:sheets/{}.png", group["asset"].as_str().unwrap_or_default());
        let variants = group["variants"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|variant| Variant {
                key: variant["key"].as_str().unwrap_or_default().into(),
                name: variant["name"].as_str().unwrap_or_default().into(),
                src: src.clone(),
                origin: (variant["at"][0].as_u64().unwrap_or(0) as u32, variant["at"][1].as_u64().unwrap_or(0) as u32),
                source: title.clone(),
            })
            .collect();
        out.push((title, variants));
    }
    out
}

/// The atlas and the corner of the variant `key` (`group.name`).
pub fn packed(key: &str) -> Option<(String, u32, u32)> {
    let index: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(VARIANTS).ok()?;
    for group in index["groups"].as_array()? {
        for variant in group["variants"].as_array()? {
            if variant["key"] == key {
                let at = &variant["at"];
                return Some((group["asset"].as_str()?.to_owned(), at[0].as_u64()? as u32, at[1].as_u64()? as u32));
            }
        }
    }
    None
}
/// oneko.js's tick: a frame runs once more than 100 ms passed, ten a second;
/// Fps (CursorBuddy's Framerate) changes how many.
fn tick_ms(fps: i64) -> u64 {
    1000 / fps.clamp(1, 60) as u64
}

/// oneko.js's `spriteSets`, as its `background-position` offsets in cells.
fn sprites(name: &str) -> &'static [(i32, i32)] {
    match name {
        "idle" => &[(-3, -3)],
        "alert" => &[(-7, -3)],
        "scratchSelf" => &[(-5, 0), (-6, 0), (-7, 0)],
        "scratchWallN" => &[(0, 0), (0, -1)],
        "scratchWallS" => &[(-7, -1), (-6, -2)],
        "scratchWallE" => &[(-2, -2), (-2, -3)],
        "scratchWallW" => &[(-4, 0), (-4, -1)],
        "tired" => &[(-3, -2)],
        "sleeping" => &[(-2, 0), (-2, -1)],
        "N" => &[(-1, -2), (-1, -3)],
        "NE" => &[(0, -2), (0, -3)],
        "E" => &[(-3, 0), (-3, -1)],
        "SE" => &[(-5, -1), (-5, -2)],
        "S" => &[(-6, -3), (-7, -2)],
        "SW" => &[(-5, -3), (-6, -1)],
        "W" => &[(-4, -2), (-4, -3)],
        "NW" => &[(-1, 0), (-1, -1)],
        _ => &[(-3, -3)],
    }
}

/// `Math.random()`, from a small xorshift seeded by the clock.
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed | 1)
    }

    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// oneko.js's state, field for field.
#[derive(Clone, Debug)]
pub struct Neko {
    pub x: f64,
    pub y: f64,
    pub mouse_x: f64,
    pub mouse_y: f64,
    pub frame_count: u64,
    pub idle_time: i64,
    pub idle_animation: Option<&'static str>,
    pub idle_animation_frame: u64,
    /// The sprite shown, as a cell offset.
    pub sprite: (i32, i32),
    pub speed: f64,
    pub random: Random,
}

impl Neko {
    pub fn new(seed: u64, speed: f64) -> Self {
        Neko {
            x: 32.0,
            y: 32.0,
            mouse_x: 0.0,
            mouse_y: 0.0,
            frame_count: 0,
            idle_time: 0,
            idle_animation: None,
            idle_animation_frame: 0,
            // Before its first frame oneko.js has set no background
            // position, so the sheet's first cell shows for that moment.
            sprite: (0, 0),
            speed,
            random: Random::new(seed),
        }
    }

    fn set_sprite(&mut self, name: &str, frame: u64) {
        let set = sprites(name);
        self.sprite = set[(frame % set.len() as u64) as usize];
    }

    fn reset_idle_animation(&mut self) {
        self.idle_animation = None;
        self.idle_animation_frame = 0;
    }

    fn idle(&mut self, width: f64, height: f64) {
        self.idle_time += 1;
        // every ~ 20 seconds
        if self.idle_time > 10 && (self.random.next() * 200.0).floor() == 0.0 && self.idle_animation.is_none() {
            let mut available = vec!["sleeping", "scratchSelf"];
            if self.x < 32.0 {
                available.push("scratchWallW");
            }
            if self.y < 32.0 {
                available.push("scratchWallN");
            }
            if self.x > width - 32.0 {
                available.push("scratchWallE");
            }
            if self.y > height - 32.0 {
                available.push("scratchWallS");
            }
            let pick = (self.random.next() * available.len() as f64).floor() as usize;
            self.idle_animation = Some(available[pick.min(available.len() - 1)]);
        }
        match self.idle_animation {
            Some("sleeping") => {
                if self.idle_animation_frame < 8 {
                    self.set_sprite("tired", 0);
                } else {
                    self.set_sprite("sleeping", self.idle_animation_frame / 4);
                    if self.idle_animation_frame > 192 {
                        self.reset_idle_animation();
                    }
                }
            }
            Some(animation) => {
                self.set_sprite(animation, self.idle_animation_frame);
                if self.idle_animation_frame > 9 {
                    self.reset_idle_animation();
                }
            }
            None => {
                self.set_sprite("idle", 0);
                return;
            }
        }
        self.idle_animation_frame += 1;
    }

    /// oneko.js's `frame()`.
    pub fn frame(&mut self, width: f64, height: f64) {
        self.frame_count += 1;
        let diff_x = self.x - self.mouse_x;
        let diff_y = self.y - self.mouse_y;
        let distance = (diff_x * diff_x + diff_y * diff_y).sqrt();

        if distance < self.speed || distance < 48.0 {
            self.idle(width, height);
            return;
        }

        self.idle_animation = None;
        self.idle_animation_frame = 0;

        if self.idle_time > 1 {
            self.set_sprite("alert", 0);
            // count down after being alerted before moving
            self.idle_time = self.idle_time.min(7);
            self.idle_time -= 1;
            return;
        }

        let mut direction = String::new();
        if diff_y / distance > 0.5 {
            direction.push('N');
        }
        if diff_y / distance < -0.5 {
            direction.push('S');
        }
        if diff_x / distance > 0.5 {
            direction.push('W');
        }
        if diff_x / distance < -0.5 {
            direction.push('E');
        }
        let frame = self.frame_count;
        self.set_sprite(&direction, frame);

        self.x -= (diff_x / distance) * self.speed;
        self.y -= (diff_y / distance) * self.speed;

        self.x = self.x.max(16.0).min(width - 16.0);
        self.y = self.y.max(16.0).min(height - 16.0);
    }

    /// Asleep and nothing to wake it: the one state where nothing changes
    /// but the sleeping sprite every 400 ms.
    pub fn asleep(&self) -> bool {
        self.idle_animation == Some("sleeping") && self.idle_animation_frame >= 8
    }
}

/// A sheet's size from its header: PNG's IHDR or GIF's logical screen.
pub fn sheet_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() >= 24 {
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some((width, height));
    }
    if (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) && bytes.len() >= 10 {
        let width = u16::from_le_bytes([bytes[6], bytes[7]]) as u32;
        let height = u16::from_le_bytes([bytes[8], bytes[9]]) as u32;
        return Some((width, height));
    }
    None
}

#[derive(Default)]
struct Oneko {
    host: Host,
    /// The sheet asset drawn, checked, and the sheet's corner in it.
    sheet: String,
    origin: (u32, u32),
    /// The source the page shows, once the person picked one.
    group: Option<String>,
    search: String,
    neko: Option<Neko>,
    /// When the next tick is due; `None` before the first frame.
    due_ms: Option<u64>,
    /// The recoloured sheet Yapfast holds: what it was made from (sheet,
    /// corner, fur, outline) and its `held:<n>` name.
    held: Option<(String, String)>,
    /// The recolouring asked for and not answered yet.
    wanted: Option<String>,
}

/// CursorBuddy's colours as `#rrggbb`, its white and black when unset.
pub fn rgb(hex: &str) -> Option<[u8; 3]> {
    let hex = ui::hex_colour(hex)?;
    let n = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// The variant's 256 x 128 sheet cut from its picture (PNG or GIF) at
/// `origin`, recoloured as CursorBuddy's oneko.js does: every pure white
/// pixel takes the fur colour, every pure black one the outline's.
pub fn recoloured(bytes: &[u8], origin: (u32, u32), fur: [u8; 3], outline: [u8; 3]) -> Option<Vec<u8>> {
    let mut sheet = yapfast_pdk::image::Image::new(256, 128);
    let mut put = |x: u32, y: u32, [r, g, b, a]: [u8; 4]| {
        let (Some(x), Some(y)) = (x.checked_sub(origin.0), y.checked_sub(origin.1)) else { return };
        if x >= 256 || y >= 128 {
            return;
        }
        let [r, g, b] = match [r, g, b] {
            [255, 255, 255] => fur,
            [0, 0, 0] => outline,
            same => same,
        };
        sheet.set(x as u16, y as u16, [r, g, b, a]);
    };
    if bytes.starts_with(b"GIF") {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes).ok()?;
        let frame = decoder.read_next_frame().ok()??;
        let (left, top, width) = (u32::from(frame.left), u32::from(frame.top), u32::from(frame.width));
        for (i, pixel) in frame.buffer.chunks_exact(4).enumerate() {
            let i = i as u32;
            put(left + i % width, top + i / width, [pixel[0], pixel[1], pixel[2], pixel[3]]);
        }
    } else {
        // Row by row, keeping only the variant's rows: an atlas whole would
        // not fit the plugin's memory.
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let (colour, _) = reader.output_color_type();
        let mut y = 0;
        while let Some(row) = reader.next_row().ok()? {
            if y >= origin.1 + 128 {
                break;
            }
            if y >= origin.1 {
                let data = row.data();
                let pixels: Vec<[u8; 4]> = match colour {
                    png::ColorType::Rgba => data.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect(),
                    png::ColorType::Rgb => data.chunks_exact(3).map(|p| [p[0], p[1], p[2], 255]).collect(),
                    png::ColorType::GrayscaleAlpha => data.chunks_exact(2).map(|p| [p[0], p[0], p[0], p[1]]).collect(),
                    png::ColorType::Grayscale => data.iter().map(|&v| [v, v, v, 255]).collect(),
                    png::ColorType::Indexed => return None,
                };
                for (x, pixel) in pixels.into_iter().enumerate().skip(origin.0 as usize).take(256) {
                    put(x as u32, y, pixel);
                }
            }
            y += 1;
        }
    }
    yapfast_pdk::image::png(&sheet).ok()
}

impl Oneko {
    /// The variant's sheet; a custom one only when it is 256 x 128, as
    /// oneko.gif is, or every frame would be read from the wrong place.
    /// Size, speed, Fps and petting are settings: the page's cells for them
    /// carry their keys as ids, so Yapfast saves them as settings itself.
    fn size(&self) -> i64 {
        self.host.integer("size").clamp(16, 128)
    }

    fn speed(&self) -> i64 {
        self.host.integer("speed").clamp(1, 100)
    }

    fn fps(&self) -> i64 {
        self.host.integer("fps").clamp(1, 60)
    }

    fn pet(&self) -> bool {
        self.host.boolean("pet")
    }

    /// The variant chosen on the page, kept in storage.
    fn chosen(&self) -> String {
        self.host.get::<String>("picked").unwrap_or_else(|| "classic.neko".to_owned())
    }

    /// The chosen sheet, recoloured when Fur Color or Outline Color is set.
    fn choose_sheet(&mut self) {
        self.base_sheet();
        self.recolour();
    }

    /// CursorBuddy's Fur Color and Outline Color: the sheet's variant is
    /// recoloured in the plugin and handed to Yapfast (`overlay.picture`); the
    /// asset itself is drawn when both are the original's white and black.
    fn recolour(&mut self) {
        let fur = rgb(&self.host.string("fur_color")).unwrap_or([255, 255, 255]);
        let outline = rgb(&self.host.string("outline_color")).unwrap_or([0, 0, 0]);
        if fur == [255, 255, 255] && outline == [0, 0, 0] {
            self.wanted = None;
            return;
        }
        let made_from = format!("{}|{}|{}|{fur:?}|{outline:?}", self.sheet, self.origin.0, self.origin.1);
        if let Some((from, image)) = &self.held
            && *from == made_from
        {
            self.sheet = image.clone();
            self.origin = (0, 0);
            return;
        }
        self.wanted = Some(made_from.clone());
        let sheet = self.sheet.clone();
        if let Some(answer) = self.host.ask(method::ASSETS_GET, json!({ "name": sheet }), &format!("sheet:{made_from}")) {
            self.reply(&format!("sheet:{made_from}"), answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        let HostReturn::Ok(value) = answer else { return };
        if let Some(made_from) = tag.strip_prefix("sheet:") {
            if self.wanted.as_deref() != Some(made_from) {
                return;
            }
            let fur = rgb(&self.host.string("fur_color")).unwrap_or([255, 255, 255]);
            let outline = rgb(&self.host.string("outline_color")).unwrap_or([0, 0, 0]);
            let Some(bytes) = value["bytes_base64"].as_str().and_then(yapfast_pdk::wire::base64::decode) else { return };
            let mut parts = made_from.split('|').skip(1).map(|n| n.parse::<u32>().unwrap_or(0));
            let origin = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            let Some(png) = recoloured(&bytes, origin, fur, outline) else {
                ui::toast("Couldn't recolour this sheet; showing its own colours");
                return;
            };
            let payload = json!({ "bytes_base64": yapfast_pdk::wire::base64::encode(&png) });
            let tag = format!("held:{made_from}");
            if let Some(answer) = self.host.ask(method::OVERLAY_PICTURE, payload, &tag) {
                self.reply(&tag, answer);
            }
        } else if let Some(made_from) = tag.strip_prefix("held:") {
            let Some(image) = value["image"].as_str() else { return };
            self.held = Some((made_from.to_owned(), image.to_owned()));
            if self.wanted.as_deref() == Some(made_from) {
                self.wanted = None;
                self.sheet = image.to_owned();
                self.origin = (0, 0);
                self.draw();
            }
        }
    }

    fn base_sheet(&mut self) {
        self.origin = (0, 0);
        let key = self.chosen();
        if let Some((asset, x, y)) = packed(&key) {
            self.sheet = asset;
            self.origin = (x, y);
            return;
        }
        let variant = key.strip_prefix("classic.").unwrap_or(&key).to_owned();
        self.sheet = match variant.as_str() {
            "tora" | "dog" | "kuroneko" => variant,
            "custom" => {
                let size = match self.host.ask(method::ASSETS_GET, json!({ "name": "custom" }), "custom") {
                    Some(yapfast_pdk::call::HostReturn::Ok(asset)) => asset["bytes_base64"]
                        .as_str()
                        .and_then(yapfast_pdk::wire::base64::decode)
                        .and_then(|bytes| sheet_size(&bytes)),
                    _ => None,
                };
                if size == Some((256, 128)) {
                    "custom".to_owned()
                } else {
                    kit::ui::toast(&format!(
                        "Couldn't use sheets/custom.png: it has to be a 256 x 128 PNG or GIF in oneko.gif's layout{}; showing the classic cat",
                        size.map(|(w, h)| format!(", and it is {w} x {h}")).unwrap_or_default()
                    ));
                    "neko".to_owned()
                }
            }
            _ => "neko".to_owned(),
        };
    }

    /// The settings page: the chosen cat large, the controls in one row,
    /// search, a tab per source, and a tile per variant: its sitting frame
    /// cropped from its sheet, pixel-sharp at twice its size, its name under
    /// it, a ring on the chosen one and the run frame under the pointer.
    fn draw_page(&self) {
        let groups = catalogue();
        let chosen = self.chosen();
        let found = groups.iter().flat_map(|(_, variants)| variants.iter()).find(|variant| variant.key == chosen);
        let chosen_group = groups
            .iter()
            .find(|(_, variants)| variants.iter().any(|variant| variant.key == chosen))
            .map(|(title, _)| title.clone())
            .unwrap_or_else(|| "Classic".into());
        let shown_group = self.group.clone().unwrap_or(chosen_group);
        let cell = |x: u32, y: u32| [x * 32, y * 32, 32, 32];
        let crop = |variant: &Variant, (x, y): (u32, u32)| {
            let [cx, cy, w, h] = cell(x, y);
            json!([variant.origin.0 + cx, variant.origin.1 + cy, w, h])
        };
        let tile = |variant: &Variant| {
            json!({ "kind": "tile", "id": format!("pick.{}", variant.key), "src": variant.src, "text": variant.name,
                "crop": crop(variant, (3, 3)), "hover_crop": crop(variant, (3, 0)), "pixelated": true,
                "width": 80, "selected": variant.key == chosen })
        };
        let mut rows = Vec::new();
        if let Some(variant) = found {
            rows.push(ui::row([
                // ylint-ok the chosen cat's sprite at its drawn size (3x its 32 px frame), as the cat is meant to be seen
                json!({ "kind": "image", "src": variant.src, "crop": crop(variant, (7, 3)), "pixelated": true, "width": 96, "height": 96, "text": variant.name }),
                ui::heading(&format!("Chosen: {}", variant.name)),
                ui::muted(&variant.source),
            ]));
        }
        // Vencord's own setting rows: the name, what it does under it, the control at the end.
        rows.push(ui::row([ui::setting(
            "Size",
            "Size in pixels. 32 is the original; other sizes scale its pixels without smoothing.",
            ui::number("size", "", self.size() as f64, 16.0, 128.0, 8.0),
        )]));
        rows.push(ui::row([ui::setting(
            "Speed",
            "Pixels a tick. 10 is the original (nekoSpeed).",
            ui::number("speed", "", self.speed() as f64, 1.0, 100.0, 1.0),
        )]));
        rows.push(ui::row([ui::setting(
            "Fps",
            "Framerate of your buddy: ticks a second. 10 is oneko.js's pace; Equicord's CursorBuddy starts at 24.",
            ui::number("fps", "", self.fps() as f64, 1.0, 60.0, 1.0),
        )]));
        rows.push(ui::row([ui::color_setting("Fur Color", "Fur hex color for Oneko", "colour.fur", &self.host.string("fur_color"))]));
        rows.push(ui::row([ui::color_setting("Outline Color", "Outline hex color for Oneko", "colour.outline", &self.host.string("outline_color"))]));
        rows.push(ui::row([ui::switch("pet", "Petting", "It can be petted: it takes clicks on itself.", self.pet())]));
        let total: usize = groups.iter().map(|(_, variants)| variants.len()).sum();
        rows.push(ui::row([ui::input("search", &format!("Search {total} sheets"), &self.search)]));
        let search = self.search.trim().to_lowercase();
        // Seven tiles a row, 80 px each: the 32 px frame at exactly twice its size.
        let tiles = |rows: &mut Vec<yapfast_pdk::json::Value>, shown: &[&Variant]| {
            for chunk in shown.chunks(28) {
                rows.push(ui::row([ui::grid(7, chunk.iter().map(|variant| tile(variant)))]));
            }
        };
        if search.is_empty() {
            let titles: Vec<&str> = groups.iter().map(|(title, _)| title.as_str()).collect();
            rows.push(ui::row([json!({ "kind": "select", "id": "group", "options": titles, "value": shown_group })]));
            let shown: Vec<&Variant> = groups.iter().filter(|(title, _)| *title == shown_group).flat_map(|(_, variants)| variants.iter()).collect();
            tiles(&mut rows, &shown);
        } else {
            // Found ones under their source's name, so two of one name tell apart.
            let mut any = false;
            for (title, variants) in &groups {
                let shown: Vec<&Variant> = variants.iter().filter(|variant| variant.name.to_lowercase().contains(&search)).collect();
                if !shown.is_empty() {
                    any = true;
                    rows.push(ui::row([ui::caption(title)]));
                    tiles(&mut rows, &shown);
                }
            }
            if !any {
                rows.push(ui::row([ui::empty_state("search", "No sheet is called that", "Try another name.")]));
            }
        }
        rows.push(ui::row([ui::muted("Each sheet's source and licence: sheets/LICENSE-sheets.txt in the plugin. Your own sheet: replace sheets/custom.png with a 256 x 128 PNG in the same layout.")]));
        ui::set_slot("settings.page", ui::tree(rows));
    }

    fn draw(&self) {
        let Some(neko) = &self.neko else { return };
        let size = self.size() as f64;
        // Asleep with the pointer still, the cat changes sprite every fourth
        // tick, so half the frames show every change and still notice the
        // pointer; everywhere else it is a frame a tick (oneko.js's 10).
        let fps = if neko.asleep() { (self.fps() / 2).max(1) } else { self.fps() };
        let sprite = json!({
            "id": "neko", "image": self.sheet,
            "x": neko.x - size / 2.0, "y": neko.y - size / 2.0,
            "width": size, "height": size,
            "crop": [self.origin.0 as i32 - neko.sprite.0 * 32, self.origin.1 as i32 - neko.sprite.1 * 32, 32, 32],
            "clickable": self.pet(),
        });
        kit::post(method::OVERLAY_SET, json!({ "sprites": [sprite], "fps": fps }));
    }
}

impl Plugin for Oneko {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // Earlier versions kept the page's size, speed and petting in storage
        // as well, and that copy won over the setting: moved into the setting
        // once (when the setting is still at its default) and dropped.
        for key in ["size", "speed", "pet"] {
            if let Some(kept) = self.host.get::<Value>(key).filter(|kept| !kept.is_null()) {
                if self.host.setting(key).as_ref() == self.host.default_of(key) {
                    self.host.set(key, kept);
                }
                self.host.remove(key);
            }
        }
        self.choose_sheet();
        self.draw_page();
        let now = kit::now_ms();
        self.neko = Some(Neko::new(now, self.speed() as f64));
        self.draw();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
        if touched {
            self.choose_sheet();
            self.draw_page();
            let speed = self.speed() as f64;
            if let Some(neko) = self.neko.as_mut() {
                neko.speed = speed;
            }
            self.draw();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        match input {
            Input::OverlayFrame { at_ms, pointer, width, height } => {
                let tick = tick_ms(self.fps());
                let Some(neko) = self.neko.as_mut() else { return };
                // The last place the pointer was, as oneko.js keeps its last mousemove.
                if let Some((x, y)) = pointer {
                    neko.mouse_x = x as f64;
                    neko.mouse_y = y as f64;
                }
                // The first frame only starts the clock, as oneko.js's first
                // animation frame does.
                let mut due = self.due_ms.unwrap_or(at_ms + tick);
                // One tick per 100 ms that passed, as oneko.js's frame runs;
                // at 5 frames a second asleep that is two ticks a frame.
                let mut ticks = 0;
                while at_ms >= due && ticks < 10 {
                    neko.frame(width as f64, height as f64);
                    due += tick;
                    ticks += 1;
                }
                if at_ms >= due {
                    due = at_ms + tick;
                }
                self.due_ms = Some(due);
                self.draw();
            }
            Input::Widget { slot, id, value, .. } if slot == "settings.page" => {
                match id.as_str() {
                    "group" => self.group = Some(value),
                    // Yapfast saves a cell named by a setting's key itself and
                    // says so as a change; one that reaches the plugin anyway
                    // is written as the setting, never kept apart.
                    "size" | "speed" | "fps" => {
                        if let Ok(number) = value.trim().parse::<f64>() {
                            self.host.set(&id, number.round() as i64);
                            let speed = self.speed() as f64;
                            if let Some(neko) = self.neko.as_mut() {
                                neko.speed = speed;
                            }
                            self.draw();
                        }
                    }
                    "pet" => {
                        self.host.set("pet", value == "true");
                        self.draw();
                    }
                    "colour.fur" | "colour.outline" => {
                        if let Some(colour) = ui::hex_colour(&value) {
                            let key = if id == "colour.fur" { "fur_color" } else { "outline_color" };
                            self.host.set(key, colour);
                            self.choose_sheet();
                            self.draw();
                        }
                    }
                    "search" => self.search = value,
                    _ => {
                        if let Some(key) = id.strip_prefix("pick.") {
                            self.host.put("picked", &key.to_owned());
                            self.choose_sheet();
                            self.draw();
                        }
                    }
                }
                self.draw_page();
            }
            Input::OverlayClick { .. } => {
                // Petting wakes it, as the pet-the-cat fork of oneko.js does.
                if let Some(neko) = self.neko.as_mut() {
                    neko.reset_idle_animation();
                    neko.idle_time = 0;
                    neko.set_sprite("alert", 0);
                }
                self.draw();
            }
            _ => {}
        }
    }
}

yapfast_plugin!(Oneko);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_where_oneko_js_starts_and_runs_like_it() {
        let mut neko = Neko::new(1, 10.0);
        assert_eq!((neko.x, neko.y), (32.0, 32.0));
        assert_eq!(neko.sprite, (0, 0), "no sprite set yet");
        neko.frame(1000.0, 800.0);
        assert_eq!(neko.sprite, (-3, -3), "idle at the corner, the mouse at 0,0");
        // Far away after idling: alert first, counting down, then running.
        neko.idle_time = 5;
        neko.mouse_x = 500.0;
        neko.mouse_y = 32.0;
        neko.frame(1000.0, 800.0);
        assert_eq!(neko.sprite, (-7, -3), "alert");
        while neko.idle_time > 1 {
            neko.frame(1000.0, 800.0);
        }
        let x = neko.x;
        neko.frame(1000.0, 800.0);
        assert_eq!(neko.x, x + 10.0, "nekoSpeed");
        assert!(sprites("E").contains(&neko.sprite));
    }

    #[test]
    fn every_packed_variant_is_found() {
        let index: yapfast_pdk::json::Value = yapfast_pdk::json::from_str(VARIANTS).unwrap();
        let mut count = 0;
        for group in index["groups"].as_array().unwrap() {
            for variant in group["variants"].as_array().unwrap() {
                assert!(packed(variant["key"].as_str().unwrap()).is_some());
                count += 1;
            }
        }
        assert_eq!(count, 62);
    }

    #[test]
    fn recolouring_takes_white_to_fur_and_black_to_outline() {
        let read = |png: &[u8]| {
            let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
            let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
            reader.next_frame(&mut buffer).unwrap();
            assert_eq!((reader.info().width, reader.info().height), (256, 128));
            buffer
        };
        let has = |rgba: &[u8], rgb: [u8; 3]| rgba.chunks_exact(4).any(|p| p[3] > 0 && p[..3] == rgb);
        // oneko.gif: its white fur and black outline both change.
        let gif = recoloured(include_bytes!("../oneko.gif"), (0, 0), [255, 0, 0], [0, 0, 255]).expect("the gif");
        let pixels = read(&gif);
        assert!(has(&pixels, [255, 0, 0]) && has(&pixels, [0, 0, 255]));
        assert!(!has(&pixels, [255, 255, 255]) && !has(&pixels, [0, 0, 0]));
        // A packed variant is cut from its atlas at its corner.
        let (asset, x, y) = packed("nekots.tabby").unwrap();
        assert!(asset.starts_with("atlas-"));
        let atlas = std::fs::read(format!("{}/sheets/{asset}.png", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let cut = recoloured(&atlas, (x, y), [1, 2, 3], [4, 5, 6]).expect("the atlas");
        assert!(read(&cut).chunks_exact(4).any(|p| p[3] > 0), "something of the sheet is there");
        assert_eq!(rgb("#FFa500"), Some([255, 165, 0]));
        assert_eq!(rgb("nope"), None);
    }

    #[test]
    fn sheet_sizes() {
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0, 0, 0, 13], b"IHDR", &256u32.to_be_bytes(), &128u32.to_be_bytes()].concat();
        assert_eq!(sheet_size(&png), Some((256, 128)));
        assert_eq!(sheet_size(b"GIF89a\x00\x01\x80\x00"), Some((256, 128)));
        assert_eq!(sheet_size(b"nope"), None);
    }

    #[test]
    fn idles_into_its_animations() {
        let mut neko = Neko::new(42, 10.0);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..20_000 {
            neko.frame(1000.0, 800.0);
            if let Some(name) = neko.idle_animation {
                seen.insert(name);
            }
        }
        assert!(seen.contains("sleeping") && seen.contains("scratchSelf"), "{seen:?}");
    }
}

/// The pointer path the recording and the browser comparison both use: still
/// near the corner, then a move the cat runs to, then still.
#[cfg(test)]
pub fn script(tick: u64) -> (f64, f64) {
    if tick < 6 { (20.0, 20.0) } else { (330.0, 240.0) }
}

#[cfg(test)]
mod seed {
    use super::*;

    /// Finds a clock seed whose cat falls asleep soon after it stops, for a
    /// short recording: `cargo test -p oneko seed -- --ignored --nocapture`.
    #[test]
    #[ignore = "a search, not a check"]
    fn seed() {
        for seed in 1_767_225_600_000u64..1_767_225_700_000 {
            let mut neko = Neko::new(seed, 10.0);
            let mut slept = None;
            for tick in 1..120 {
                let (x, y) = script(tick);
                neko.mouse_x = x;
                neko.mouse_y = y;
                neko.frame(1240.0, 800.0);
                if neko.idle_animation == Some("sleeping") {
                    slept = Some(tick);
                    break;
                }
            }
            if let Some(tick) = slept.filter(|tick| (55..62).contains(tick)) {
                println!("SEED {seed} sleeps from tick {tick}");
                return;
            }
        }
    }
}

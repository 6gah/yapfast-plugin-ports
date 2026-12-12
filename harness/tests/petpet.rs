//! PetPet in the helper: /petpet and the menu rows find a picture (an avatar,
//! a link, a message's file, the last picture), make the GIF a step at a
//! time in the module, and send or save it; every setting changes the GIF.
use std::io::Cursor;
use std::time::Instant;

use image::AnimationDecoder;
use ports_harness::{Fake, base64, denied, ok};
use serde_json::{Value, json};

const ROOM: &str = "discord:1:2";
const AVATAR: &str = "https://cdn.discordapp.com/avatars/42/abc.png?size=128";

/// A PNG of a round, shaded face on a dark ground: something to pet.
fn face(side: u32, alpha_corners: bool) -> Vec<u8> {
    let mut img = image::RgbaImage::new(side, side);
    let c = side as f32 / 2.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (dx, dy) = (x as f32 - c, y as f32 - c);
        let d = (dx * dx + dy * dy).sqrt() / c;
        *p = if alpha_corners && d > 1.0 {
            image::Rgba([0, 0, 0, 0])
        } else if d < 0.18 && (dx.abs() - c * 0.35).abs() < c * 0.1 && dy < 0.0 {
            image::Rgba([20, 20, 30, 255])
        } else {
            image::Rgba([(240.0 - d * 90.0) as u8, (190.0 - d * 60.0) as u8, (70.0 + d * 120.0) as u8, 255])
        };
    }
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

/// Noise a GIF can't squeeze: a big picture that makes a big GIF.
fn noise(side: u32) -> Vec<u8> {
    let mut img = image::RgbaImage::new(side, side);
    let mut seed = 0x1234_5678u32;
    for p in img.pixels_mut() {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *p = image::Rgba([(seed >> 8) as u8, (seed >> 16) as u8, (seed >> 24) as u8, 255]);
    }
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn fake_with(png: Vec<u8>) -> Fake {
    let encoded = base64(&png);
    Fake::new("petpet")
        .answer("people.get", |p| ok(json!({ "id": p["person"], "name": "Ada", "avatar": AVATAR })))
        .answer("account.me", |_| ok(json!({ "id": "7", "name": "me", "avatar": "https://cdn.discordapp.com/avatars/7/me.png" })))
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM })))
        .answer("media.get", move |_| ok(json!({ "bytes": 1, "bytes_base64": encoded })))
        .start()
}

/// Ticks the plugin's step timer until it asks to send (or save), and says how long the
/// slowest step took.
fn work(fake: &mut Fake, wanted: &str) -> u128 {
    let mut slowest = 0;
    for _ in 0..150 {
        if !fake.waiting(wanted).is_empty() {
            return slowest;
        }
        let at = Instant::now();
        fake.tick("step");
        let took = at.elapsed().as_millis();
        if std::env::var_os("PETPET_TIMES").is_some() {
            eprintln!("step took {took} ms");
        }
        slowest = slowest.max(took);
    }
    panic!("never reached {wanted}; the calls were {:?}, toasts {:?}, faults {:?}, logs {:?}", fake.methods(), fake.toasts, fake.faults, fake.logs);
}

fn bytes_of(attach: &Value) -> Vec<u8> {
    let text = attach["attachments"][0]["bytes_base64"].as_str().expect("a file");
    decode64(text)
}

fn decode64(text: &str) -> Vec<u8> {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|c| *c != b'=') {
        acc = (acc << 6) | A.iter().position(|a| *a == c).expect("base64") as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

struct Seen {
    side: u32,
    frames: usize,
    delays: Vec<u32>,
    corner_clear: bool,
    middle: [u8; 4],
    loops: Option<u16>,
}

fn look(gif: &[u8]) -> Seen {
    let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(gif)).expect("a GIF");
    let frames = decoder.into_frames().collect_frames().expect("frames");
    let first = frames[0].buffer();
    let at = gif.windows(11).position(|w| w == b"NETSCAPE2.0");
    Seen {
        side: first.width(),
        frames: frames.len(),
        delays: frames.iter().map(|f| f.delay().numer_denom_ms().0 / f.delay().numer_denom_ms().1).collect(),
        corner_clear: first.get_pixel(0, 0)[3] == 0,
        middle: first.get_pixel(first.width() / 2, first.height() * 2 / 3).0,
        loops: at.map(|at| u16::from_le_bytes([gif[at + 13], gif[at + 14]])),
    }
}

fn save_sample(name: &str, gif: &[u8]) {
    if let Some(dir) = std::env::var_os("PETPET_REFS") {
        std::fs::write(std::path::Path::new(&dir).join(name), gif).unwrap();
    }
}

#[test]
fn a_user_is_petted_and_the_gif_is_sent() {
    let mut fake = fake_with(face(128, true));
    let started = fake.command("petpet", json!({ "user": "42" }));
    assert_eq!(started, json!("none"));
    // The avatar was looked up by person, then read from Yapfast's picture store.
    assert_eq!(fake.last("people.get"), json!({ "person": "42" }));
    assert_eq!(fake.last("media.get"), json!({ "url": AVATAR }));
    assert!(fake.toasts.iter().any(|t| t == "Making your petpet…"));
    assert!(fake.called_with("messages.attach").is_empty(), "nothing is sent until it is made");
    let slowest = work(&mut fake, "messages.attach");
    eprintln!("slowest step at 128 px: {slowest} ms");
    let sent = fake.finish("messages.attach", ok(json!(true)));
    assert_eq!(sent["room"], ROOM);
    assert_eq!(sent["body"], "");
    assert_eq!(sent["attachments"][0]["name"], "petpet.gif");
    assert!(sent["attachments"][0].get("spoiler").is_none());
    let gif = bytes_of(&sent);
    let seen = look(&gif);
    assert_eq!((seen.side, seen.frames), (128, 10));
    assert!(seen.delays.iter().all(|d| *d == 20), "{:?}", seen.delays);
    assert_eq!(seen.loops, Some(0), "forever");
    assert!(seen.corner_clear, "the corner is clear: Vencord's GIFs are see-through");
    // The face is under the hand, nowhere near the white of an empty frame.
    assert!(seen.middle[3] == 255 && seen.middle[0] > 150, "{:?}", seen.middle);
    assert!(gif.len() < 200_000, "{} bytes", gif.len());
    save_sample("petpet-sample.gif", &gif);
    // Nothing else was said.
    assert!(fake.called_with("messages.send").is_empty());
    assert!(!fake.toasts.iter().any(|t| t.contains("Couldn't")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn the_settings_shape_the_gif() {
    let mut fake = fake_with(face(96, false));
    fake.change(json!({
        "resolution": 64, "delay": 60, "loops": 3, "shape": "circle", "background": "clear",
        "message": "pat pat", "spoiler": true, "file_name": "head pat", "progress": false,
        "size": 70, "squish": 150, "mirror": true,
    }));
    fake.command("petpet", json!({ "user": "42" }));
    assert!(fake.toasts.is_empty(), "progress is off: {:?}", fake.toasts);
    work(&mut fake, "messages.attach");
    let sent = fake.finish("messages.attach", ok(json!(true)));
    assert_eq!(sent["body"], "pat pat");
    assert_eq!(sent["attachments"][0]["name"], "head pat.gif");
    assert_eq!(sent["attachments"][0]["spoiler"], true);
    let gif = bytes_of(&sent);
    let seen = look(&gif);
    assert_eq!((seen.side, seen.frames), (64, 10));
    assert!(seen.delays.iter().all(|d| *d == 60), "{:?}", seen.delays);
    assert_eq!(seen.loops, Some(2), "three plays");
    assert!(seen.corner_clear);
    save_sample("petpet-circle.gif", &gif);

    // The command's options beat the settings.
    fake.clear();
    fake.command("petpet", json!({ "user": "42", "resolution": 48, "delay": 100, "shape": "square", "squish": 0, "size": 100 }));
    work(&mut fake, "messages.attach");
    let sent = fake.finish("messages.attach", ok(json!(true)));
    let seen = look(&bytes_of(&sent));
    assert_eq!((seen.side, seen.delays[0]), (48, 100));
    fake.assert_clean();
}

#[test]
fn a_solid_background_and_a_mirrored_hand_change_the_pixels() {
    let make = |changes: Value| {
        let mut fake = fake_with(face(64, true));
        fake.change(changes);
        fake.command("petpet", json!({ "user": "42" }));
        work(&mut fake, "messages.attach");
        let sent = fake.finish("messages.attach", ok(json!(true)));
        fake.assert_clean();
        bytes_of(&sent)
    };
    let plain = make(json!({ "resolution": 64 }));
    let solid = make(json!({ "resolution": 64, "background": "colour", "background_colour": "#336699" }));
    let mirrored = make(json!({ "resolution": 64, "mirror": true }));
    assert!(look(&plain).corner_clear);
    let seen = look(&solid);
    assert!(!seen.corner_clear);
    let frames = image::codecs::gif::GifDecoder::new(Cursor::new(&solid)).unwrap().into_frames().collect_frames().unwrap();
    let corner = frames[0].buffer().get_pixel(0, 0).0;
    assert!(corner[3] == 255 && corner[2] > corner[0] && (corner[2] as i32 - 0x99).abs() < 24, "{corner:?}");
    assert_ne!(plain, mirrored);
    save_sample("petpet-solid.gif", &solid);
}

#[test]
fn links_come_from_discord_by_the_store_and_from_other_sites_by_fetch() {
    let png = face(80, false);
    let encoded = base64(&png);
    let fetched = encoded.clone();
    let mut fake = Fake::new("petpet")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM })))
        .answer("media.get", move |_| ok(json!({ "bytes": 1, "bytes_base64": encoded })))
        .start();
    fake.command("petpet", json!({ "url": "https://media.discordapp.net/attachments/1/2/cat.png" }));
    assert_eq!(fake.last("media.get"), json!({ "url": "https://media.discordapp.net/attachments/1/2/cat.png" }));
    assert!(fake.called_with("http.fetch").is_empty(), "Discord's hosts are never fetched");
    work(&mut fake, "messages.attach");
    fake.finish("messages.attach", ok(json!(true)));

    // Another site: fetched, by its address.
    fake.clear();
    fake.command("petpet", json!({ "url": "https://i.imgur.com/cat.png" }));
    assert_eq!(fake.last("http.fetch")["url"], "https://i.imgur.com/cat.png");
    assert!(fake.called_with("media.get").is_empty());
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "https://i.imgur.com/cat.png", "bytes": png.len(), "body_base64": fetched })));
    work(&mut fake, "messages.attach");
    fake.finish("messages.attach", ok(json!(true)));

    // Not https: told so, nothing fetched.
    fake.clear();
    fake.toasts.clear();
    fake.command("petpet", json!({ "url": "http://example.com/cat.png" }));
    assert!(fake.called_with("http.fetch").is_empty());
    assert!(fake.toasts.last().unwrap().contains("only https:// links work"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_big_file_is_read_in_pieces_and_let_go() {
    let png = face(80, false);
    let size = png.len();
    let half = size / 2;
    let (a, b) = (base64(&png[..half]), base64(&png[half..]));
    let mut fake = Fake::new("petpet")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM })))
        .answer("http.read", move |p| {
            if p["offset"].as_u64() == Some(0) {
                ok(json!({ "data_base64": a, "offset": 0, "bytes": size, "eof": false }))
            } else {
                ok(json!({ "data_base64": b, "offset": half, "bytes": size, "eof": true }))
            }
        })
        .start();
    fake.command("petpet", json!({ "url": "https://example.org/big.png" }));
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "https://example.org/big.png", "bytes": size, "body_id": 9 })));
    // A piece at a time, each on its own wake.
    for _ in 0..2 {
        fake.tick("read");
    }
    assert_eq!(fake.called_with("http.read").len(), 2);
    assert_eq!(fake.last("http.release"), json!({ "body": 9 }));
    work(&mut fake, "messages.attach");
    let sent = fake.finish("messages.attach", ok(json!(true)));
    assert_eq!(look(&bytes_of(&sent)).frames, 10);

    // Over what is read: refused, and let go.
    fake.clear();
    fake.command("petpet", json!({ "url": "https://example.org/huge.png" }));
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "x", "bytes": 20_000_000u64, "body_id": 10 })));
    assert_eq!(fake.last("http.release"), json!({ "body": 10 }));
    assert!(fake.toasts.last().unwrap().contains("more than the 8 MB"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn with_no_picture_the_setting_decides() {
    let mut fake = fake_with(face(64, false));
    let outcome = fake.command("petpet", json!({}));
    assert_eq!(outcome["failed"]["message"].as_str().unwrap().split('!').next(), Some("No Image specified"));
    assert!(fake.called_with("media.get").is_empty());

    fake.change(json!({ "no_picture": "me" }));
    fake.command("petpet", json!({}));
    assert_eq!(fake.last("media.get"), json!({ "url": "https://cdn.discordapp.com/avatars/7/me.png" }));
    work(&mut fake, "messages.attach");
    fake.finish("messages.attach", ok(json!(true)));
    fake.assert_clean();
}

#[test]
fn the_last_picture_in_the_chat_is_found_newest_first() {
    let png = face(64, false);
    let encoded = base64(&png);
    let mut fake = Fake::new("petpet")
        .answer("messages.history", |p| {
            assert_eq!(p["room"], ROOM);
            ok(json!([
                { "id": "d:1", "at": 100, "attachments": [{ "name": "old.png", "type": "image/png", "media": "discord://att/old" }] },
                { "id": "d:3", "at": 300, "attachments": [{ "name": "notes.txt", "type": "text/plain", "media": "discord://att/txt" }] },
                { "id": "d:2", "at": 200, "attachments": [{ "name": "new.jpg", "media": "discord://att/new" }] }
            ]))
        })
        .answer("media.get", move |_| ok(json!({ "bytes": 1, "bytes_base64": encoded })))
        .start();
    fake.command("petpet", json!({ "last": true }));
    assert_eq!(fake.last("media.get"), json!({ "url": "discord://att/new" }));
    work(&mut fake, "messages.attach");
    fake.finish("messages.attach", ok(json!(true)));

    // No picture: said so.
    let mut empty = Fake::new("petpet").answer("messages.history", |_| ok(json!([{ "id": "d:1", "at": 1, "attachments": [] }]))).start();
    empty.command("petpet", json!({ "last": true }));
    assert!(empty.toasts.last().unwrap().contains("no picture among the last 100"), "{:?}", empty.toasts);
    assert!(empty.called_with("messages.attach").is_empty());
    fake.assert_clean();
    empty.assert_clean();
}

#[test]
fn the_menu_rows_pet_a_picture_and_a_person() {
    let mut fake = Fake::new("petpet")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM })))
        .answer("messages.get", |p| {
            assert_eq!(p, &json!({ "room": ROOM, "message": "d:55" }));
            ok(json!({ "id": "d:55", "attachments": [
                { "id": "a0", "name": "doc.pdf", "type": "application/pdf", "media": "discord://att/doc" },
                { "id": "a1", "name": "cat.png", "type": "image/png", "media": "discord://att/cat" }] }))
        })
        .answer("people.get", |_| ok(json!({ "id": "42", "name": "Ada", "avatar": AVATAR })))
        .answer("media.get", {
            let encoded = base64(&face(64, false));
            move |_| ok(json!({ "bytes": 1, "bytes_base64": encoded }))
        })
        .start();
    fake.menu_with("image", "d:55:1", Some(ROOM), None);
    assert_eq!(fake.last("media.get"), json!({ "url": "discord://att/cat" }));
    work(&mut fake, "messages.attach");
    assert_eq!(fake.finish("messages.attach", ok(json!(true)))["room"], ROOM);
    // The first file is a PDF: told so.
    fake.clear();
    fake.menu_with("image", "d:55:0", Some(ROOM), None);
    assert!(fake.toasts.last().unwrap().contains("that isn't a picture"), "{:?}", fake.toasts);
    fake.clear();
    fake.menu_with("user", "42", Some(ROOM), None);
    assert_eq!(fake.last("media.get"), json!({ "url": AVATAR }));
    work(&mut fake, "messages.attach");
    fake.finish("messages.attach", ok(json!(true)));
    fake.assert_clean();
}

#[test]
fn what_goes_wrong_is_said_quietly_and_sends_nothing() {
    // Delay and resolution are checked before anything starts.
    let mut fake = fake_with(face(64, false));
    let low = fake.command("petpet", json!({ "user": "42", "delay": 10 }));
    assert_eq!(low["failed"]["message"], "Delay must be at least 20.");
    let tiny = fake.command("petpet", json!({ "user": "42", "resolution": 4 }));
    assert!(tiny["failed"]["message"].as_str().unwrap().contains("at least 16"));
    let huge = fake.command("petpet", json!({ "user": "42", "resolution": 5000 }));
    assert!(huge["failed"]["message"].as_str().unwrap().contains("at most 1024"));
    assert!(fake.called_with("people.get").is_empty() && fake.toasts.is_empty());

    // A person with no avatar picture.
    let mut none = Fake::new("petpet")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM })))
        .answer("people.get", |_| ok(json!({ "id": "9", "name": "Zed" })))
        .start();
    none.command("petpet", json!({ "user": "9" }));
    assert!(none.toasts.last().unwrap().contains("Yapfast has no avatar picture for Zed"), "{:?}", none.toasts);

    // The picture store doesn't hold it.
    let mut held = Fake::new("petpet")
        .answer("people.get", |_| ok(json!({ "id": "9", "name": "Zed", "avatar": AVATAR })))
        .answer("media.get", |_| denied("that picture isn't held"))
        .start();
    held.command("petpet", json!({ "user": "9" }));
    assert!(held.toasts.last().unwrap().contains("doesn't hold that picture"), "{:?}", held.toasts);
    held.assert_clean();

    // Not a picture at all, and a link that answers 404.
    let mut junk = Fake::new("petpet").answer("media.get", |_| ok(json!({ "bytes": 5, "bytes_base64": "bm90IGEgcGljdHVyZQ==" }))).start();
    junk.command("petpet", json!({ "url": "https://cdn.discordapp.com/attachments/1/2/x.png" }));
    junk.tick("step");
    assert!(junk.toasts.last().unwrap().contains("isn't a PNG, JPEG, GIF or WebP"), "{:?}", junk.toasts);
    let mut gone = Fake::new("petpet").start();
    gone.command("petpet", json!({ "url": "https://example.org/x.png" }));
    gone.finish("http.fetch", ok(json!({ "status": 404, "headers": [], "url": "x", "bytes": 0 })));
    assert!(gone.toasts.last().unwrap().contains("the link answered 404"), "{:?}", gone.toasts);

    for f in [&fake, &none, &junk, &gone] {
        assert!(f.called_with("messages.attach").is_empty() && f.called_with("messages.send").is_empty());
    }
    fake.assert_clean();
    none.assert_clean();
    junk.assert_clean();
    gone.assert_clean();
}

#[test]
fn a_second_pet_waits_for_the_first() {
    let mut fake = fake_with(face(64, false));
    fake.command("petpet", json!({ "user": "42" }));
    let again = fake.command("petpet", json!({ "user": "42" }));
    assert_eq!(again["notice"]["text"], "Still making the last petpet.");
    work(&mut fake, "messages.attach");
    fake.finish("messages.attach", ok(json!(true)));
    // Free again.
    fake.command("petpet", json!({ "user": "42" }));
    assert!(!fake.waiting("messages.attach").is_empty() || fake.called_with("media.get").len() == 2);
    fake.assert_clean();
}

#[test]
fn saving_asks_for_a_file_and_a_late_click_retries() {
    let mut fake = fake_with(face(64, false));
    fake.change(json!({ "deliver": "save", "file_name": "mine.gif" }));
    fake.command("petpet", json!({ "user": "42" }));
    work(&mut fake, "files.save");
    assert!(fake.called_with("messages.attach").is_empty());
    let saved = fake.finish("files.save", ok(json!({ "saved": true, "name": "mine.gif" })));
    assert_eq!(saved["name"], "mine.gif");
    assert_eq!(look(&decode64(saved["bytes_base64"].as_str().unwrap())).frames, 10);
    assert_eq!(fake.toasts.last().unwrap(), "Saved the petpet");

    // A send that needs a click: the toast asks for one and sends it then.
    let mut late = fake_with(face(64, false));
    late.command("petpet", json!({ "user": "42" }));
    work(&mut late, "messages.attach");
    late.finish("messages.attach", denied("`messages.attach` needs a recent gesture or `messages.send.background`"));
    assert!(late.toasts.last().unwrap().contains("click here to send it"), "{:?}", late.toasts);
    assert_eq!(late.last("ui.toast")["sticky"], json!(true), "the six default seconds would lose the GIF with the toast");
    late.clear();
    late.input(json!({ "kind": "clicked", "from": "toast", "id": "send" }));
    assert_eq!(late.called_with("messages.attach").len(), 1);
    fake.assert_clean();
    late.assert_clean();
}

#[test]
fn a_gif_over_one_send_is_made_smaller_and_says_so() {
    let mut fake = fake_with(noise(380));
    fake.change(json!({ "resolution": 440, "size": 100, "squish": 0 }));
    fake.command("petpet", json!({ "user": "42" }));
    let slowest = work(&mut fake, "messages.attach");
    eprintln!("slowest step, noise at 440 px: {slowest} ms");
    let sent = fake.finish("messages.attach", ok(json!(true)));
    let gif = bytes_of(&sent);
    eprintln!("sent {} bytes", gif.len());
    assert!(gif.len() <= 740 * 1024, "{} bytes", gif.len());
    let seen = look(&gif);
    assert!(seen.side < 440 && seen.side >= 128, "{}", seen.side);
    assert!(fake.toasts.last().unwrap().contains("instead of 440 × 440"), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn the_biggest_gif_steps_fit_a_quarter_of_a_second() {
    // A picture at the edge of what is read, a GIF at the edge of what is made:
    // the helper faults a plugin whose call runs past its quarter of a second,
    // so a run of steps with no fault is the proof. (A step is 400 ms of
    // waiting for quiet here, so only the first 60 of the 350 are run.)
    let picture: u32 = std::env::var("PETPET_PICTURE").ok().and_then(|v| v.parse().ok()).unwrap_or(1400);
    let ticks: usize = std::env::var("PETPET_TICKS").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    // Over a frame's 1 MiB, so it comes by a link and is read in pieces.
    let png = face(picture, false);
    let size = png.len();
    eprintln!("the picture is {size} bytes");
    let mut fake = Fake::new("petpet")
        .answer("rooms.selected", |_| ok(json!({ "id": ROOM })))
        .answer("http.read", move |p| {
            let at = p["offset"].as_u64().unwrap() as usize;
            let end = (at + 256 * 1024).min(size);
            ok(json!({ "data_base64": base64(&png[at..end]), "offset": at, "bytes": size, "eof": end == size }))
        })
        .start();
    fake.change(json!({ "resolution": 1024, "shape": "circle" }));
    fake.command("petpet", json!({ "url": "https://example.org/big.png" }));
    fake.finish("http.fetch", ok(json!({ "status": 200, "headers": [], "url": "x", "bytes": size, "body_id": 3 })));
    for _ in 0..size.div_ceil(256 * 1024) {
        fake.tick("read");
    }
    for n in 0..ticks {
        if !fake.waiting("messages.attach").is_empty() || !fake.faults.is_empty() {
            eprintln!("stopped at tick {n}");
            break;
        }
        fake.tick("step");
    }
    assert!(fake.faults.is_empty(), "a step ran too long: {:?}", fake.faults);
    assert!(fake.toasts.iter().all(|t| !t.contains("Couldn't")), "{:?}", fake.toasts);
    assert!(fake.called_with("timers.after").len() > 10, "{:?}", fake.methods());
    fake.assert_clean();
}

#[test]
fn starts_with_no_settings_and_draws_nothing_unasked() {
    let fake = Fake::new("petpet").start();
    assert!(fake.slots.is_empty() && fake.toasts.is_empty() && fake.notices.is_empty());
    assert!(fake.methods().iter().all(|m| !m.starts_with("messages.")), "{:?}", fake.methods());
    fake.assert_clean();
}

/// Making the GIF takes seconds (about 4 s at the default 128 px on a fast machine) and a send is the
/// person's only five seconds after their command: past that it needs `messages.send.background`,
/// which the plugin has to declare or a slower machine never sends anything.
#[test]
fn the_plugin_may_send_when_the_gif_is_made_late() {
    let manifest: Value = serde_json::from_str(include_str!("../../plugins/petpet/yapfast-plugin.json")).unwrap();
    let caps = manifest["permissions"]["capabilities"].as_array().unwrap();
    for needed in ["messages.send", "messages.attach", "messages.send.background"] {
        assert!(caps.iter().any(|c| c == needed), "{needed}: {caps:?}");
    }
}

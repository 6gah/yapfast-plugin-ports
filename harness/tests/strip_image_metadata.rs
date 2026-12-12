//! Strip Image Metadata in the helper: each picture the upload hook holds is read through the host's `uploads`
//! calls and a copy without its hidden data is written and sent; the picture's own bytes are never changed.
use ports_harness::{Fake, ok, pending};
use serde_json::{Value, json};

const ROOM: &str = "discord:10:11";
const OTHER: &str = "discord:20:21";

const JPEG: &[u8] = include_bytes!("fixtures/strip-image-metadata/photo.jpg");
const PNG: &[u8] = include_bytes!("fixtures/strip-image-metadata/shot.png");
const WEBP: &[u8] = include_bytes!("fixtures/strip-image-metadata/pic.webp");
const GIF: &[u8] = include_bytes!("fixtures/strip-image-metadata/anim.gif");

fn builder() -> ports_harness::Builder {
    Fake::new("strip-image-metadata")
        .answer("rooms.list", |_| {
            ok(json!([
                { "id": ROOM, "name": "general", "network": "discord", "server": "10" },
                { "id": OTHER, "name": "memes", "network": "discord", "server": "20" }
            ]))
        })
        .answer("servers.list", |_| pending("later"))
}

fn waiting_on_person(fake: &Fake) -> bool {
    fake.slots.get("dialog").is_some_and(|tree| tree.to_string().contains("ask.all"))
}

/// Holds the file and works until the plugin has said what goes, or waits for the person.
fn send(fake: &mut Fake, room: &str, name: &str, content_type: &str, bytes: &[u8], upload: u64) -> Value {
    let outcome = fake.upload_file(room, name, content_type, bytes.to_vec(), upload);
    if outcome["changed"]["attachment"]["hold"] == true {
        for _ in 0..200 {
            if fake.uploads[&upload].finished.is_some() || waiting_on_person(fake) {
                break;
            }
            fake.tick("work");
        }
        fake.tick("said");
    }
    outcome
}

fn sent(fake: &Fake, upload: u64) -> Vec<u8> {
    fake.uploads[&upload].sent().unwrap_or_else(|| panic!("nothing was sent: {:?}", fake.uploads[&upload].finished)).to_vec()
}

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle.as_bytes())
}

fn keep(name: &str, bytes: &[u8]) {
    let dir = ports_harness::root().join("harness/out/strip-image-metadata");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), bytes).unwrap();
}

/// A PNG's chunks as (type, whole chunk bytes).
fn chunks(png: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 8;
    while at + 12 <= png.len() {
        let len = u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as usize;
        out.push((String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned(), png[at..at + 12 + len].to_vec()));
        at += 12 + len;
    }
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for byte in bytes {
        c ^= *byte as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

#[test]
fn a_jpeg_loses_everything_but_the_picture_and_which_way_up_it_is() {
    let mut fake = builder().start();
    for secret in ["Acme Camera Co", "Model Nine", "shot at my flat", "London", "Ann Example", "GPSLatitude", "MOTIONPHOTO", "2026:11:30"] {
        assert!(has(JPEG, secret), "the fixture has {secret}");
    }
    let outcome = send(&mut fake, ROOM, "photo.jpg", "image/jpeg", JPEG, 1);
    assert_eq!(outcome["changed"]["attachment"]["hold"], json!(true), "{outcome}");
    let out = sent(&fake, 1);
    keep("photo.jpg", &out);
    assert_eq!(fake.uploads[&1].finished.as_ref().unwrap()["send"], "replacement");
    for secret in ["Acme Camera Co", "Model Nine", "shot at my flat", "London", "Ann Example", "GPSLatitude", "MOTIONPHOTO", "2026:11:30", "Photoshop", "xap"] {
        assert!(!has(&out, secret), "{secret} is still in it");
    }
    // The picture's scan data is the same bytes: everything from the first SOS on, up to the end marker.
    let sos = |bytes: &[u8]| bytes.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
    let eoi = |bytes: &[u8]| bytes.windows(2).rposition(|w| w == [0xFF, 0xD9]).unwrap() + 2;
    let old = &JPEG[sos(JPEG)..];
    let old = &old[..eoi(old)];
    let new = &out[sos(&out)..];
    assert_eq!(new, old, "the picture is untouched");
    assert!(has(&out, "Exif") && out.len() < JPEG.len());
    assert!(fake.toasts.last().is_some_and(|t| t.starts_with("Removed location") && t.ends_with("from photo.jpg")), "{:?}", fake.toasts);
    fake.assert_clean();
}

#[test]
fn a_png_keeps_every_chunk_of_the_picture_byte_for_byte() {
    let mut fake = builder().start();
    let old = chunks(PNG);
    assert!(old.iter().any(|(k, _)| k == "tEXt" || k == "iTXt") && old.iter().any(|(k, _)| k == "eXIf" || k == "tIME"));
    send(&mut fake, ROOM, "shot.png", "image/png", PNG, 2);
    let out = sent(&fake, 2);
    keep("shot.png", &out);
    let new = chunks(&out);
    let names: Vec<&str> = new.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names.first(), Some(&"IHDR"));
    assert_eq!(names.last(), Some(&"IEND"));
    for gone in ["tEXt", "iTXt", "zTXt", "tIME", "caBX"] {
        assert!(!names.contains(&gone), "{gone} in {names:?}");
    }
    // The rotation stays, alone, in a bare eXIf.
    let exif = new.iter().find(|(k, _)| k == "eXIf").expect("the rotation stays");
    assert!(exif.1.len() < 50 && !has(&exif.1, "Acme"), "{} bytes", exif.1.len());
    for (kind, bytes) in &old {
        if matches!(kind.as_str(), "IHDR" | "IDAT" | "IEND" | "PLTE") {
            assert!(new.iter().any(|(k, b)| k == kind && b == bytes), "{kind} changed");
        }
    }
    assert!(!has(&out, "masterpiece") && !has(&out, "GPSLatitude"));
    assert!(fake.toasts.last().is_some_and(|t| t.contains("shot.png")), "{:?}", fake.toasts);
}

#[test]
fn a_webp_and_a_gif_are_cleaned_too() {
    let mut fake = builder().start();
    send(&mut fake, ROOM, "pic.webp", "image/webp", WEBP, 3);
    let out = sent(&fake, 3);
    keep("pic.webp", &out);
    assert!(has(WEBP, "EXIF") && has(WEBP, "XMP ") && has(WEBP, "Acme") && has(WEBP, "GPSLatitude"));
    assert!(!has(&out, "XMP ") && !has(&out, "GPSLatitude") && !has(&out, "Acme") && !has(&out, "Model Nine"), "metadata left");
    assert!(has(&out, "EXIF") && out.len() < WEBP.len(), "only the rotation stays, bare");
    assert_eq!(u32::from_le_bytes([out[4], out[5], out[6], out[7]]) as usize, out.len() - 8, "the RIFF size follows");
    send(&mut fake, ROOM, "anim.gif", "image/gif", GIF, 4);
    let out = sent(&fake, 4);
    keep("anim.gif", &out);
    assert!(has(GIF, "drawn on my laptop") && !has(&out, "drawn on my laptop"));
    assert!(out.starts_with(b"GIF89a") && out.ends_with(&[0x3B]));
}

#[test]
fn only_the_location_goes_when_that_is_what_was_asked() {
    let mut fake = builder().start();
    fake.change(json!({ "mode": "location" }));
    send(&mut fake, ROOM, "photo.jpg", "image/jpeg", JPEG, 5);
    let out = sent(&fake, 5);
    keep("photo-location.jpg", &out);
    assert_eq!(out.len(), JPEG.len(), "blanked in place");
    for stays in ["Acme Camera Co", "Model Nine", "shot at my flat", "xmp:Rating", "MOTIONPHOTO"] {
        assert!(has(&out, stays), "{stays} should stay");
    }
    for gone in ["GPSLatitude", "London", "United Kingdom"] {
        assert!(!has(&out, gone), "{gone} should go");
    }
    assert!(fake.toasts.last().is_some_and(|t| t == "Removed location from photo.jpg"), "{:?}", fake.toasts);
    send(&mut fake, ROOM, "shot.png", "image/png", PNG, 6);
    let png = sent(&fake, 6);
    keep("shot-location.png", &png);
    assert!(has(&png, "masterpiece") && !has(&png, "GPSLatitude"));
    let ok_crc = chunks(&png).iter().all(|(_, b)| {
        let len = b.len() - 12;
        let crc = u32::from_be_bytes([b[8 + len], b[9 + len], b[10 + len], b[11 + len]]);
        crc == crc32(&b[4..8 + len])
    });
    assert!(ok_crc, "every CRC holds");
}

#[test]
fn it_asks_about_each_picture_that_has_something() {
    let mut fake = builder().start();
    fake.change(json!({ "mode": "ask" }));
    send(&mut fake, ROOM, "photo.jpg", "image/jpeg", JPEG, 7);
    let dialog = fake.slots["dialog"].to_string();
    assert!(dialog.contains("Remove hidden data from this picture?") && dialog.contains("photo.jpg") && dialog.contains("location"), "{dialog}");
    assert!(dialog.contains("ask.all") && dialog.contains("ask.location") && dialog.contains("ask.keep") && dialog.contains("ask.skip"), "{dialog}");
    assert!(fake.uploads[&7].finished.is_none(), "it waits for the person");
    // A second picture waits behind it.
    send(&mut fake, ROOM, "shot.png", "image/png", PNG, 8);
    for _ in 0..8 {
        fake.tick("work");
    }
    assert!(fake.slots["dialog"].to_string().contains("photo.jpg"), "one question at a time");
    fake.click("dialog", "ask.location", "");
    for _ in 0..12 {
        fake.tick("work");
    }
    assert_eq!(fake.uploads[&7].sent().unwrap().len(), JPEG.len(), "only the location went");
    let next = fake.slots["dialog"].to_string();
    assert!(next.contains("shot.png") && next.contains("ask.all"), "the next question: {next}");
    fake.click("dialog", "ask.keep", "");
    assert_eq!(fake.uploads[&8].sent().unwrap(), PNG, "sent as it was");
    assert_eq!(fake.uploads[&8].finished.as_ref().unwrap()["send"], "original");
    // Skip and the close button.
    send(&mut fake, ROOM, "pic.webp", "image/webp", WEBP, 9);
    fake.click("dialog", "ask.skip", "");
    assert_eq!(fake.uploads[&9].finished.as_ref().unwrap()["send"], "nothing");
    send(&mut fake, ROOM, "anim.gif", "image/gif", GIF, 10);
    fake.input(json!({ "kind": "dismissed", "slot": "dialog" }));
    for _ in 0..12 {
        fake.tick("work");
    }
    assert_eq!(fake.uploads[&10].finished.as_ref().unwrap()["send"], "replacement", "closing it does what the setting says");
    fake.assert_clean();
}

#[test]
fn a_picture_with_nothing_in_it_is_not_asked_about() {
    let mut fake = builder().start();
    fake.change(json!({ "mode": "ask", "toast_clean": true }));
    let mut plain = Vec::new();
    plain.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0]);
    plain.extend_from_slice(&[0xFF, 0xDA, 0, 4, 1, 2, 9, 9, 9, 0xFF, 0xD9]);
    send(&mut fake, ROOM, "plain.jpg", "image/jpeg", &plain, 11);
    assert!(!fake.slots.contains_key("dialog"));
    assert_eq!(fake.uploads[&11].sent().unwrap(), plain.as_slice());
    assert!(fake.toasts.last().is_some_and(|t| t == "plain.jpg had nothing to remove"), "{:?}", fake.toasts);
}

#[test]
fn what_is_not_a_clean_picture_goes_as_the_person_chose() {
    let mut fake = builder().start();
    // Not a picture at all, or one the plugin has no business with: the hook lets it go.
    assert_eq!(fake.upload_file(ROOM, "notes.txt", "text/plain", b"hello".to_vec(), 20), json!("unchanged"));
    assert_eq!(fake.upload_file(ROOM, "clip.mp4", "video/mp4", vec![0; 10], 21), json!("unchanged"));
    // HEIC: warn (the default), send, block.
    assert_eq!(fake.upload_file(ROOM, "IMG_1.HEIC", "image/heic", vec![0; 10], 22), json!("unchanged"));
    fake.tick("said");
    assert!(fake.toasts.last().is_some_and(|t| t.contains("IMG_1.HEIC") && t.contains("still has its hidden data")), "{:?}", fake.toasts);
    fake.change(json!({ "unreadable": "block" }));
    let blocked = fake.upload_file(ROOM, "IMG_2.heic", "image/heic", vec![0; 10], 23);
    assert!(blocked.to_string().contains("block") && blocked.to_string().contains("IMG_2.heic"), "{blocked}");
    // A file that says .jpg and isn't one: blocked too.
    send(&mut fake, ROOM, "fake.jpg", "image/jpeg", b"this is not a jpeg at all", 24);
    assert_eq!(fake.uploads[&24].finished.as_ref().unwrap()["send"], "nothing");
    fake.change(json!({ "unreadable": "warn" }));
    send(&mut fake, ROOM, "fake2.jpg", "image/jpeg", b"this is not a jpeg at all", 25);
    assert_eq!(fake.uploads[&25].sent().unwrap(), b"this is not a jpeg at all");
    fake.tick("said");
    assert!(fake.toasts.last().is_some_and(|t| t.contains("fake2.jpg") && t.contains("can't be cleaned")), "{:?}", fake.toasts);
    // A JPEG cut short is a file it can't read: it goes as it is, with a warning.
    send(&mut fake, ROOM, "cut.jpg", "image/jpeg", &JPEG[..60], 26);
    assert_eq!(fake.uploads[&26].finished.as_ref().unwrap()["send"], "original");
    fake.assert_clean();
}

#[test]
fn it_works_only_where_it_is_asked_and_for_the_kinds_chosen() {
    let mut fake = builder().start();
    fake.finish("servers.list", ok(json!([{ "id": "10", "name": "Fox Den", "muted": false }, { "id": "20", "name": "Memes", "muted": false }])));
    // Everywhere except Memes.
    fake.set_widget("settings.page", "scope.pick.servers", "Memes", "");
    fake.click("settings.page", "scope.add.servers", "");
    assert_eq!(fake.upload_file(OTHER, "photo.jpg", "image/jpeg", JPEG.to_vec(), 30), json!("unchanged"), "not in Memes");
    assert_ne!(fake.upload_file(ROOM, "photo.jpg", "image/jpeg", JPEG.to_vec(), 31), json!("unchanged"));
    // The master switch.
    fake.change(json!({ "enabled": false }));
    assert_eq!(fake.upload_file(ROOM, "photo.jpg", "image/jpeg", JPEG.to_vec(), 32), json!("unchanged"));
    fake.change(json!({ "enabled": true, "do_jpeg": false }));
    send(&mut fake, ROOM, "photo.jpg", "image/jpeg", JPEG, 33);
    assert_eq!(fake.uploads[&33].sent().unwrap(), JPEG, "JPEG is off: it goes as it is");
    assert_eq!(fake.uploads[&33].finished.as_ref().unwrap()["send"], "original");
}

#[test]
fn the_options_keep_what_they_say() {
    let mut fake = builder().start();
    fake.change(json!({ "keep_orientation": false, "trailing": false }));
    send(&mut fake, ROOM, "photo.jpg", "image/jpeg", JPEG, 40);
    let out = sent(&fake, 40);
    assert!(!has(&out, "Exif"), "no rotation either");
    assert!(has(&out, "MOTIONPHOTO"), "what is after the picture stays when asked");
}

#[test]
fn a_large_picture_takes_many_steps_and_its_scan_comes_through_whole() {
    let mut fake = builder().start();
    let scan: Vec<u8> = (0..1_500_000u32).map(|n| if n % 1013 == 0 { 0 } else { (n % 250) as u8 + 1 }).collect();
    let mut file = vec![0xFF, 0xD8, 0xFF, 0xFE, 0, 10];
    file.extend_from_slice(b"secret!!");
    file.extend_from_slice(&[0xFF, 0xDA, 0, 4, 1, 2]);
    file.extend_from_slice(&scan);
    file.extend_from_slice(&[0xFF, 0xD9]);
    let outcome = fake.upload_file(ROOM, "big.jpg", "image/jpeg", file.clone(), 50);
    assert_eq!(outcome["changed"]["attachment"]["hold"], true);
    let mut ticks = 0;
    while fake.uploads[&50].finished.is_none() {
        fake.tick("work");
        ticks += 1;
        assert!(ticks < 100, "logs {:?} faults {:?} calls {:?}", fake.logs, fake.faults, fake.methods().iter().rev().take(8).collect::<Vec<_>>());
    }
    assert!(ticks >= 3, "{ticks} ticks: it worked in slices: {:?}", fake.called_with("uploads.read").iter().map(|r| r["offset"].clone()).collect::<Vec<_>>());
    let out = sent(&fake, 50);
    assert!(!has(&out, "secret!!"));
    assert_eq!(&out[out.len() - scan.len() - 2..out.len() - 2], scan.as_slice());
    // Nothing the plugin asked took more than the host's piece.
    for read in fake.called_with("uploads.read") {
        assert!(read["length"].as_u64().unwrap_or(0) <= 524_288);
    }
}

#[test]
fn the_button_the_menu_the_command_and_the_keybinds() {
    let mut fake = builder().start();
    fake.event("room_selected", Some(ROOM), None, true, json!({ "id": ROOM, "name": "general" }));
    let button = |fake: &Fake| fake.slots.get("composer").map(|t| t.to_string()).unwrap_or_default();
    assert!(button(&fake).contains("shield") && button(&fake).contains("lose their hidden data") && !button(&fake).contains("danger"), "{}", button(&fake));
    fake.click("composer", "toggle", "");
    assert!(button(&fake).contains("danger") && button(&fake).contains("is off"), "{}", button(&fake));
    assert_eq!(fake.upload_file(ROOM, "photo.jpg", "image/jpeg", JPEG.to_vec(), 60), json!("unchanged"));
    fake.menu("toggle", "");
    assert!(!button(&fake).contains("danger"));
    fake.input(json!({ "kind": "keybind", "action": "next_mode" }));
    assert!(button(&fake).contains("place they were taken"), "{}", button(&fake));
    fake.menu("next_mode", "");
    assert!(button(&fake).contains("asked about each"), "{}", button(&fake));
    let out = fake.command("strip-image-metadata", json!({ "mode": "all", "value": true }));
    assert!(out.to_string().contains("All hidden data is removed"), "{out}");
    fake.change(json!({ "show_button": false }));
    assert!(button(&fake).is_empty() || !button(&fake).contains("shield"));
}

#[test]
fn the_page_counts_what_it_cleaned() {
    let mut fake = builder().start();
    send(&mut fake, ROOM, "photo.jpg", "image/jpeg", JPEG, 70);
    assert_eq!(fake.storage["stats"]["pictures"], 1);
    assert!(fake.storage["stats"]["bytes"].as_u64().unwrap() > 500, "{}", fake.storage["stats"]);
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("pictures cleaned"), "{page}");
    fake.click("settings.page", "reset_stats", "");
    assert_eq!(fake.storage["stats"]["pictures"], 0);
    fake.keep_drawings("strip-image-metadata");
}

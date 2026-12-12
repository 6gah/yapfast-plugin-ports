//! Oneko in the helper: the original sheet, oneko.js's start, alert, run at
//! 10 px a tick and 10 frames a second, and its idle.
use ports_harness::{Fake, words};
use serde_json::json;

fn frame(fake: &mut Fake, at: u64, pointer: (i64, i64)) -> serde_json::Value {
    fake.input(json!({ "kind": "overlay_frame", "at_ms": at, "pointer": [pointer.0, pointer.1], "width": 1240, "height": 800 }));
    fake.last("overlay.set")
}

#[test]
fn the_cat_is_oneko_js() {
    let mut fake = Fake::new("oneko").start();
    let first = fake.last("overlay.set");
    let sprite = &first["sprites"][0];
    assert_eq!(sprite["image"], "neko");
    assert_eq!((sprite["x"].as_f64(), sprite["y"].as_f64()), (Some(16.0), Some(16.0)), "at 32,32 like oneko.js");
    assert_eq!(sprite["crop"], json!([0, 0, 32, 32]), "the sheet's first cell until the first tick, as oneko.js");
    assert_eq!(first["fps"], 10);
    // Idle long enough to be startled first, then it runs right.
    let mut at = 0;
    for _ in 0..4 {
        frame(&mut fake, at, (20, 20));
        at += 100;
    }
    let alert = frame(&mut fake, at, (600, 32));
    assert_eq!(alert["sprites"][0]["crop"], json!([224, 96, 32, 32]), "alert");
    let mut last = alert;
    for _ in 0..8 {
        at += 100;
        last = frame(&mut fake, at, (600, 32));
    }
    let x = last["sprites"][0]["x"].as_f64().unwrap();
    at += 100;
    let next = frame(&mut fake, at, (600, 32));
    assert_eq!(next["sprites"][0]["x"].as_f64().unwrap(), x + 10.0, "nekoSpeed a tick");
    let crop = next["sprites"][0]["crop"].clone();
    assert!(crop == json!([96, 0, 32, 32]) || crop == json!([96, 32, 32, 32]), "running east: {crop}");
    fake.keep_drawings("oneko");
    fake.assert_clean();
}

/// The pointer path the recording and the browser comparison share.
fn script(tick: u64) -> (i64, i64) {
    if tick < 6 { (20, 20) } else { (330, 240) }
}

/// The real module, frame by frame along the script, written out for the
/// recording and for scripts/oneko-compare.mjs, which runs oneko.js on the
/// same path and the same random numbers.
#[test]
fn a_recorded_run_chases_then_sleeps() {
    let mut fake = Fake::new("oneko").answer("app.now", |_| ports_harness::ok(json!(1_767_225_600_056u64))).start();
    let mut frames = Vec::new();
    for tick in 0..=100u64 {
        let (x, y) = script(tick);
        let set = frame(&mut fake, tick * 100, (x, y));
        let sprite = &set["sprites"][0];
        frames.push(json!({ "tick": tick, "pointer": [x, y], "x": sprite["x"], "y": sprite["y"],
            "crop": sprite["crop"], "fps": set["fps"] }));
    }
    let sleeping = frames.iter().filter(|f| f["crop"] == json!([64, 0, 32, 32]) || f["crop"] == json!([64, 32, 32, 32])).count();
    assert!(sleeping > 20, "it falls asleep: {sleeping} sleeping frames");
    let out = ports_harness::root().join("harness/out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("oneko-sequence.json"), serde_json::to_vec_pretty(&json!({ "seed": 1_767_225_600_056u64, "frames": frames })).unwrap()).unwrap();
}

/// oneko.js's sprite map: every cell any state reads, as (column, row).
const CELLS: [(u32, u32); 32] = [
    (3, 3), (7, 3), (5, 0), (6, 0), (7, 0), (0, 0), (0, 1), (7, 1), (6, 2), (2, 2), (2, 3), (4, 0), (4, 1),
    (3, 2), (2, 0), (2, 1), (1, 2), (1, 3), (0, 2), (0, 3), (3, 0), (3, 1), (5, 1), (5, 2), (6, 3), (7, 2),
    (5, 3), (6, 1), (4, 2), (4, 3), (1, 0), (1, 1),
];

/// Every sheet the package carries, alone or packed in an atlas, is 256 x
/// 128 and has a drawing in every cell the sprite map reads.
#[test]
fn every_variant_fills_every_frame() {
    let folder = ports_harness::folder("oneko");
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(folder.join("yapfast-plugin.json")).unwrap()).unwrap();
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(folder.join("sheets/variants.json")).unwrap()).unwrap();
    let mut checked = 0;
    for (name, path) in manifest["assets"].as_object().unwrap() {
        if name.starts_with("tiles-") {
            continue;
        }
        let image = image::open(folder.join(path.as_str().unwrap())).unwrap().to_rgba8();
        let corners: Vec<(String, u32, u32)> = match index["groups"].as_array().unwrap().iter().find(|g| g["asset"] == name.as_str()) {
            Some(group) => group["variants"].as_array().unwrap().iter()
                .map(|v| (v["key"].as_str().unwrap().to_owned(), v["at"][0].as_u64().unwrap() as u32, v["at"][1].as_u64().unwrap() as u32))
                .collect(),
            None => {
                assert_eq!(image.dimensions(), (256, 128), "{name}");
                vec![(name.clone(), 0, 0)]
            }
        };
        for (variant, ox, oy) in corners {
            assert!(ox + 256 <= image.width() && oy + 128 <= image.height(), "{variant} is inside its atlas");
            for (column, row) in CELLS {
                let opaque = (0..32)
                    .flat_map(|y| (0..32).map(move |x| (x, y)))
                    .filter(|(x, y)| image.get_pixel(ox + column * 32 + x, oy + row * 32 + y)[3] > 0)
                    .count();
                assert!(opaque > 30, "{variant}: cell ({column}, {row}) is empty ({opaque} pixels)");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 67, "4 classic, your own, and 62 packed");
}

#[test]
fn a_packed_variant_is_drawn_from_its_atlas() {
    let mut fake = Fake::new("oneko").stored("picked", json!("nekots.tabby")).start();
    let sprite = fake.last("overlay.set")["sprites"][0].clone();
    assert_eq!(sprite["image"], "atlas-nekots");
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(ports_harness::folder("oneko").join("sheets/variants.json")).unwrap()).unwrap();
    let tabby = index["groups"].as_array().unwrap().iter().flat_map(|g| g["variants"].as_array().unwrap().clone()).find(|v| v["key"] == "nekots.tabby").unwrap();
    // The first frame shows the sheet's first cell, at the variant's corner.
    assert_eq!(sprite["crop"], json!([tabby["at"][0], tabby["at"][1], 32, 32]));
}

#[test]
fn the_variant_setting_picks_the_sheet_and_a_wrong_custom_falls_back() {
    let mut fake = Fake::new("oneko").stored("picked", json!("classic.tora")).start();
    assert_eq!(fake.last("overlay.set")["sprites"][0]["image"], "tora");
    let mut fake = Fake::new("oneko").stored("picked", json!("unix.sakura")).start();
    assert_eq!(fake.last("overlay.set")["sprites"][0]["image"], "atlas-unix");
    let mut fake = Fake::new("oneko")
        .stored("picked", json!("custom"))
        .answer("assets.get", |_| ports_harness::ok(json!({ "name": "custom", "kind": "png", "bytes": 24,
            "bytes_base64": ports_harness::base64(&[b"\x89PNG\r\n\x1a\n".as_slice(), &[0, 0, 0, 13], b"IHDR", &64u32.to_be_bytes(), &64u32.to_be_bytes()].concat()) })))
        .start();
    assert_eq!(fake.last("overlay.set")["sprites"][0]["image"], "neko");
    assert!(fake.toasts[0].contains("it is 64 x 64"), "{:?}", fake.toasts);
    let mut fake = Fake::new("oneko")
        .stored("picked", json!("custom"))
        .answer("assets.get", |_| ports_harness::ok(json!({ "name": "custom", "kind": "png", "bytes": 24,
            "bytes_base64": ports_harness::base64(&[b"\x89PNG\r\n\x1a\n".as_slice(), &[0, 0, 0, 13], b"IHDR", &256u32.to_be_bytes(), &128u32.to_be_bytes()].concat()) })))
        .start();
    assert_eq!(fake.last("overlay.set")["sprites"][0]["image"], "custom");
}

/// The settings page's picker: tiles by source, a pick changes the cat at
/// once and is kept, a search lists matches across sources.
#[test]
fn the_picker_picks() {
    let mut fake = Fake::new("oneko").start();
    let page = fake.slots["settings.page"].clone();
    let text = words(&page);
    assert!(text.contains("Chosen: Neko") && text.contains("Your own"), "{text}");
    // Every tile is a pixel-sharp crop of its sheet's sitting frame, with the
    // run frame on hover; the chosen one is ringed.
    let tiles: Vec<serde_json::Value> = page.to_string().matches("\"kind\":\"tile\"").map(|_| serde_json::Value::Null).collect();
    assert_eq!(tiles.len(), 5, "Classic's five");
    let page_text = page.to_string();
    assert!(page_text.contains("\"crop\":[96,96,32,32]") && page_text.contains("\"hover_crop\":[96,0,32,32]") && page_text.contains("\"pixelated\":true"));
    assert!(page_text.contains("\"selected\":true"));
    fake.keep_drawings("oneko-picker-classic");
    fake.set_widget("settings.page", "group", "neko-ts", "");
    assert!(words(&fake.slots["settings.page"]).contains("Tabby"));
    assert_eq!(fake.slots["settings.page"].to_string().matches("\"kind\":\"tile\"").count(), 35);
    fake.click("settings.page", "pick.nekots.tabby", "");
    assert_eq!(fake.storage["picked"], "nekots.tabby");
    assert_eq!(fake.last("overlay.set")["sprites"][0]["image"], "atlas-nekots");
    assert!(words(&fake.slots["settings.page"]).contains("Chosen: Tabby"));
    fake.keep_drawings("oneko-picker-nekots");
    fake.set_widget("settings.page", "group", "oneko_db", "");
    fake.click("settings.page", "pick.onekodb.ghost", "");
    assert!(words(&fake.slots["settings.page"]).contains("Chosen: Ghost"));
    fake.keep_drawings("oneko-picker-onekodb");
    fake.set_widget("settings.page", "search", "lucy", "");
    let found = fake.slots["settings.page"].to_string();
    assert_eq!(found.matches("\"kind\":\"tile\"").count(), 2, "neko-ts's and oneko_db's Lucy");
    fake.assert_clean();
}

/// The picker walked through by the real module, step by step, for the
/// picker video: each step's page and where the cat's sheet is.
#[test]
fn a_recorded_walk_through_the_picker() {
    let mut fake = Fake::new("oneko").start();
    let steps: Vec<(&str, &str)> = vec![
        ("", ""),
        ("pick", "classic.tora"),
        ("group", "Unix oneko"),
        ("pick", "unix.sakura"),
        ("group", "spicetify-oneko"),
        ("pick", "spicetify.vaporwave"),
        ("group", "neko-ts"),
        ("pick", "nekots.rainbow"),
        ("group", "oneko_db"),
        ("pick", "onekodb.eevee"),
        ("search", "lucy"),
        ("pick", "nekots.lucy"),
    ];
    let mut out = Vec::new();
    for (what, value) in steps {
        match what {
            "pick" => fake.click("settings.page", &format!("pick.{value}"), ""),
            "group" => fake.set_widget("settings.page", "group", value, ""),
            "search" => fake.set_widget("settings.page", "search", value, ""),
            _ => {}
        }
        let cat = fake.last("overlay.set")["sprites"][0].clone();
        out.push(json!({ "step": what, "value": value, "page": fake.slots["settings.page"], "image": cat["image"], "crop": cat["crop"] }));
    }
    let path = ports_harness::root().join("harness/out/oneko-picker-walk.json");
    std::fs::write(path, serde_json::to_vec_pretty(&json!(out)).unwrap()).unwrap();
}

#[test]
fn the_page_has_size_speed_and_petting() {
    let mut fake = Fake::new("oneko").start();
    let page = words(&fake.slots["settings.page"]);
    assert!(page.contains("Size") && page.contains("Speed") && page.contains("Petting"), "{page}");
    fake.set_widget("settings.page", "size", "64", "");
    assert_eq!(fake.last("overlay.set")["sprites"][0]["width"], 64.0);
    fake.set_widget("settings.page", "pet", "true", "");
    assert_eq!(fake.last("overlay.set")["sprites"][0]["clickable"], true);
}

#[test]
fn fps_sets_the_ticks_a_second() {
    let mut fake = Fake::new("oneko").setting("fps", json!(20)).start();
    assert_eq!(fake.last("overlay.set")["fps"], 20);
    // Startled, then running: 20 ticks a second move it twice as far in a second.
    let mut at = 0;
    for _ in 0..8 {
        frame(&mut fake, at, (20, 20));
        at += 50;
    }
    frame(&mut fake, at, (900, 32));
    for _ in 0..12 {
        at += 50;
        frame(&mut fake, at, (900, 32));
    }
    let x = fake.last("overlay.set")["sprites"][0]["x"].as_f64().unwrap();
    for _ in 0..20 {
        at += 50;
        frame(&mut fake, at, (900, 32));
    }
    assert_eq!(fake.last("overlay.set")["sprites"][0]["x"].as_f64().unwrap(), x + 200.0, "20 ticks of 10 px in a second");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"id\":\"fps\"") && page.contains("Framerate of your buddy"), "{page}");
    fake.assert_clean();
}

#[test]
fn fur_and_outline_recolour_the_sheet() {
    let folder = ports_harness::folder("oneko");
    let mut fake = Fake::new("oneko")
        .answer("assets.get", move |payload| {
            let name = payload["name"].as_str().unwrap().to_owned();
            let path = if name == "neko" { "oneko.gif".to_owned() } else { format!("sheets/{name}.png") };
            let bytes = std::fs::read(folder.join(path)).unwrap();
            ports_harness::ok(json!({ "name": name, "bytes_base64": ports_harness::base64(&bytes) }))
        })
        .answer("overlay.picture", |_| ports_harness::ok(json!({ "image": "held:1" })))
        .start();
    assert_eq!(fake.last("overlay.set")["sprites"][0]["image"], "neko", "white and black: the asset itself");
    fake.input(json!({ "kind": "widget", "slot": "settings.page", "id": "#opened", "value": "", "subject": "" }));
    let page = fake.slots["settings.page"].to_string();
    assert!(page.contains("\"color\"") && page.contains("Fur Color") && page.contains("Outline Color"), "{page}");
    fake.set_widget("settings.page", "colour.fur", "#ff8800", "");
    assert_eq!(fake.last("settings.set"), json!({ "key": "fur_color", "value": "#ff8800" }));
    assert!(!fake.called_with("overlay.picture").is_empty(), "the recoloured sheet is handed over");
    let sprite = &fake.last("overlay.set")["sprites"][0];
    assert_eq!(sprite["image"], "held:1");
    fake.set_widget("settings.page", "colour.outline", "#12", "");
    assert_eq!(fake.called_with("settings.set").len(), 1, "a half-typed colour isn't saved");
    fake.keep_drawings("oneko-colours");
    fake.assert_clean();
}

#[test]
fn an_old_stored_size_moves_into_the_setting() {
    let mut fake = Fake::new("oneko").stored("size", json!(64)).start();
    assert_eq!(fake.last("settings.set"), json!({ "key": "size", "value": 64 }));
    assert!(fake.storage.get("size").is_none(), "the stored copy is dropped");
    assert_eq!(fake.last("overlay.set")["sprites"][0]["width"], 64.0);
    fake.assert_clean();
}

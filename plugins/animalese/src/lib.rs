//! Animalese: each message that arrives in the open conversation is babbled
//! with Equicord's own Animalese samples.
//!
//! As Equicord's Animalese (GPL-3.0) does it: the 30 samples of the chosen
//! quality are fetched one after another from Equicord's Equibored repository
//! when the plugin starts; a letter is its sample (a = sound01 .. z = sound26,
//! sh = sound27, th = sound28, a comma or `?` = sound30), a letter repeated
//! is said once, each sample is sped up 2.8 times the pitch plus up to 0.15 at
//! random (a question rises over its last fifth) and laid in a 90 ms slot at
//! speed 1, in a buffer of 100 ms a letter. The babble then plays at the pitch
//! as its playback rate, at the volume as its gain.

use kit::{Host, ui};
use yapfast_pdk::http::{HttpRequest, HttpResponse};
use yapfast_pdk::json::{self, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::base64;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Where the original loads its samples: `<BASE>/<quality>/soundNN.wav`.
pub const BASE: &str = "https://raw.githubusercontent.com/Equicord/Equibored/main/sounds/animalese";
/// How many samples the original loads per quality.
pub const SOUNDS: usize = 30;
/// Yapfast plays at most ten seconds of a plugin's sound.
const LONGEST_SECONDS: f64 = 10.0;
/// The largest sound `audio.play` carries (the host's MAX_PLAYED_SOUND_BYTES).
const MOST_BYTES: usize = 512 << 10;

#[derive(Default)]
struct Animalese {
    host: Host,
    room: String,
    /// The quality folder the samples come from, once loading started.
    folder: String,
    /// The samples by index (sound01 is 0), as their own rate and channel 0.
    samples: Vec<Option<Sample>>,
    random: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub rate: u32,
    pub data: Vec<i16>,
}

/// The folder a Sound Quality loads. The original's Lowest option has the
/// value `low`, so it loads the Low samples.
pub fn folder(quality: &str) -> &'static str {
    match quality {
        "med" => "med",
        "low" | "lowest" => "low",
        _ => "high",
    }
}

/// The address of one sample, `index` from 0.
pub fn url(folder: &str, index: usize) -> String {
    format!("{BASE}/{folder}/sound{:02}.wav", index + 1)
}

/// The samples a message says, by index from 0, as the original's
/// `generateAnimalese` picks them.
pub fn sounds(text: &str) -> Vec<usize> {
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lower.len() {
        let c = lower[i];
        let next = lower.get(i + 1).copied();
        let previous = i.checked_sub(1).map(|at| lower[at]);
        if c == 's' && next == Some('h') {
            out.push(26);
            i += 1;
        } else if c == 't' && next == Some('h') {
            out.push(27);
            i += 1;
        } else if c == 'h' && matches!(previous, Some('s' | 't')) {
        } else if c == ',' || c == '?' {
            out.push(29);
        } else if Some(c) == previous {
        } else if c.is_ascii_lowercase() {
            out.push(c as usize - 'a' as usize);
        }
        i += 1;
    }
    out
}

/// A WAV file's rate and first channel, 16-bit PCM.
pub fn read_wav(file: &[u8]) -> Option<Sample> {
    if file.get(0..4)? != b"RIFF" || file.get(8..12)? != b"WAVE" {
        return None;
    }
    let small = |at: usize| file.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let word = |at: usize| file.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (mut at, mut format) = (12, None);
    while let (Some(id), Some(length)) = (file.get(at..at + 4), word(at + 4)) {
        let body = at + 8;
        let length = length as usize;
        if id == b"fmt " {
            format = Some((small(body)?, usize::from(small(body + 2)?.max(1)), word(body + 4)?, small(body + 14)?));
        } else if id == b"data" {
            let (kind, channels, rate, bits) = format?;
            if !matches!(kind, 1 | 0xfffe) || bits != 16 {
                return None;
            }
            let pcm = file.get(body..(body + length).min(file.len()))?;
            let data = pcm.chunks_exact(2 * channels).map(|frame| i16::from_le_bytes([frame[0], frame[1]])).collect();
            return Some(Sample { rate, data });
        }
        at = body + length + (length & 1);
    }
    None
}

/// The babble at the samples' own rate, as the original's buffer holds it
/// before it plays: `random` gives each letter its pitch variation, 0 to 1.
pub fn babble(text: &str, samples: &[Option<Sample>], pitch: f64, speed: f64, mut random: impl FnMut() -> f64) -> Option<(u32, Vec<i16>)> {
    let indices = sounds(text);
    if indices.is_empty() {
        return None;
    }
    let rate = samples.iter().flatten().map(|sample| sample.rate).next().unwrap_or(44_100);
    let sample_rate = f64::from(rate);
    let count = indices.len() as f64;
    let frames = ((sample_rate * (count * 0.1)).floor() as usize).max(1);
    // Only what plays before Yapfast's ten seconds end is made: the rest
    // would be cut, and a long message's whole buffer is megabytes.
    let frames = frames.min((sample_rate * pitch * LONGEST_SECONDS).ceil() as usize);
    let mut out = vec![0i16; frames];
    let letter = (sample_rate * (0.09 / speed)).floor() as usize;
    let question = text.to_lowercase().ends_with('?');
    let mut offset = 0;
    for (i, index) in indices.iter().enumerate() {
        if offset >= frames {
            break;
        }
        let Some(Some(sample)) = samples.get(*index) else { continue };
        let mut shift = 2.8 * pitch + random() * 0.15;
        let i = i as f64;
        if question && i >= count * 0.8 {
            let progress = (i - count * 0.8) / (count * 0.2);
            shift += progress * 0.1 + 0.1;
        }
        let length = (sample.data.len() as f64 / shift).floor() as usize;
        for j in 0..length {
            let from = (j as f64 * shift).floor() as usize;
            let to = offset + j;
            if from < sample.data.len() && to < frames {
                out[to] = sample.data[from];
            }
        }
        offset += letter;
    }
    Some((rate, out))
}

/// The babble as the WAV Yapfast plays: `volume` (0 to 100) as the gain and
/// the pitch as the playback rate, as the original plays its buffer. What
/// Yapfast would cut after ten seconds is left out, and a sound too large to
/// carry is carried at a fraction of its rate.
pub fn wav(rate: u32, samples: &[i16], pitch: f64, volume: f64) -> Vec<u8> {
    let played = (f64::from(rate) * pitch).round().max(1.0);
    let kept = samples.len().min((played * LONGEST_SECONDS) as usize);
    let gain = (volume / 100.0).clamp(0.0, 1.0);
    let every = (kept * 2).div_ceil(MOST_BYTES - 44).max(1);
    let rate = (played / every as f64).round() as u32;
    let data: Vec<i16> = samples[..kept]
        .chunks(every)
        .map(|part| {
            let sum: f64 = part.iter().map(|sample| f64::from(*sample)).sum();
            (sum / part.len() as f64 * gain).round().clamp(-32768.0, 32767.0) as i16
        })
        .collect();
    let bytes = (data.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for sample in data {
        out.extend(sample.to_le_bytes());
    }
    out
}

/// The original's link test, `/https?:\/\/[^\s]+/`.
pub fn has_link(text: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        text.match_indices(scheme).any(|(at, _)| text[at + scheme.len()..].chars().next().is_some_and(|c| !c.is_whitespace()))
    })
}

impl Animalese {
    /// The next sample of the folder being loaded, one after another as the
    /// original awaits each.
    fn fetch(&mut self, index: usize) {
        if index >= SOUNDS {
            return;
        }
        let tag = format!("sound:{}:{index}", self.folder);
        let request = HttpRequest::get(url(&self.folder, index));
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, request, &tag) {
            self.reply(&tag, answer);
        }
    }

    fn reply(&mut self, tag: &str, answer: HostReturn) {
        if tag == "room" {
            if let HostReturn::Ok(room) = answer
                && self.room.is_empty()
            {
                self.room = room["id"].as_str().unwrap_or_default().to_owned();
            }
            return;
        }
        let mut parts = tag.split(':');
        let (Some("sound"), Some(folder), Some(index)) = (parts.next(), parts.next(), parts.next().and_then(|i| i.parse::<usize>().ok())) else {
            return;
        };
        if folder != self.folder {
            return;
        }
        let sample = match answer {
            HostReturn::Ok(value) => json::from_value::<HttpResponse>(value)
                .ok()
                .filter(HttpResponse::is_success)
                .and_then(|response| yapfast_pdk::http::body(&response).ok())
                .and_then(|file| read_wav(&file)),
            _ => None,
        };
        // The original stops loading at the first sample that fails, and
        // plays without the ones it lacks.
        if let Some(sample) = sample {
            self.samples[index] = Some(sample);
            self.fetch(index + 1);
        }
    }

    fn random(&mut self) -> f64 {
        // xorshift64*: Math.random's job, the pitch's small wobble.
        let mut x = self.random.max(1);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.random = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn message(&mut self, event: &Event) {
        if event.room() != Some(self.room.as_str()) {
            return;
        }
        let Some(message) = event.message() else { return };
        // Discord's text, as the original reads `message.content`.
        let text = if message.body_raw.is_empty() { message.body.clone() } else { message.body_raw.clone() };
        if text.is_empty() || message.author.bot {
            return;
        }
        let limit = match self.host.integer("max_length") {
            0 => 100,
            limit => limit,
        };
        if has_link(&text) || text.encode_utf16().count() as i64 > limit || (!self.host.boolean("own") && event.is_own()) {
            return;
        }
        let (pitch, speed) = (self.host.number("pitch"), self.host.number("speed"));
        let samples = std::mem::take(&mut self.samples);
        let made = babble(&text, &samples, pitch, speed, || self.random());
        self.samples = samples;
        let Some((rate, babble)) = made else { return };
        let sound = wav(rate, &babble, pitch, self.host.number("volume"));
        kit::post(method::AUDIO_PLAY, json!({ "sound_base64": base64::encode(&sound), "volume": 100 }));
    }
}

impl Plugin for Animalese {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.random = kit::now_ms() ^ 0x9E37_79B9_7F4A_7C15;
        // The conversation already open when the plugin starts.
        if let Some(answer) = self.host.ask(method::ROOMS_SELECTED, json!({}), "room") {
            self.reply("room", answer);
        }
        // As the original's start(): the chosen quality's samples, once.
        self.folder = folder(&self.host.string("quality")).to_owned();
        self.samples = vec![None; SOUNDS];
        self.fetch(0);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        for (tag, answer) in answers.replies {
            self.reply(&tag, answer);
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        if let Input::Widget { slot, id, .. } = input
            && slot == "settings.page"
            && id == "#opened"
        {
            let form = ui::row([ui::settings_form(&["volume", "speed", "pitch", "max_length", "own", "quality"])]);
            ui::set_slot("settings.page", ui::tree(ui::group("Animalese", [form])));
        }
    }

    fn event(&mut self, _ctx: &Context<'_>, event: Event) -> Result<()> {
        match &event {
            Event::RoomSelected(_) => self.room = event.room().unwrap_or_default().to_owned(),
            Event::MessageCreate(_) => self.message(&event),
            _ => {}
        }
        Ok(())
    }
}

yapfast_plugin!(Animalese);

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(rate: u32, length: usize) -> Sample {
        Sample { rate, data: (0..length).map(|at| (at % 200) as i16 * 100 + 1).collect() }
    }

    #[test]
    fn letters_pick_the_originals_samples() {
        // a=0 .. z=25, sh=26, th=27, comma and ?=29; a repeat is said once;
        // spaces, digits and other marks are silent.
        assert_eq!(sounds("abz"), vec![0, 1, 25]);
        assert_eq!(sounds("she then"), vec![26, 4, 27, 4, 13]);
        assert_eq!(sounds("hello, ok?"), vec![7, 4, 11, 14, 29, 14, 10, 29]);
        assert_eq!(sounds("12 !! é"), Vec::<usize>::new());
        assert_eq!(sounds("AAa"), vec![0]);
    }

    #[test]
    fn links_are_found_as_the_original_finds_them() {
        assert!(has_link("see https://x.y"));
        assert!(has_link("http://a"));
        assert!(!has_link("https:// nothing"));
        assert!(!has_link("no link here"));
    }

    #[test]
    fn the_buffer_is_a_tenth_of_a_second_a_letter_with_90_ms_slots() {
        let samples: Vec<Option<Sample>> = (0..SOUNDS).map(|_| Some(sample(44_100, 11_324))).collect();
        let (rate, out) = babble("abc", &samples, 1.0, 1.0, || 0.0).unwrap();
        assert_eq!(rate, 44_100);
        assert_eq!(out.len(), (44_100.0 * (3.0 * 0.1f64)).floor() as usize);
        // Each letter starts in its own 90 ms slot, sped up 2.8 times.
        let slot = (44_100.0 * 0.09f64).floor() as usize;
        assert_eq!(out[slot], samples[1].as_ref().unwrap().data[0]);
        assert_eq!(out[slot + 1], samples[1].as_ref().unwrap().data[2]);
        // Faster speed, closer slots; a sample not loaded leaves its slot.
        let mut missing = samples.clone();
        missing[1] = None;
        let (_, gap) = babble("abc", &missing, 1.0, 1.0, || 0.0).unwrap();
        assert_eq!(gap[slot], samples[2].as_ref().unwrap().data[0], "c moves up, as the original's continue skips the step");
        assert!(babble("12", &samples, 1.0, 1.0, || 0.0).is_none());
    }

    #[test]
    fn the_wav_plays_at_the_pitch_and_fits_what_yapfast_carries() {
        let short = wav(44_100, &[1000; 4410], 1.25, 50.0);
        assert_eq!(&short[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(short[24..28].try_into().unwrap()), 55_125, "pitch is the playback rate");
        assert_eq!(i16::from_le_bytes([short[44], short[45]]), 500, "volume is the gain");
        let long = wav(44_100, &vec![1000; 44_100 * 30], 1.0, 100.0);
        assert!(long.len() <= MOST_BYTES, "{}", long.len());
        let rate = u32::from_le_bytes(long[24..28].try_into().unwrap());
        let seconds = (long.len() - 44) as f64 / 2.0 / f64::from(rate);
        assert!((seconds - 10.0).abs() < 0.01, "{seconds}");
    }

    #[test]
    fn a_wav_with_extra_chunks_is_read() {
        let mut file = Vec::new();
        file.extend(b"RIFF\0\0\0\0WAVE");
        file.extend(b"LIST");
        file.extend(3u32.to_le_bytes());
        file.extend(b"abc\0");
        file.extend(b"fmt ");
        file.extend(16u32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(44_100u32.to_le_bytes());
        file.extend(88_200u32.to_le_bytes());
        file.extend(2u16.to_le_bytes());
        file.extend(16u16.to_le_bytes());
        file.extend(b"data");
        file.extend(4u32.to_le_bytes());
        file.extend(7i16.to_le_bytes());
        file.extend((-7i16).to_le_bytes());
        assert_eq!(read_wav(&file), Some(Sample { rate: 44_100, data: vec![7, -7] }));
    }
}

//! File Upload: attached files go to a host of the person's choosing.
//!
//! Re-implemented from the behaviour of Equicord's FileUpload (GPL-3.0;
//! creations, keircn, ScattrdBlade), its hosts' requests and answers as
//! `utils/upload.ts` and `utils/sharex.ts` make and read them. The upload hook
//! holds the file; Yapfast streams it from disk as the body of the plugin's
//! `http.fetch` (`body_upload`), so it is never whole in memory; the link the
//! host answers goes into the composer (or the clipboard).

use std::collections::HashMap;

use kit::{Host, ui};
use yapfast_pdk::call::HostReturn;
use yapfast_pdk::http::HttpRequest;
use yapfast_pdk::json::{self, Value, json};
use yapfast_pdk::prelude::*;
use yapfast_pdk::wire::{UploadForm, base64};

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// Extensions a browser plays as video: the links the embed proxy wraps.
const VIDEO: &[&str] = &["mp4", "webm", "mov", "mkv", "avi", "m4v", "ogv", "wmv", "flv", "3gp", "mpeg", "mpg"];

/// A file on its way to a host.
#[derive(Clone, Debug, Default)]
struct Held {
    /// The file's name as picked.
    name: String,
    /// The name it is sent under.
    sent_as: String,
    service: String,
    /// A link known before the answer (filebin's, a plain WebDAV file's).
    known: String,
    /// A WebDAV file's path under the account, for its share.
    webdav_path: String,
}

#[derive(Default)]
struct FileUpload {
    host: Host,
    /// Files held, by upload number.
    held: HashMap<u64, Held>,
}

/// The link in a host's answer: the text itself, or a dotted path into JSON.
pub fn link_in(body: &str, path: &str) -> Option<String> {
    let body = body.trim();
    if path.trim().is_empty() {
        return body.starts_with("http").then(|| body.lines().next().unwrap_or(body).trim().to_owned());
    }
    let value: Value = json::from_str(body).ok()?;
    lookup(&value, path).and_then(|value| value.as_str().map(str::to_owned))
}

/// A dotted path (`files.0.url`, or ShareX's `files[0].url`) into JSON.
pub fn lookup<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let path = path.replace('[', ".").replace(']', "");
    let mut at = value;
    for part in path.split('.').filter(|part| !part.is_empty()) {
        at = match part.parse::<usize>() {
            Ok(index) if at.is_array() => at.get(index)?,
            _ => at.get(part)?,
        };
    }
    Some(at)
}

/// The text after a name's last dot, lowercase.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).unwrap_or_default()
}

/// Equicord's `uploadAllowedFileTypes`: empty allows every file.
pub fn allowed(list: &str, name: &str) -> bool {
    let wanted: Vec<String> = list
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|ext| ext.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|ext| !ext.is_empty())
        .collect();
    wanted.is_empty() || wanted.contains(&extension(name))
}

/// A ShareX template: `$response$` / `{response}` and `$json:path$` /
/// `{json:path}`, as `resolveShareXTemplate`.
pub fn sharex_template(template: &str, text: &str, value: &Value) -> String {
    let mut out = String::new();
    let mut rest = template.trim();
    while !rest.is_empty() {
        let next = [rest.find("$response$"), rest.find("{response}"), rest.find("$json:"), rest.find("{json:")]
            .into_iter()
            .flatten()
            .min();
        let Some(at) = next else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("$response$") || rest.starts_with("{response}") {
            out.push_str(text);
            rest = &rest[10..];
            continue;
        }
        let close = if rest.starts_with('$') { '$' } else { '}' };
        let Some(end) = rest[1..].find(close).map(|end| end + 1) else {
            out.push_str(rest);
            break;
        };
        let path = &rest[6..end];
        match lookup(value, path) {
            Some(Value::String(found)) => out.push_str(found),
            Some(Value::Null) | None => {}
            Some(found) => out.push_str(&found.to_string()),
        }
        rest = &rest[end + 1..];
    }
    out
}

/// A ShareX custom uploader config, checked as `parseShareXConfig`.
pub fn sharex_config(text: &str) -> Result<Value, String> {
    let value: Value = json::from_str(text.trim_start_matches('\u{feff}').trim()).map_err(|_| "Invalid ShareX JSON".to_owned())?;
    if !value.is_object() {
        return Err("ShareX config must be a JSON object".into());
    }
    if value["RequestURL"].as_str().is_none_or(|url| url.trim().is_empty()) {
        return Err("ShareX RequestURL is required".into());
    }
    let kinds: Vec<&str> = value["DestinationType"].as_str().unwrap_or_default().split(',').map(str::trim).filter(|kind| !kind.is_empty()).collect();
    if !kinds.is_empty() && !kinds.iter().any(|kind| *kind == "FileUploader" || *kind == "ImageUploader") {
        return Err("ShareX DestinationType must include FileUploader or ImageUploader".into());
    }
    Ok(value)
}

/// What a host's answer gives: the link, or why there is none.
pub fn answer_link(held_service: &str, status: u16, body: &str, path: &str, sharex: &Value) -> Result<String, String> {
    let value: Value = json::from_str(body.trim()).unwrap_or(Value::Null);
    let text = body.trim();
    if !(200..300).contains(&status) {
        if held_service == "sharex" {
            let said = sharex_template(sharex["ErrorMessage"].as_str().unwrap_or_default(), text, &value);
            if !said.trim().is_empty() {
                return Err(said);
            }
        }
        if held_service == "pixeldrain"
            && let Some(message) = value["message"].as_str()
        {
            return Err(message.to_owned());
        }
        return Err(format!("the host answered {status}"));
    }
    let none = || "No URL returned from upload".to_owned();
    let string = |path: &str| lookup(&value, path).and_then(Value::as_str).map(str::to_owned).filter(|s| !s.is_empty());
    match held_service {
        "zipline" => string("files.0.url").ok_or_else(none),
        "nest" => string("fileURL").ok_or_else(none),
        "ezhost" => {
            if value["success"].as_bool() != Some(true) {
                return Err(string("error").unwrap_or_else(|| "Upload failed".into()));
            }
            string("imageUrl").or_else(|| string("rawUrl")).ok_or_else(none)
        }
        "gofile" => {
            if value["status"].as_str() != Some("ok") {
                return Err(string("error").unwrap_or_else(|| "Upload failed".into()));
            }
            string("data.downloadPage").or_else(|| string("data.code").map(|code| format!("https://gofile.io/d/{code}"))).ok_or_else(none)
        }
        "tmpfiles" => {
            let url = string("data.url").filter(|_| value["status"].as_str() == Some("success")).ok_or_else(none)?;
            Ok(if url.contains("tmpfiles.org/") && !url.contains("/dl/") { url.replacen("tmpfiles.org/", "tmpfiles.org/dl/", 1) } else { url })
        }
        "buzzheavier" => match (value["code"].as_u64(), string("data.id")) {
            (Some(201), Some(id)) => Ok(format!("https://buzzheavier.com/{id}")),
            _ if !text.is_empty() => Ok(text.to_owned()),
            _ => Err(none()),
        },
        "pixelvault" => string("resource").or_else(|| string("url")).or_else(|| (!text.is_empty()).then(|| text.to_owned())).ok_or_else(none),
        "pixeldrain" => string("id").map(|id| format!("https://pixeldrain.com/u/{id}")).ok_or_else(|| string("message").unwrap_or_else(none)),
        "sharex" => {
            let configured = sharex_template(sharex["URL"].as_str().unwrap_or_default(), text, &value);
            let fallback = match &value {
                Value::Object(map) if map.contains_key("url") => value["url"].as_str().unwrap_or_default().to_owned(),
                _ => text.to_owned(),
            };
            let url = if configured.trim().is_empty() { fallback } else { configured.trim().to_owned() };
            if url.is_empty() { Err("No URL returned from ShareX uploader".into()) } else { Ok(url) }
        }
        "custom" => link_in(body, path).ok_or_else(none),
        // Catbox, Litterbox, 0x0.st and temp.sh answer the link as text.
        _ => (!text.is_empty()).then(|| text.lines().next().unwrap_or(text).trim().to_owned()).ok_or_else(none),
    }
}

/// The link as it goes out: Equicord's query stripping and embed proxy.
pub fn dress(link: &str, strip_query: bool, embed_proxy: bool) -> String {
    let mut link = link.trim().to_owned();
    if strip_query && let Some((base, _)) = link.split_once('?') {
        link = base.to_owned();
    }
    let path = link.split(['?', '#']).next().unwrap_or(&link);
    let video = VIDEO.contains(&extension(path.rsplit('/').next().unwrap_or(path)).as_str());
    if embed_proxy && video {
        link = format!("https://discord.nfp.is/?v={}", kit::text::url_encode(&link));
    }
    link
}

fn basic(user: &str, password: &str) -> String {
    format!("Basic {}", base64::encode(format!("{user}:{password}").as_bytes()))
}

/// A bin name for filebin.net from the clock and the upload's number: there is
/// no random source in a plugin, so it is a hash, not Equicord's random hex.
fn bin_name(now: u64, upload: u64, name: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in now.to_le_bytes().iter().chain(upload.to_le_bytes().iter()).chain(name.as_bytes()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:012x}", hash & 0xffff_ffff_ffff)
}

impl FileUpload {
    fn s(&self, key: &str) -> String {
        self.host.string(key).trim().to_owned()
    }

    /// The request for a held file, or what is missing from the settings.
    fn request(&self, upload: u64, held: &mut Held) -> Result<HttpRequest, String> {
        let configure = || "Please configure FileUpload settings first".to_owned();
        let name = held.sent_as.clone();
        let form = |field: &str, fields: Vec<(String, String)>| {
            Some(UploadForm { field: Some(field.to_owned()), filename: Some(name.clone()), content_type: None, fields })
        };
        let raw = |method: &str, url: String| {
            let mut request = HttpRequest::post(url).with_upload(upload, None);
            request.method = method.to_owned();
            request
        };
        let encoded = kit::text::url_encode(&name);
        Ok(match self.host.string("service").as_str() {
            "zipline" => {
                let (url, token) = (self.s("zipline_url"), self.s("zipline_token"));
                if !url.starts_with("https://") || token.is_empty() {
                    return Err(configure());
                }
                let mut request = HttpRequest::post(format!("{}/api/upload", url.trim_end_matches('/')))
                    .with_upload(upload, form("file", Vec::new()))
                    .with_header("Authorization", token);
                let folder = self.s("zipline_folder");
                if !folder.is_empty() {
                    request = request.with_header("x-zipline-folder", folder);
                }
                if self.host.boolean("zipline_strip_extension") {
                    request = request.with_header("x-zipline-extensionless", "true");
                }
                if self.host.boolean("zipline_original_name") {
                    request = request.with_header("x-zipline-original-name", "true");
                }
                request
            }
            "ezhost" => {
                let key = self.s("ezhost_key");
                if key.is_empty() {
                    return Err(configure());
                }
                HttpRequest::post("https://api.e-z.host/files").with_upload(upload, form("file", Vec::new())).with_header("key", key)
            }
            "nest" => {
                let token = self.s("nest_token");
                if token.is_empty() {
                    return Err(configure());
                }
                HttpRequest::post("https://nest.rip/api/files/upload").with_upload(upload, form("file", Vec::new())).with_header("Authorization", token)
            }
            "litterbox" => HttpRequest::post("https://litterbox.catbox.moe/resources/internals/api.php").with_upload(
                upload,
                form("fileToUpload", vec![("reqtype".into(), "fileupload".into()), ("time".into(), self.host.string("expiry"))]),
            ),
            "0x0" => HttpRequest::post("https://0x0.st").with_upload(upload, form("file", Vec::new())),
            "gofile" => {
                let token = self.s("gofile_token");
                let fields = if token.is_empty() { Vec::new() } else { vec![("token".into(), token)] };
                HttpRequest::post("https://upload.gofile.io/uploadfile").with_upload(upload, form("file", fields))
            }
            "tmpfiles" => HttpRequest::post("https://tmpfiles.org/api/v1/upload").with_upload(upload, form("file", Vec::new())),
            "buzzheavier" => raw("PUT", format!("https://w.buzzheavier.com/{encoded}")),
            "tempsh" => HttpRequest::post("https://temp.sh/upload").with_upload(upload, form("file", Vec::new())),
            "filebin" => {
                let bin = bin_name(kit::now_ms(), upload, &name);
                let url = format!("https://filebin.net/{bin}/{encoded}");
                held.known = url.clone();
                HttpRequest::post(url).with_upload(upload, form("file", Vec::new()))
            }
            "pixelvault" => {
                let key = self.s("pixelvault_key");
                if key.is_empty() {
                    return Err(configure());
                }
                HttpRequest::post("https://pixelvault.co/").with_upload(upload, form("file", Vec::new())).with_header("Authorization", key)
            }
            "pixeldrain" => {
                let mut request = raw("PUT", format!("https://pixeldrain.com/api/file/{encoded}"));
                let key = self.s("pixeldrain_key");
                if !key.is_empty() {
                    request = request.with_header("Authorization", basic("", &key));
                }
                request
            }
            "sharex" => {
                let config = sharex_config(&self.host.string("sharex_config"))?;
                let url = config["RequestURL"].as_str().unwrap_or_default().trim().to_owned();
                let fill = |value: &Value| {
                    let text = match value {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    };
                    text.replace("$filename$", &name).replace("{filename}", &name)
                };
                let pairs = |key: &str| -> Vec<(String, String)> {
                    config[key].as_object().map(|map| map.iter().map(|(k, v)| (k.clone(), fill(v))).collect()).unwrap_or_default()
                };
                let method = config["RequestMethod"].as_str().unwrap_or("POST").to_ascii_uppercase();
                let headers = pairs("Headers");
                let mut request = match config["Body"].as_str().unwrap_or("MultipartFormData").to_ascii_lowercase().as_str() {
                    "multipartformdata" | "formdata" => {
                        let field = config["FileFormName"].as_str().unwrap_or("file").to_owned();
                        HttpRequest::post(url).with_upload(upload, form(&field, pairs("Arguments")))
                    }
                    "binary" => HttpRequest::post(url).with_upload(upload, None),
                    "json" => {
                        let body: json::Map<String, Value> = pairs("Arguments").into_iter().map(|(k, v)| (k, Value::String(v))).collect();
                        let mut request = HttpRequest::post(url).with_body(Value::Object(body).to_string());
                        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
                            request = request.with_header("content-type", "application/json");
                        }
                        request
                    }
                    other => return Err(format!("Unsupported ShareX Body type: {other}")),
                };
                request.method = method;
                for (key, value) in headers {
                    if !(key.eq_ignore_ascii_case("content-type") && request.body_upload.as_ref().is_some_and(|body| body.form.is_some())) {
                        request = request.with_header(key, value);
                    }
                }
                request
            }
            "webdav" => {
                let base = self.s("webdav_url");
                if !base.starts_with("https://") {
                    return Err(configure());
                }
                let dir = self.s("webdav_directory").trim_matches('/').to_owned();
                held.webdav_path = if dir.is_empty() { name.clone() } else { format!("{dir}/{name}") };
                let encoded_dir: String = if dir.is_empty() {
                    String::new()
                } else {
                    dir.split('/').map(kit::text::url_encode).collect::<Vec<_>>().join("/") + "/"
                };
                let url = format!("{}/{encoded_dir}{encoded}", base.trim_end_matches('/'));
                held.known = url.clone();
                let mut request = raw("PUT", url).with_header("Content-Type", "application/octet-stream");
                let (user, password) = (self.s("webdav_username"), self.s("webdav_password"));
                if !user.is_empty() && !password.is_empty() {
                    request = request.with_header("Authorization", basic(&user, &password));
                }
                request
            }
            "custom" => {
                let url = self.host.string("url");
                if !url.starts_with("https://") {
                    return Err(configure());
                }
                let mut request = HttpRequest::post(url).with_upload(upload, form(&self.host.string("field"), Vec::new()));
                let header = self.host.string("header");
                if !header.trim().is_empty() {
                    request = request.with_header(header.trim(), self.host.string("token"));
                }
                request
            }
            _ => {
                let mut fields = vec![("reqtype".into(), "fileupload".into())];
                let hash = self.s("catbox_userhash");
                if !hash.is_empty() {
                    fields.push(("userhash".into(), hash));
                }
                HttpRequest::post("https://catbox.moe/user/api.php").with_upload(upload, form("fileToUpload", fields))
            }
        })
    }

    /// Nextcloud's or ownCloud's public link for a file just put there.
    fn webdav_share(&mut self, upload: u64, held: &Held) -> bool {
        let base = self.s("webdav_url");
        // https://host/remote.php/... -> https://host
        let origin = base.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
        let version = if self.host.string("webdav_server") == "owncloud" { "v1" } else { "v2" };
        let body = format!("path={}&shareType=3&permissions=1", kit::text::url_encode(&format!("/{}", held.webdav_path)));
        let mut request = HttpRequest::post(format!("{origin}/ocs/{version}.php/apps/files_sharing/api/v1/shares?format=json"))
            .with_body(body)
            .with_header("OCS-APIRequest", "true")
            .with_header("Content-Type", "application/x-www-form-urlencoded");
        let (user, password) = (self.s("webdav_username"), self.s("webdav_password"));
        if !user.is_empty() && !password.is_empty() {
            request = request.with_header("Authorization", basic(&user, &password));
        }
        self.held.insert(upload, held.clone());
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, &request, &format!("share:{upload}")) {
            self.shared(upload, answer);
        }
        true
    }

    fn shared(&mut self, upload: u64, answer: HostReturn) {
        let held = self.held.remove(&upload).unwrap_or_default();
        let base = self.s("webdav_url");
        let origin = base.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
        let link = match kit::body_text(answer) {
            Ok((status, body)) if (200..300).contains(&status) => {
                let value: Value = json::from_str(&body).unwrap_or(Value::Null);
                match value["ocs"]["data"]["token"].as_str().filter(|token| !token.is_empty()) {
                    Some(token) => {
                        let page = value["ocs"]["data"]["url"].as_str().map(str::to_owned).unwrap_or_else(|| format!("{origin}/s/{token}"));
                        let direct = if self.host.string("webdav_server") == "owncloud" {
                            format!("{origin}/remote.php/dav/public-files/{token}")
                        } else {
                            format!("{origin}/public.php/dav/files/{token}")
                        };
                        Ok(match self.host.string("webdav_share").as_str() {
                            "direct-download" => direct,
                            "markdown" => format!("[{}]({direct})", held.sent_as),
                            _ => page,
                        })
                    }
                    None => Err("Failed to create public share: no token in response".to_owned()),
                }
            }
            Ok((status, _)) => Err(format!("Failed to create public share: {status}")),
            Err(why) => Err(format!("Failed to create public share: {why}")),
        };
        self.finish(upload, &held, link);
    }

    fn uploaded(&mut self, upload: u64, answer: HostReturn) {
        let held = self.held.remove(&upload).unwrap_or_default();
        let result = match kit::body_text(answer) {
            Ok((status, body)) => {
                if held.service == "webdav" && (200..300).contains(&status) {
                    if self.host.string("webdav_server") != "generic" && self.webdav_share(upload, &held) {
                        return;
                    }
                    Ok(held.known.clone())
                } else if held.service == "filebin" && (200..300).contains(&status) {
                    Ok(held.known.clone())
                } else {
                    let sharex = sharex_config(&self.host.string("sharex_config")).unwrap_or(Value::Null);
                    answer_link(&held.service, status, &body, &self.host.string("path"), &sharex)
                }
            }
            Err(why) => Err(why),
        };
        self.finish(upload, &held, result);
    }

    /// The link into the message (or the clipboard), or the file to Discord.
    fn finish(&mut self, upload: u64, held: &Held, result: Result<String, String>) {
        match result {
            Ok(link) => {
                let link = dress(&link, self.host.boolean("strip_query"), self.host.boolean("embed_proxy"));
                let copy = self.host.boolean("auto_copy");
                if copy {
                    kit::post(method::CLIPBOARD_WRITE, json!({ "text": link }));
                }
                if self.host.boolean("insert") {
                    let shown = if self.host.boolean("angle") && !link.starts_with('[') { format!("<{link}>") } else { link };
                    let insert = if self.host.boolean("spoiler") { format!("||{shown}|| ") } else { format!("{shown} ") };
                    kit::post(method::UPLOADS_FINISH, json!({ "upload": upload, "send": "nothing", "insert": insert }));
                    if copy {
                        ui::toast("Upload successful, URL copied to clipboard");
                    }
                } else {
                    kit::post(method::UPLOADS_FINISH, json!({ "upload": upload, "send": "nothing" }));
                    ui::toast(if copy { "Upload successful, URL copied to clipboard" } else { "Upload successful" });
                }
            }
            Err(why) => {
                ui::toast(&format!("Upload failed: {why}; {} goes to Discord as usual", held.name));
                kit::post(method::UPLOADS_FINISH, json!({ "upload": upload, "send": "original" }));
            }
        }
    }

    /// The page: Equicord's groups (Upload Service with the chosen host's own
    /// settings, Upload Behavior, Discord Integration).
    fn page(&self) {
        let form = |keys: &[&str]| ui::row([ui::settings_form(keys)]);
        let mut rows = ui::group("Upload service", [form(&[
            "service", "zipline_url", "zipline_token", "zipline_folder", "zipline_strip_extension", "zipline_original_name",
            "ezhost_key", "nest_token", "catbox_userhash", "expiry", "gofile_token", "pixelvault_key", "pixeldrain_key",
            "sharex_config", "webdav_url", "webdav_username", "webdav_password", "webdav_directory", "webdav_server", "webdav_share",
            "url", "field", "header", "token", "path",
        ])]);
        if self.host.string("service") == "sharex" {
            rows.push(ui::row([ui::setting(
                "ShareX Config Actions",
                "Validate the pasted config",
                ui::small(ui::secondary("sharex.check", "Validate")),
            )]));
        }
        rows.extend(ui::group("Upload behavior", [form(&["strip_query", "embed_proxy", "original_name", "auto_copy", "insert", "angle", "spoiler"])]));
        rows.extend(ui::group("Discord integration", [form(&["when", "over_mb", "allowed_types"])]));
        ui::set_slot("settings.page", ui::tree(rows));
    }
}

impl Plugin for FileUpload {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        self.page();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        let answers = self.host.absorb(ctx);
        let touched = answers.touched();
        for (tag, answer) in answers.replies {
            if let Some(upload) = tag.strip_prefix("upload:").and_then(|id| id.parse().ok()) {
                self.uploaded(upload, answer);
            } else if let Some(upload) = tag.strip_prefix("share:").and_then(|id| id.parse().ok()) {
                self.shared(upload, answer);
            }
        }
        if touched {
            self.page();
        }
    }

    fn input(&mut self, _ctx: &Context<'_>, input: Input) {
        let Input::Widget { slot, id, .. } = input else { return };
        if slot != "settings.page" {
            return;
        }
        match id.as_str() {
            "#opened" => self.page(),
            "sharex.check" => match sharex_config(&self.host.string("sharex_config")) {
                Ok(_) => ui::toast("ShareX config is valid"),
                Err(why) => ui::toast(&why),
            },
            _ => {}
        }
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(file) = hook.attachment() else { return Ok(HookOutcome::unchanged()) };
        if file.upload == 0 {
            return Ok(HookOutcome::unchanged());
        }
        let over = (self.host.number("over_mb").max(0.0) * 1024.0 * 1024.0) as u64;
        if self.host.string("when") == "over" && file.bytes <= over {
            return Ok(HookOutcome::unchanged());
        }
        if !allowed(&self.host.string("allowed_types"), &file.name) {
            ui::toast("File type not allowed by current filter");
            return Ok(HookOutcome::unchanged());
        }
        let sent_as = if self.host.boolean("original_name") || file.name.is_empty() {
            file.name.clone()
        } else {
            match extension(&file.name) {
                ext if ext.is_empty() => "upload".to_owned(),
                ext => format!("upload.{ext}"),
            }
        };
        let mut held = Held { name: file.name.clone(), sent_as, service: self.host.string("service"), ..Held::default() };
        let request = match self.request(file.upload, &mut held) {
            Ok(request) => request,
            Err(why) => {
                ui::toast(&why);
                return Ok(HookOutcome::unchanged());
            }
        };
        self.held.insert(file.upload, held);
        if let Some(answer) = self.host.ask(method::HTTP_FETCH, &request, &format!("upload:{}", file.upload)) {
            // Refused at once: the file goes as it was picked.
            self.held.remove(&file.upload);
            if let HostReturn::Denied { reason } | HostReturn::Error { message: reason } = answer {
                ui::toast(&format!("Upload failed: {reason}"));
            }
            return Ok(HookOutcome::unchanged());
        }
        Ok(HookOutcome::hold(file))
    }
}

yapfast_plugin!(FileUpload);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(link_in("https://files.catbox.moe/abc.png\n", "").unwrap(), "https://files.catbox.moe/abc.png");
        assert_eq!(link_in("error", ""), None);
        assert_eq!(link_in(r#"{"files":[{"url":"https://z.example/u/1.png"}]}"#, "files.0.url").unwrap(), "https://z.example/u/1.png");
    }

    #[test]
    fn each_hosts_answer() {
        let none = Value::Null;
        assert_eq!(answer_link("zipline", 200, r#"{"files":[{"url":"https://z/u/a.png"}]}"#, "", &none).unwrap(), "https://z/u/a.png");
        assert_eq!(answer_link("nest", 200, r#"{"fileURL":"https://nest.rip/a"}"#, "", &none).unwrap(), "https://nest.rip/a");
        assert_eq!(answer_link("ezhost", 200, r#"{"success":true,"rawUrl":"https://r.e-z.host/a"}"#, "", &none).unwrap(), "https://r.e-z.host/a");
        assert_eq!(answer_link("ezhost", 200, r#"{"success":false,"error":"bad key"}"#, "", &none).unwrap_err(), "bad key");
        assert_eq!(answer_link("gofile", 200, r#"{"status":"ok","data":{"code":"Ab1"}}"#, "", &none).unwrap(), "https://gofile.io/d/Ab1");
        assert_eq!(
            answer_link("tmpfiles", 200, r#"{"status":"success","data":{"url":"https://tmpfiles.org/123/a.png"}}"#, "", &none).unwrap(),
            "https://tmpfiles.org/dl/123/a.png"
        );
        assert_eq!(answer_link("buzzheavier", 201, r#"{"code":201,"data":{"id":"xyz"}}"#, "", &none).unwrap(), "https://buzzheavier.com/xyz");
        assert_eq!(answer_link("pixeldrain", 201, r#"{"id":"q1"}"#, "", &none).unwrap(), "https://pixeldrain.com/u/q1");
        assert_eq!(answer_link("pixeldrain", 413, r#"{"message":"too big"}"#, "", &none).unwrap_err(), "too big");
        assert_eq!(answer_link("pixelvault", 200, r#"{"resource":"https://pixelvault.co/a"}"#, "", &none).unwrap(), "https://pixelvault.co/a");
        assert_eq!(answer_link("tempsh", 200, "https://temp.sh/a/b.png\n", "", &none).unwrap(), "https://temp.sh/a/b.png");
        assert_eq!(answer_link("catbox", 500, "oops", "", &none).unwrap_err(), "the host answered 500");
    }

    #[test]
    fn sharex() {
        let config = sharex_config(r#"{"DestinationType":"ImageUploader, FileUploader","RequestURL":"https://x.example/up","URL":"https://x.example/$json:files[0].name$","ErrorMessage":"{json:error}"}"#).unwrap();
        assert_eq!(answer_link("sharex", 200, r#"{"files":[{"name":"a.png"}]}"#, "", &config).unwrap(), "https://x.example/a.png");
        assert_eq!(answer_link("sharex", 400, r#"{"error":"quota"}"#, "", &config).unwrap_err(), "quota");
        assert_eq!(sharex_template("{response}!", "ok", &Value::Null), "ok!");
        assert!(sharex_config(r#"{"DestinationType":"TextUploader","RequestURL":"https://x"}"#).is_err());
        assert_eq!(sharex_config("nope").unwrap_err(), "Invalid ShareX JSON");
    }

    #[test]
    fn dressing_and_filters() {
        assert_eq!(dress("https://f.example/a.png?x=1", true, false), "https://f.example/a.png");
        assert_eq!(dress("https://f.example/a.mp4", false, true), "https://discord.nfp.is/?v=https%3A%2F%2Ff.example%2Fa.mp4");
        assert_eq!(dress("https://f.example/a.png", false, true), "https://f.example/a.png");
        assert!(allowed("", "a.exe") && allowed("png, .JPG", "b.jpg") && !allowed("png,jpg", "c.gif"));
        assert_eq!(bin_name(1, 2, "a").len(), 12);
    }
}

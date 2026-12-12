//! Fix File Extensions: files with an extension Discord can't preview go up
//! under one it can.
//!
//! Re-implemented from the behaviour of Equicord's FixFileExtensions
//! (GPL-3.0); no code of it is used. Only the name changes, never the bytes.

use kit::{Host, field};
use yapfast_pdk::hook::{AttachmentPending, HookSubject};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");

/// (new extension, old ones).
const BUILT_IN: [(&str, &[&str]); 7] = [
    (".ogg", &[".ogv", ".oga", ".ogx", ".ogm", ".spx", ".aac", ".wma"]),
    (".jpg", &[".jpe", ".jif", ".jfi", ".pjpeg", ".pjp", ".bmp", ".tiff", ".tif"]),
    (".svg", &[".svgz", ".ai", ".eps"]),
    (".mp4", &[".m4v", ".m4r", ".m4p", ".avi", ".mkv", ".wmv", ".flv", ".3gp"]),
    (".m4a", &[".m4b", ".aiff"]),
    (".mov", &[".movie", ".qt", ".asf", ".rm", ".rmvb"]),
    (".png", &[".ico", ".cur"]),
];

#[derive(Default)]
struct Fix {
    host: Host,
}

/// Where a name's extension starts: `.tar.gz` and its kind count as one.
pub fn extension_at(name: &str) -> Option<usize> {
    let lower = name.to_ascii_lowercase();
    if let Some(at) = lower.rfind(".tar.") {
        return Some(at);
    }
    name.rfind('.').filter(|at| *at > 0)
}

/// The name under the right extension, or `None` if it stays.
pub fn fixed(name: &str, own: &[(String, String)], defaults: bool) -> Option<String> {
    let at = extension_at(name)?;
    let (stem, ext) = name.split_at(at);
    let lower = ext.to_ascii_lowercase();
    let target = own
        .iter()
        .find(|(from, _)| from.to_ascii_lowercase() == lower)
        .map(|(_, to)| to.as_str())
        .or_else(|| {
            defaults
                .then(|| BUILT_IN.iter().find(|(_, olds)| olds.contains(&lower.as_str())).map(|(new, _)| *new))
                .flatten()
        })?;
    (target != ext).then(|| format!("{stem}{target}"))
}

fn dotted(text: String) -> String {
    let text = text.trim().to_owned();
    if text.is_empty() || text.starts_with('.') { text } else { format!(".{text}") }
}

impl Plugin for Fix {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        // A hook has 25 ms: the settings it reads are read now.
        self.host.read_all();
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }

    fn hook(&mut self, _ctx: &Context<'_>, hook: HookRequest) -> Result<HookOutcome> {
        let Some(file) = hook.attachment().filter(|_| hook.hook == HookKind::AttachmentPreUpload) else {
            return Ok(HookOutcome::unchanged());
        };
        let own: Vec<(String, String)> = self
            .host
            .rows("rules")
            .iter()
            .map(|row| (dotted(field(row, "from")), dotted(field(row, "to"))))
            .filter(|(from, to)| !from.is_empty() && !to.is_empty())
            .collect();
        match fixed(&file.name, &own, self.host.boolean("defaults")) {
            Some(name) => Ok(HookOutcome::changed(HookSubject::Attachment(AttachmentPending { name, ..file.clone() }))),
            None => Ok(HookOutcome::unchanged()),
        }
    }
}

yapfast_plugin!(Fix);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_are_mapped_and_tar_is_left() {
        assert_eq!(fixed("clip.M4V", &[], true).as_deref(), Some("clip.mp4"));
        assert_eq!(fixed("a.b.jpe", &[], true).as_deref(), Some("a.b.jpg"));
        assert_eq!(fixed("photo.png", &[], true), None);
        assert_eq!(fixed("noext", &[], true), None);
        assert_eq!(fixed("x.tar.gz", &[], true), None);
        assert_eq!(fixed("a.bmp", &[], false), None);
        assert_eq!(fixed("a.bmp", &[(".bmp".into(), ".png".into())], true).as_deref(), Some("a.png"));
    }
}

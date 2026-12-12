#!/usr/bin/env python3
"""Writes each port's README.md from its manifest and port.json.

    scripts/readme.py [name ...]

port.json holds what a manifest can't say: the original(s) it ports, with
authors, link and licence; `differs`, the ways it behaves differently; and
`notes`, anything else a person installing it should know. The settings,
commands, permissions and hosts come from the manifest, so the README can't
drift from what the plugin declares.
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

SHOWN = {
    # The install review's own sentences: crates/yapfast-plugins/src/page.rs
    # `capability`, which docs/plugins/permissions.md words the same.
    'storage': 'Keeps its own data',
    'messages.read': 'Reads your messages',
    'messages.intercept': 'Can change what you send',
    'messages.send': 'Can send messages as you',
    'messages.send.background': 'Sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.',
    'messages.retain': "Keeps messages after they're deleted",
    'messages.filter': 'Can hide messages from you',
    'people.read': "Reads people's profiles",
    'servers.read': 'Reads server details',
    'servers.manage': 'Can change servers you manage',
    'presence.write': 'Changes your status',
    'notifications.manage': 'Can mute and mark things read',
    'typing.intercept': "Can hide that you're typing",
    'uploads.intercept': 'Can read and change files you upload, or send them to another site instead',
    'media.read': 'Reads attachments and pictures',
    'files.save': 'Saves files where you choose',
    'files.open': 'Reads files you pick for it',
    'voice.read': 'Sees your calls',
    'voice.control': 'Changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you',
    'voice.camera': "Can turn on your camera in calls without asking you each time; you're asked the first time",
    'voice.screen': "Can share your screen or a window in calls without asking you each time; you're asked the first time",
    'notifications.intercept': 'Sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb',
    'relationships.write': 'Adds and removes friends, answers friend requests and makes friend invites',
    'audio.play': 'Plays sounds and speech',
    'audio.speak': 'Plays sounds and speech',
    'microphone': "Records your microphone when it asks: you're asked the first time, and a red bar shows while it does, with Stop",
    'notifications': 'Shows notifications',
    'clipboard.write': 'Copy text to your clipboard when you click something in it',
    'ui.modify': "Can change Yapfast's interface",
    'network': 'Connects to the sites it lists, and can have Discord open links to them as you',
    'network.local': 'Connects to an app on this computer',
    'open.app': 'Opens other apps',
    'messages.attach': 'Sends files it makes with the messages it sends, as you',
    'activity.set': 'Shows an activity of its own on your profile, which everyone who sees you on Discord sees',
    'profile.write': "Can change your bio, pronouns and custom status; you're asked the first time",
    'keybinds': 'Offers actions you can bind to keys; it never sees your keys',
    'sounds.replace': "Replaces Yapfast's sounds with its own, and sets how loud they play",
    'voice.soundboard': 'Plays soundboard sounds into your calls, which everyone in the call hears',
    'messages.search': "Searches your messages through Discord's search, as the search box does",
    'drafts.read': 'Reads what you type before you send it, and the drafts you left',
    'account.sessions': 'Sees the devices signed in to your account and where they are',
    'spotify.control': 'Sees and controls what your Spotify plays',
    'spotify.overrides': "Can skip Discord's Spotify Premium check for Listen Along, stop Discord pausing Spotify while you talk, and keep your song shown while you're idle",
    'links.offer': 'Is told about links you click on the sites it lists, and offers an app to open them',
    'window.title': "Adds a few words to the window's title",
    'switcher.rank': 'Sees what you search in the quick switcher and what it finds, and can reorder it',
    'app.timing': 'Reads how long Yapfast took to start',
    'relationships.read': 'Sees friends being added and removed, friend requests, and who Discord ranks you closest to',
    'images.web': 'Shows pictures from the sites it lists',
    'overlay': "Draws moving pictures over Yapfast's window; clicks go through them",
    'oauth.login': 'Asks you to sign in to another site in your browser, such as Spotify, and uses that account as you',
    'activity.read': "Sees which game you're playing as you start and stop it, even when you hide it",
    'fs.folder': 'Reads the files in a folder you choose',
    'fs.full': 'Reads every file in your home folder or disk',
    'net.any': 'Can send your data to any website',
    'net.listen': 'Lets apps on this computer connect to it',
    'messages.send.agent': 'Sends messages as you without you pressing a key, as an agent',
    'net.socket': 'Can open raw connections to any server, and send whatever it holds there',
    'keys.read': 'Sees which keys you press anywhere in Yapfast (not what you type into other apps)',
    'channels.decorate': 'Marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation',
    'startup.open': 'Opens a conversation or page of its choice when Yapfast starts',
}


def shown(capability):
    """The install sentence, lower-cased to follow the capability's name."""
    if capability.startswith('network.local:'):
        return 'connects to an app on this computer, on port ' + capability.split(':', 1)[1]
    text = SHOWN.get(capability, 'Uses ' + capability)
    return text[0].lower() + text[1:]


def settings_table(manifest):
    rows = []
    for setting in manifest.get("settings", []):
        default = setting.get("default")
        kind = setting["type"]
        if kind == "list":
            fields = ", ".join(field["label"] for field in setting.get("fields", []))
            what = f"A list: {fields}"
        elif kind == "select":
            labels = [o["label"] if isinstance(o, dict) else o for o in setting.get("options", [])]
            what = " / ".join(labels)
            if default is not None:
                chosen = next(
                    (o["label"] for o in setting["options"] if isinstance(o, dict) and o["value"] == default),
                    default,
                )
                what += f" (default: {chosen})"
        elif kind == "bool":
            what = "On" if default else "Off"
            what = f"Switch, {what.lower()} by default"
        else:
            what = kind
            if default not in (None, ""):
                what += f", default {default}"
        description = setting.get("description", "")
        rows.append(f"| {setting['label']} | {what}{'. ' + description if description else ''} |")
    if not rows:
        return ""
    return "## Settings\n\n| Setting | |\n| --- | --- |\n" + "\n".join(rows) + "\n"


def write(folder):
    manifest = json.loads((folder / "yapfast-plugin.json").read_text())
    port = json.loads((folder / "port.json").read_text())
    out = [
        f"# {manifest['name']}\n",
        "> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.\n",
        manifest["description"] + "\n",
    ]
    credits = []
    for original in port["original"]:
        authors = ", ".join(original.get("authors", []))
        credits.append(
            f"[{original['name']}]({original['url']}) ({original['mod']}"
            + (f", by {authors}" if authors else "")
            + f", {original['license']})"
        )
    if credits:
        out.append(
            "**Port of** "
            + "; ".join(credits)
            + ". Re-implemented from the original's behaviour; no code of it is used.\n"
        )
        if port.get("credits"):
            out.append(port["credits"] + "\n")
    else:
        # A plugin with no original anywhere (port.json `made_for`).
        out.append("**Made for Yapfast.** " + port.get("credit", "No other mod has this plugin.") + "\n")
    table = settings_table(manifest)
    if table:
        out.append(table)
    commands = manifest.get("commands", [])
    if commands:
        out.append("## Commands\n")
        for command in commands:
            options = " ".join(
                f"{o['name']}" + ("" if o.get("required") else "?") for o in command.get("options", [])
            )
            out.append(f"- `/{command['name']}{(' ' + options) if options else ''}`: {command['description']}")
        out.append("")
    keybinds = manifest.get("keybinds", [])
    if keybinds:
        out.append("## Keybinds\n")
        out.extend(f"- {k['label']} (Settings → Keybinds)" for k in keybinds)
        out.append("")
    permissions = manifest.get("permissions", {})
    capabilities = permissions.get("capabilities", [])
    out.append("## Permissions\n")
    out.extend(f"- `{c}`: {shown(c)}" for c in capabilities)
    hosts = permissions.get("network", [])
    if hosts:
        out.append(f"- hosts: {', '.join('`' + h + '`' for h in hosts)}")
    out.append("")
    differs = port.get("differs", [])
    if differs:
        out.append("## What differs from the original\n" if credits else "## What it can't do yet\n")
        out.extend(f"- {line}" for line in differs)
        out.append("")
    notes = port.get("notes", [])
    if notes:
        out.append("## Notes\n")
        out.extend(f"- {line}" for line in notes)
        out.append("")
    (folder / "README.md").write_text("\n".join(out))


names = sys.argv[1:] or [p.name for p in (ROOT / "plugins").iterdir() if (p / "port.json").exists()]
for name in names:
    write(ROOT / "plugins" / name)
    print("readme", name)

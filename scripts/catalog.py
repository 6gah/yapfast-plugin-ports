#!/usr/bin/env python3
"""Builds catalog.json and the registry folder from the plugins' own files.

    scripts/catalog.py [--rev COMMIT] [--repo URL]

Each plugins/<name>/ gives its manifest (yapfast-plugin.json), its module
(plugin.wasm, hashed here) and port.json (the original it ports, the category
and tags). The output is:

- catalog.json: every entry, in one file, for people and tools to read. Each
  entry carries `ported_from`, the originals it ports ({mod, name, url}), and
  `import` when port.json has one (docs/import-maps.md).
- registry/: the layout Yapfast's marketplace reads (docs/plugins/marketplace.md):
  plugins/<id>.json, icons/<id>.webp and index.json.

An entry pins a commit, so a new module is listed by committing it first and
then running this with --rev set to that commit (HEAD by default): the commit
that adds the catalog changes no plugin file, so the pin still holds.
"""

import argparse
import hashlib
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
REPO = "https://github.com/6gah/yapfast-plugin-ports"


def ported_from(port):
    """What the plugin was ported from, as the marketplace lists it: each
    original's mod, name and address. A plugin with no original is listed
    with none, which Yapfast shows as Original."""
    return [
        {"mod": item["mod"], "name": item["name"], "url": item["url"]}
        for item in port.get("original", [])
        if item.get("mod") and item.get("name") and item.get("url")
    ]


def entry(folder, rev, repo):
    manifest = json.loads((folder / "yapfast-plugin.json").read_text())
    port = json.loads((folder / "port.json").read_text())
    wasm = folder / manifest.get("wasm", "plugin.wasm")
    permissions = manifest.get("permissions", {})
    listed = {
        "kind": "plugin",
        "api": manifest["api"],
        "id": manifest["id"],
        "name": manifest["name"],
        "version": manifest["version"],
        "description": manifest["description"],
        "authors": manifest.get("authors", []),
        "repo": repo,
        "path": f"plugins/{folder.name}",
        "rev": rev,
        "sha256": hashlib.sha256(wasm.read_bytes()).hexdigest(),
        "category": port["category"],
        "tags": port.get("tags", []),
        "ported_from": ported_from(port),
        "source": repo,
        "license": manifest["license"],
        "icon": f"icons/{manifest['id']}.webp",
        "permissions": {
            "capabilities": permissions.get("capabilities", []),
            "network": permissions.get("network", []),
        },
    }
    # How Yapfast's "Bring from another client" matches the plugin and brings its
    # settings over: the names clients store it under, and their keys to ours.
    if port.get("import"):
        listed["import"] = port["import"]
    return listed, port


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rev", default="HEAD")
    parser.add_argument("--repo", default=REPO)
    parser.add_argument("--out", default=str(ROOT))
    args = parser.parse_args()
    rev = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", args.rev], check=True, capture_output=True, text=True
    ).stdout.strip()
    out = pathlib.Path(args.out)
    registry = out / "registry"
    (registry / "plugins").mkdir(parents=True, exist_ok=True)
    (registry / "icons").mkdir(parents=True, exist_ok=True)
    catalog = []
    ids = []
    for folder in sorted((ROOT / "plugins").iterdir()):
        if not (folder / "yapfast-plugin.json").exists():
            continue
        if not (folder / "port.json").exists():
            print(f"skip {folder.name}: no port.json yet", file=sys.stderr)
            continue
        listed, port = entry(folder, rev, args.repo)
        ids.append(listed["id"])
        (registry / "plugins" / f"{listed['id']}.json").write_text(json.dumps(listed, indent=2) + "\n")
        icon = folder / "icon.webp"
        if icon.exists():
            (registry / "icons" / f"{listed['id']}.webp").write_bytes(icon.read_bytes())
        catalog.append({**listed, "port": port})
    (registry / "index.json").write_text(
        json.dumps({"api": 1, "plugins": ids, "delisted": []}, indent=2) + "\n"
    )
    (out / "catalog.json").write_text(json.dumps({"version": 1, "plugins": catalog}, indent=2) + "\n")
    print(f"{len(catalog)} plugins pinned at {rev}")


if __name__ == "__main__":
    main()

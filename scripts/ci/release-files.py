# SPDX-License-Identifier: AGPL-3.0-or-later
"""Names this copy's Windows installers for their build and writes the
manifest.json the app's Version page installs from (concat-host's updates.rs).

    release-files.py STAGE VERSION BUILD TAG OWNER/REPO
"""

import hashlib
import json
import pathlib
import sys

stage, version, build, tag, repo = sys.argv[1:]
stage = pathlib.Path(stage)
kinds = {}
for kind, ending in (("setup", "-setup.exe"), ("msi", ".msi")):
    made = stage / f"Concat-{version}-windows-x86_64{ending}"
    named = stage / f"Concat-{version}-ban-{build}-windows-x86_64{ending}"
    made.rename(named)
    data = named.read_bytes()
    kinds[kind] = {
        "file": named.name,
        "url": f"https://github.com/{repo}/releases/download/{tag}/{named.name}",
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }
manifest = {
    "schema": 2,
    "version": version,
    "tag": tag,
    "binaries": {"windows": {"x86_64": kinds}},
}
(stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

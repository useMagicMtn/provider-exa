#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release --locked
python3 - <<'PY'
import hashlib
import io
import json
import os
import platform
import tarfile
import tomllib
from pathlib import Path

crate = tomllib.loads(Path("Cargo.toml").read_text())["package"]
name = crate["name"].removeprefix("magicmtn-provider-")
system = {"Darwin": "macos", "Linux": "linux"}[platform.system()]
arch = {"arm64": "aarch64", "aarch64": "aarch64", "x86_64": "x86_64"}[platform.machine()]
binary = (Path(os.getenv("CARGO_TARGET_DIR", "target")) / "release" / crate["name"]).read_bytes()
manifest = {
    "name": name,
    "version": crate["version"],
    "protocol_version": crate["metadata"]["magicmtn"]["protocol-version"],
    "os": system,
    "arch": arch,
    "sha256": hashlib.sha256(binary).hexdigest(),
}

output = Path("dist") / f"{name}-{crate['version']}-{system}-{arch}.tar.gz"
output.parent.mkdir(exist_ok=True)
with tarfile.open(output, "w:gz", format=tarfile.USTAR_FORMAT) as archive:
    for path, content, mode in [
        ("package.json", json.dumps(manifest).encode(), 0o644),
        ("provider", binary, 0o755),
        ("LICENSE", Path("LICENSE").read_bytes(), 0o644),
    ]:
        info = tarfile.TarInfo(path)
        info.mode = mode
        info.size = len(content)
        archive.addfile(info, io.BytesIO(content))
print(output)
PY

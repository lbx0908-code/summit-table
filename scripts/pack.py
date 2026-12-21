import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib
import tempfile
import shutil
import zipfile

target = sys.argv[1]
spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))
package = next(item for item in spec["packages"] if item["target"] == target)
manifest = {key: spec[key] for key in (
    "id", "name", "names", "version", "description", "descriptions", "runtime", "color"
)}
manifest.update(schema=1, icon="icon.png", **package)
out = Path("dist")
out.mkdir(exist_ok=True)
entry = package["entry"]
binary = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / target / "release" / Path(entry).name
def release_bytes():
    # Keep the original build intact. The local SDK can leave source paths in symbols.
    if target.endswith("apple-darwin") and sys.platform == "darwin":
        with tempfile.TemporaryDirectory(dir=out) as tmp:
            clean = Path(tmp) / "summit-table"
            shutil.copy2(binary, clean)
            subprocess.run(["strip", "-S", "-x", clean], check=True)
            subprocess.run(["codesign", "--force", "--sign", "-", clean], check=True)
            subprocess.run(["codesign", "--verify", "--strict", clean], check=True)
            return clean.read_bytes()
    return binary.read_bytes()

files = {
    entry: release_bytes(),
    "icon.png": Path(spec["icon"]).read_bytes(),
    "manifest.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode(),
    "licenses/scoreboard-OFL.txt": Path("assets/OFL.txt").read_bytes(),
    "licenses/GAME.txt": Path("LICENSE").read_bytes(),
    "licenses/ASSETS.md": Path("ASSETS.md").read_bytes(),
    "licenses/poker-chips-CC0.txt": Path("assets/chips/CREDITS.txt").read_bytes(),
}
metadata = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
if target == "aarch64-unknown-linux-gnu":
    metadata.extend(["--features", "gizlet-os"])
tree = json.loads(subprocess.check_output(metadata))
for dep in tree["packages"]:
    if dep["name"] == "summit-table":
        continue
    base = Path(dep["manifest_path"]).parent
    notices = [file for pattern in ("LICENSE*", "COPYING*", "UNLICENSE*") for file in base.glob(pattern) if file.is_file()]
    if dep["name"] == "raylib-sys":
        notices.extend([base / "raylib" / "LICENSE"])
    for file in notices:
        dest = f"licenses/{dep['name']}-{dep['version']}/{file.relative_to(base).as_posix()}"
        files[dest] = file.read_bytes()
files["CHECKSUMS"] = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())).encode()
output = out / "{id}-{version}-{target}-{tier}.gzl".format(**manifest)
with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED) as archive:
    for name, data in sorted(files.items()):
        info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
        info.create_system = 3
        info.external_attr = (0o100755 if name == entry else 0o100644) << 16
        archive.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED)
print(output)

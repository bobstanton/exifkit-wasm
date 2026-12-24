import json
from pathlib import Path
import re
import subprocess


licenses = {
    "exifkit": "LICENSE",
    "adler2": "LICENSE-0BSD",
    "miniz_oxide": "LICENSE-MIT.md",
    "libm": "LICENSE.txt",
}

metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1"]
))
packages = metadata["packages"]
versions = [p["version"] for p in packages if p["name"] == "exifkit"]
if len(versions) != 1 or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", versions[0]):
    raise SystemExit("Expected one stable exifkit version in Cargo.lock.")

heading, copyright, terms = Path("LICENSE").read_text().strip().split("\n\n", 2)
credits = [f"exifkit-wasm\n{copyright}"]
blocks = []
for package in packages:
    name = package["name"]
    if package["id"] == metadata["resolve"]["root"]:
        continue
    if name not in licenses:
        raise SystemExit(f"Review the license for {name} before releasing.")
    path = Path(package["manifest_path"]).parent / licenses[name]
    label = f'{name}-{package["version"]}'
    text = path.read_text().strip()
    sections = text.split("\n\n", 2)
    if len(sections) == 3 and sections[0] == heading and sections[2] == terms:
        credits.append(f"{label}\n{sections[1]}")
    else:
        blocks.append(f"{label}\n{text}")

combined = [heading, *credits, terms, *sorted(blocks)]
Path("dist/LICENSE").write_text("\n\n".join(combined) + "\n")
print(versions[0])

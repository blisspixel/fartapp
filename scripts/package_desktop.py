"""Keep the macOS signed bundle intact and include runtime licenses on all targets."""
from pathlib import Path
from shutil import copyfile
import sys
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED

root = Path(sys.argv[1])
version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
for target, files in {
    "linux-x86_64": ["Lab.x86_64"],
    "linux-arm64": ["Lab.arm64"],
    "windows-x86_64": ["Lab.exe", "Lab.pck"],
    "macos-universal": [],
}.items():
    path = Path("dist", f"fart-lab-v{version}-{target}.zip")
    if not files:
        copyfile(root / "Lab.zip", path)
    with ZipFile(path, "w" if files else "a", compression=ZIP_DEFLATED) as archive:
        existing = set(archive.namelist())
        for file in [*files, "LICENSE", "NOTICES.txt"]:
            if file not in existing:
                archive.write(root / file, file)
                existing.add(file)

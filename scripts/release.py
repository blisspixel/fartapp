"""Package a tagged CLI pair and produce offline verification inputs."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib
import zipfile


def run(*args):
    return subprocess.check_output(args)


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def sums(files):
    return "".join(f"{sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())).encode()


def main():
    target, arch = sys.argv[1:]
    manifest = tomllib.loads(Path("Cargo.toml").read_text())
    version = manifest["workspace"]["package"]["version"]
    release_meta = manifest["workspace"].get("metadata", {}).get("release", {})
    if "sequence" in release_meta:
        sequence = int(release_meta["sequence"])
    elif "-rc." in version:
        sequence = int(version.split("-rc.")[1])
    else:
        raise ValueError("Missing [workspace.metadata.release].sequence in Cargo.toml")
    stamp = int(run("git", "log", "-1", "--format=%ct"))
    commit = run("git", "rev-parse", "HEAD").decode().strip()[:12]
    ext = ".exe" if "windows" in target else ""
    rust = Path("target", target, "release", "fart" + ext).resolve()
    oracle = rust.with_name("fartapp" + ext)
    os.environ["GOARCH"] = arch
    os.environ["CGO_ENABLED"] = "0"
    package = "github.com/blisspixel/fartapp/internal/cli"
    run("go", "build", "-trimpath", "-ldflags", f"-X {package}.versionOverride=v{version} -X {package}.commitOverride={commit}",
        "-o", oracle, "./cmd/fartapp")
    for binary in (rust, oracle):
        line = run(binary, "version").decode()
        if f"v{version}" not in line or commit not in line:
            raise ValueError(line)
    files = {p.name: p.read_bytes() for p in (rust, oracle, Path("LICENSE"))}
    for path in Path("testdata/schemas").glob("*.json"):
        files["schemas/" + path.name] = path.read_bytes()
    for kind in ("bash", "zsh", "fish", "powershell", "manpage"):
        name = "man/fart.1" if kind == "manpage" else "completions/fart." + kind
        files[name] = run(rust, "config", kind)
    lock = tomllib.loads(Path("Cargo.lock").read_text())
    components = []
    for entry in lock["package"]:
        item = {"type": "library", "name": entry["name"], "version": entry["version"],
                "purl": f"pkg:cargo/{entry['name']}@{entry['version']}"}
        if "checksum" in entry:
            item["hashes"] = [{"alg": "SHA-256", "content": entry["checksum"]}]
        components.append(item)
    components.append({"type": "application", "name": "github.com/blisspixel/fartapp",
                       "version": version, "purl": f"pkg:golang/github.com/blisspixel/fartapp@v{version}"})
    files["sbom.cdx.json"] = encode({"bomFormat": "CycloneDX", "specVersion": "1.6",
                                     "version": 1, "components": components})
    files["SHA256SUMS"] = sums(files)
    out = Path("dist")
    out.mkdir(exist_ok=True)
    archive = out / f"fartapp-v{version}-{target}.zip"
    with zipfile.ZipFile(archive, "w") as bundle:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name)
            info.create_system = 3
            info.external_attr = (0o100755 if name in (rust.name, oracle.name) else 0o100644) << 16
            bundle.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED)
    expires = stamp + 365 * 86400
    targets = {"version": sequence, "expires_tick": expires, "sha256": sha256(archive.read_bytes()).hexdigest()}
    snapshot = {"version": sequence, "expires_tick": expires, "targets_sha256": sha256(encode(targets)).hexdigest()}
    timestamp = {"version": sequence, "snapshot_sha256": sha256(encode(snapshot)).hexdigest(),
                 "expires_tick": expires}
    metadata = archive.with_suffix(".json")
    metadata.write_bytes(encode({"root": {"version": 1, "expires_tick": expires}, "timestamp": timestamp,
                                 "snapshot": snapshot, "targets": targets}))
    run(rust, "update", "verify", "--meta", metadata, "--artifact", archive)


if __name__ == "__main__":
    main()

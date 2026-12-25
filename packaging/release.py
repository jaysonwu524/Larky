"""Create or verify the five trial release files without publishing anything."""
import argparse
from io import BytesIO
import json
from pathlib import Path
import re
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from trial import FORM, GUIDE, INSTALLERS, ROOT, SUMS, VERSION, manifest, read, trial

PREFIX = f"Larky-{VERSION}-"
PDF = PREFIX + "guide.pdf"
MAC = INSTALLERS["macOS-arm64"]
WINDOWS = INSTALLERS["Windows-x64"]
PACKAGES = {
    PREFIX + "Mac-arm64-trial.zip": (MAC,),
    PREFIX + "Windows-x64-trial.zip": (WINDOWS,),
    PREFIX + "combined-trial.zip": (MAC, WINDOWS),
}


def require(condition, reason):
    if not condition:
        raise SystemExit(reason)


def check_versions():
    import tomllib
    lock = json.loads((ROOT / "package-lock.json").read_bytes())
    tauri = ROOT / "src-tauri"
    packages = tomllib.loads((tauri / "Cargo.lock").read_text())["package"]
    versions = {
        "npm lock": lock["version"],
        "npm root": lock["packages"][""]["version"],
        "Tauri": json.loads((tauri / "tauri.conf.json").read_bytes())["version"],
        "Cargo": tomllib.loads((tauri / "Cargo.toml").read_text())["package"]["version"],
        "Cargo lock": next(p["version"] for p in packages if p["name"] == "larky"),
    }
    require(re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", VERSION), "Invalid version")
    for name, value in versions.items():
        require(value == VERSION, f"{name}: {value} differs from {VERSION}")
    for filename, markers in {
        "packaging/windows.nsi": [f'Name "Larky {VERSION}"', WINDOWS, f'"DisplayVersion" "{VERSION}"'],
        "packaging/mac.sh": [MAC],
        "src/main.tsx": [f"桌面版 · {VERSION}\""],
        "docs/latency.html": [f"离线记录 · {VERSION}</small>"],
        "docs/04-pilot.md": [f"# Larky {VERSION} ·"],
        "docs/10-setup-guide.md": [f"按 {VERSION} "],
        "docs/guide.mjs": [f"说明书　 {VERSION}</em>", f"Larky {VERSION} ·"],
        "docs/trial.html": [f"<title>Larky {VERSION} 试用记录</title>"],
    }.items():
        contents = (ROOT / filename).read_text(encoding="utf-8")
        for marker in markers:
            require(marker in contents, f"Missing version marker in {filename}: {marker}")
    print("Version checks OK:", VERSION)


def payload(files, installers):
    items = {name: files[name] for name in (FORM, GUIDE, *installers)}
    return {**items, SUMS: manifest(items)}


def archive(files):
    output = BytesIO()
    with ZipFile(output, "w") as z:
        for name, data in sorted(files.items()):
            # Stable timestamps and permissions for identical inputs.
            member = ZipInfo(name)
            member.create_system = 3
            member.external_attr = 0o100644 << 16
            z.writestr(member, data, compress_type=ZIP_DEFLATED)
    return output.getvalue()


def verify(folder):
    names = {*PACKAGES, PDF, SUMS}
    require({p.name for p in folder.iterdir()} == names, "Unexpected release file list")
    assets = {name: read(folder / name) for name in names - {SUMS}}
    require(read(folder / SUMS) == manifest(assets), "Release checksum mismatch")
    require(assets[PDF].startswith(b"%PDF-"), "Invalid PDF header")
    common = {FORM: read(ROOT / "docs/trial.html"), GUIDE: assets[PDF]}
    for name, installers in PACKAGES.items():
        with ZipFile(BytesIO(assets[name])) as z:
            expected = {FORM, GUIDE, SUMS, *installers}
            require(sorted(z.namelist()) == sorted(expected), f"Unexpected ZIP entries in {name}")
            for installer in installers:
                if installer not in common:
                    common[installer] = z.read(installer)
            for member, data in payload(common, installers).items():
                require(z.read(member) == data, f"Mismatch in {name}: {member}")
        print("Verified", name)
    require(common[MAC][-512:-508] == b"koly", "Invalid DMG trailer")
    require(common[WINDOWS].startswith(b"MZ"), "Invalid Windows installer header")


def build(inputs, folder):
    files = trial("combined", inputs)
    assets = {name: archive(payload(files, installers)) for name, installers in PACKAGES.items()}
    assets[PDF] = files[GUIDE]
    folder.mkdir(parents=True, exist_ok=False)
    for name, data in assets.items():
        (folder / name).write_bytes(data)
    (folder / SUMS).write_bytes(manifest(assets))
    verify(folder)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("versions", help="Check build inputs before allocating desktop runners")
    make = commands.add_parser("build")
    make.add_argument("inputs", type=Path, help="Downloaded platform and guide artifacts")
    make.add_argument("output", type=Path, help="New directory")
    commands.add_parser("verify").add_argument("folder", type=Path)
    args = parser.parse_args()
    if args.action == "versions":
        check_versions()
    elif args.action == "build":
        check_versions()
        build(args.inputs, args.output)
    else:
        verify(args.folder)

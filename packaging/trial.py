"""Prepare flat GitHub Actions artifacts or create a platform trial ZIP locally."""
import argparse
import hashlib
import json
from pathlib import Path
from tempfile import NamedTemporaryFile
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
VERSION = json.loads((ROOT / "package.json").read_text())["version"]
STEM = f"Larky {VERSION}"
INSTALLERS = {
    "macOS-arm64": f"{STEM} macOS arm64.dmg",
    "Windows-x64": f"{STEM} Windows x64 Setup.exe",
}
GUIDE = f"{STEM} 使用说明书.pdf"
FORM = "试用记录.html"
SUMS = "SHA256SUMS.txt"


def manifest(files):
    return "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n"
        for name, data in sorted(files.items())
    ).encode()


def read(path):
    data = path.read_bytes()
    if not data:
        raise SystemExit(f"Empty file: {path}")
    return data


def trial(platform, inputs):
    form = read(ROOT / "docs/trial.html")
    if f"<title>{STEM} 试用记录</title>".encode() not in form:
        raise SystemExit("Trial form version differs from package.json")
    files = {FORM: form}
    if platform == "combined":
        files[GUIDE] = read(inputs / "guide/guide.pdf")
        for system, installer in INSTALLERS.items():
            folder = inputs / system
            files[installer] = read(folder / installer)
            expected = {k: files[k] for k in (FORM, GUIDE, installer)}
            if read(folder / SUMS) != manifest(expected):
                raise SystemExit(f"Checksum mismatch: {system}")
            for name in (FORM, GUIDE):
                if read(folder / name) != files[name]:
                    raise SystemExit(f"Different {name} in {system}")
    else:
        installer = INSTALLERS[platform]
        files[installer] = read(inputs / installer)
        files[GUIDE] = read(inputs / GUIDE)
        if read(ROOT / "docs/guide.pdf") != files[GUIDE]:
            raise SystemExit("Guide differs from verified installer input")
    files[SUMS] = manifest(files)
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=[*INSTALLERS, "combined"])
    parser.add_argument("--inputs", type=Path, default=ROOT / "artifacts")
    parser.add_argument("--stage", type=Path, help="Stage flat files for Actions")
    args = parser.parse_args()
    files = trial(args.platform, args.inputs)
    if args.stage:
        args.stage.mkdir(parents=True, exist_ok=False)
        for name, data in files.items():
            (args.stage / name).write_bytes(data)
        print("Staged", *files)
        return

    label = "Mac-arm64" if args.platform == "macOS-arm64" else args.platform
    out = ROOT / "artifacts" / f"Larky-{VERSION}-{label}-trial.zip"
    out.parent.mkdir(exist_ok=True)
    with NamedTemporaryFile(dir=out.parent, delete=False) as temp:
        path = Path(temp.name)
    try:
        with ZipFile(path, "w", compression=ZIP_DEFLATED) as archive:
            for name, data in files.items():
                archive.writestr(name, data)
        with ZipFile(path) as archive:
            for name, data in files.items():
                if archive.read(name) != data:
                    raise SystemExit(f"ZIP verification failed: {name}")
        path.replace(out)
        print("Verified", out.name)
    finally:
        path.unlink(missing_ok=True)


if __name__ == "__main__":
    main()

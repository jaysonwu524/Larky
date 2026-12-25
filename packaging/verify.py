"""Offline checks for local ad hoc DMG and unsigned NSIS pilot builds.
Run from the project root on the Mac that built the artifacts.
"""
import argparse
import hashlib
import json
import lzma
import plistlib
import subprocess
import tempfile
import zlib
from pathlib import Path

from dmg import verify_image

def require(ok, reason):
    if not ok:
        raise SystemExit(reason)

def run(*args):
    subprocess.run(args, check=True)

version = json.loads(Path("package.json").read_text())["version"]
require(version == json.loads(Path("src-tauri/tauri.conf.json").read_text())["version"],
        "Tauri and npm versions differ")
folder = Path("artifacts")
stem = "Larky " + version
dmg = folder / (stem + " macOS arm64.dmg")
exe = folder / (stem + " Windows x64 Setup.exe")
guide = folder / (stem + " 使用说明书.pdf")

def verify_mac():
    verify_image(dmg)
    with tempfile.TemporaryDirectory() as mount:
        run("hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", mount, dmg)
        try:
            volume = Path(mount)
            app = volume / "Larky.app"
            run("codesign", "--verify", "--strict", "--deep", app)
            info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
            require(all(info[k]=="Larky" for k in ("CFBundleName","CFBundleExecutable","CFBundleDisplayName"))
                    and info["CFBundleIdentifier"]=="local.larkbridge.desktop", "Unexpected name or identity")
            require(info["CFBundleShortVersionString"] == version, "Unexpected DMG version")
            arch = subprocess.check_output(["lipo", "-archs", app / "Contents/MacOS/Larky"], text=True)
            require(arch.strip() == "arm64", "Expected Apple Silicon executable")
            run("cmp", app / "Contents/MacOS/Larky",
                "src-tauri/target/release/bundle/macos/Larky.app/Contents/MacOS/Larky")
            for target, source in [("使用说明书.pdf", guide), ("使用说明.txt", "docs/04-pilot.md"),
                                   ("THIRD_PARTY.md", "THIRD_PARTY.md")]:
                run("cmp", volume / target, source)
        finally:
            run("hdiutil", "detach", mount)
    print("DMG contents and code signature OK")

def verify_windows_guard():
    # Check expanded sections, so omitting the macro from the uninstaller also fails.
    source = subprocess.check_output(["makensis", "-PPO", "packaging/windows.nsi"], text=True)
    identifier = json.loads(Path("src-tauri/tauri.conf.json").read_text())["identifier"]
    marker = f'FindWindow $0 "{identifier}-sic" "{identifier}-siw"'
    for start, operation in [("\nSection\n", 'SetOutPath "$INSTDIR"'),
                             ('\nSection "Uninstall"\n', 'Delete "$SMPROGRAMS')]:
        require(start in source, "Missing NSIS section " + start.strip())
        section = source.split(start, 1)[1].split("SectionEnd", 1)[0]
        require(operation in section, "Missing expected file operation")
        guard = section.split(operation, 1)[0]
        require(marker in guard and "IfSilent cancel" in guard and "IDRETRY check_running" in guard
                and "SetErrorLevel 32" in guard and "Abort" in guard,
                "Missing stop / retry guard before " + operation)
        for name in ["Larky.exe", "Lark Bridge.exe", "lark-bridge.exe", "WebView2Loader.dll"]:
            require('CreateFileW(w "$INSTDIR\\' + name + '", i 0x40000000, i 0, p 0, i 3' in guard,
                    "Missing exclusive OPEN_EXISTING probe for " + name)
    print("NSIS install and uninstall preflight order OK (static check)")

def verify_windows():
    verify_windows_guard()
    data = exe.read_bytes()
    offset = data.index(b"NullsoftInst") - 8
    require(zlib.crc32(data[512:-4]) == int.from_bytes(data[-4:], "little"), "NSIS CRC error")
    payload = data[offset+28:-4]
    filters = [dict(id=lzma.FILTER_LZMA1, dict_size=int.from_bytes(payload[1:5], "little"))]
    unpacked = lzma.LZMADecompressor(format=lzma.FORMAT_RAW, filters=filters).decompress(payload[5:])
    build = Path("src-tauri/target/x86_64-pc-windows-gnu/release")
    for artifact in (build / "larky.exe", build / "WebView2Loader.dll",
                     Path("THIRD_PARTY.md"), Path("docs/04-pilot.md"), guide):
        content = artifact.read_bytes()
        if artifact.suffix in (".exe", ".dll"):
            pe = int.from_bytes(content[60:64], "little")
            require(content[pe:pe+6] == b"PE\0\0\x64\x86", f"Expected x64 PE in {artifact}")
        require(content and content in unpacked, f"Installer content mismatch for {artifact}")
    print("NSIS CRC, x64 binaries, guides and notices OK")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["mac", "windows"])
    args = parser.parse_args()
    run("cmp", guide, "docs/guide.pdf")
    if args.only != "windows":
        verify_mac()
    if args.only != "mac":
        verify_windows()
    if not args.only:
        manifest = folder / (stem + " SHA256.txt")
        manifest.write_text("".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                                    for p in (guide, dmg, exe)))
        print("Wrote", manifest)

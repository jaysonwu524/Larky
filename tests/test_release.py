"""Exercise release assembly with synthetic inputs. No installers are executed."""
from pathlib import Path
import sys
import tempfile
from unittest import TestCase, main

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "packaging"))
import release as kit


class Release(TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.inputs = root / "inputs"
        self.output = root / "release"
        guide = self.inputs / "guide"
        guide.mkdir(parents=True)
        pdf = b"%PDF-test"
        (guide / "guide.pdf").write_bytes(pdf)
        self.files = {
            kit.FORM: kit.read(kit.ROOT / "docs/trial.html"),
            kit.GUIDE: pdf,
            kit.MAC: b"koly" + bytes(508),
            kit.WINDOWS: b"MZ-test",
        }
        for system, installer in kit.INSTALLERS.items():
            folder = self.inputs / system
            folder.mkdir()
            for name, data in kit.payload(self.files, [installer]).items():
                (folder / name).write_bytes(data)
        kit.build(self.inputs, self.output)

    def test_reproducible(self):
        second = self.output.with_name("second")
        kit.build(self.inputs, second)
        self.assertEqual(kit.read(self.output / kit.SUMS), kit.read(second / kit.SUMS))
        with self.assertRaises(FileExistsError):
            kit.build(self.inputs, self.output)

    def test_inconsistent_inputs(self):
        (self.inputs / "Windows-x64" / kit.GUIDE).write_bytes(b"other")
        with self.assertRaisesRegex(SystemExit, "Different"):
            kit.build(self.inputs, self.output.with_name("bad"))

    def test_outer_checksums(self):
        (self.output / kit.PDF).write_bytes(b"%PDF-changed")
        with self.assertRaisesRegex(SystemExit, "checksum mismatch"):
            kit.verify(self.output)

    def test_inner_checks_after_manifest_regeneration(self):
        name = kit.PREFIX + "combined-trial.zip"
        for kind, message in [("extra", "entries"), ("changed", "Mismatch"), ("sum", "Mismatch")]:
            with self.subTest(kind):
                files = self.files.copy()
                if kind == "changed":
                    files[kit.WINDOWS] = b"MZ-other"
                items = kit.payload(files, kit.PACKAGES[name])
                if kind == "extra":
                    items["unexpected"] = b"extra"
                if kind == "sum":
                    items[kit.SUMS] = b"wrong"
                (self.output / name).write_bytes(kit.archive(items))
                assets = {p.name: p.read_bytes() for p in self.output.iterdir() if p.name != kit.SUMS}
                (self.output / kit.SUMS).write_bytes(kit.manifest(assets))
                with self.assertRaisesRegex(SystemExit, message):
                    kit.verify(self.output)


if __name__ == "__main__":
    main()

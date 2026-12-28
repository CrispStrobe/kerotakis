import hashlib
from pathlib import Path
import tempfile
import unittest

from tools.stage_release import stage


class StageReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.artifacts = root / "artifacts"
        self.out = root / "release"
        self.config = root / "config.json"
        self.config.write_text('{"version":"1.0.2"}', encoding="utf-8")
        for folder, names in [
            ("android", ["app-universal-release.aab", "app-universal-release.apk"]),
            ("universal-apple-darwin", ["Kerotakis_1.0.2_universal.dmg"]),
            ("x86_64-pc-windows-msvc", ["Kerotakis_1.0.2_x64-setup.exe", "Kerotakis_1.0.2_x64_en-US.msi"]),
            ("x86_64-unknown-linux-gnu", ["Kerotakis_1.0.2_amd64.deb", "Kerotakis_1.0.2_amd64.AppImage"]),
        ]:
            folder_path = self.artifacts / ("kerotakis-" + folder)
            folder_path.mkdir(parents=True)
            for name in names:
                (folder_path / name).write_bytes(name.encode())
        self.apk = self.artifacts / "kerotakis-android/app-universal-release.apk"

    def stage(self, tag="v1.0.2"):
        stage(tag, self.artifacts, self.out, self.config)

    def test_exact_package_set_and_digests(self):
        self.stage()
        lines = (self.out / "SHA256SUMS").read_text(encoding="utf-8").splitlines()
        self.assertEqual(len(lines), 7)
        for line in lines:
            digest, name = line.split("  ")
            self.assertTrue(name.startswith("Kerotakis_1.0.2_"))
            self.assertEqual(digest, hashlib.sha256((self.out / name).read_bytes()).hexdigest())
        self.assertEqual((self.out / "Kerotakis_1.0.2_universal.apk").read_bytes(), self.apk.read_bytes())
        with self.assertRaises(FileExistsError):
            self.stage()

    def test_wrong_version_or_unverified_inventory_fails_before_staging(self):
        for tag in ("v1.0.1", "v../bad", "1.0.2"):
            with self.assertRaises(ValueError):
                self.stage(tag)
        extra = self.apk.with_name("app-universal-release-unsigned.apk")
        self.apk.rename(extra)
        with self.assertRaises(ValueError):
            self.stage()
        self.apk.write_bytes(b"replacement")
        with self.assertRaises(ValueError):
            self.stage()
        extra.unlink()
        self.apk.write_bytes(b"")
        with self.assertRaises(ValueError):
            self.stage()
        self.apk.unlink()
        with self.assertRaises(ValueError):
            self.stage()
        self.apk.symlink_to(self.config)
        with self.assertRaises(ValueError):
            self.stage()
        self.assertFalse(self.out.exists())

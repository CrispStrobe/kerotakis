import hashlib
import unittest

from tools import release_dashboard as rd


class DeliveryTests(unittest.TestCase):
    def test_release_packages_exact_set_and_checksums(self):
        names = ["Kerotakis_1.0.2_" + x for x in ("amd64.AppImage", "amd64.deb", "universal.dmg",
                 "universal.aab", "universal.apk", "x64-setup.exe", "x64_en-US.msi")]
        manifest = "".join(f"{'a' * 64}  {name}\n" for name in names).encode()
        assets = [dict(name=name, state="uploaded", size=1, digest="sha256:" + "a" * 64) for name in names]
        sums = dict(name="SHA256SUMS", state="uploaded", size=1,
                    digest="sha256:" + hashlib.sha256(manifest).hexdigest())
        release = dict(tag_name="v1.0.2", assets=assets + [sums], draft=False, prerelease=False)
        self.assertEqual(rd.package_check("v1.0.2", release, manifest)[0], "pass")
        for broken in (dict(assets=assets), dict(draft=True), dict(assets=assets + [sums, sums])):
            self.assertEqual(rd.package_check("v1.0.2", release | broken, manifest)[0], "fail")
        for broken in (manifest * 2, manifest[:-1], manifest.replace(b"aaa", b"bbb")):
            self.assertEqual(rd.package_check("v1.0.2", release, broken)[0], "fail")

    def test_shell_and_native_engine_are_independent(self):
        stamp = 'const CACHE = "kero-abcdef0";'
        main = "abcdef01" * 5
        revision = "1" * 40
        self.assertEqual(rd.shell_check(stamp, revision, main)[0], "info")
        self.assertEqual(rd.shell_check(stamp, revision)[0], "fail")
        self.assertEqual(rd.shell_check("", revision)[0], "unknown")
        self.assertEqual(rd.shell_check(stamp, main)[0], "pass")
        health = dict(service="kerotakis", configured=True, revision=revision, engine=dict(
            source_head=revision, binary_sha256="b" * 64, cargo_lock_sha256="c" * 64))
        self.assertEqual(rd.api_check(health, revision)[0], "pass")
        health["engine"]["source_head"] = main
        self.assertEqual(rd.api_check(health, revision)[0], "fail")

    def test_each_platform_requires_the_upload_step_and_report_escapes_text(self):
        step = dict(name="Upload to App Store Connect", conclusion="skipped")
        jobs = [dict(name="ios", conclusion="success", steps=[step])]
        self.assertEqual(rd.apple_check(jobs, "macos")[0], "unknown")
        self.assertEqual(rd.apple_check(jobs, "ios")[0], "fail")
        step["conclusion"] = "success"
        self.assertEqual(rd.apple_check(jobs, "ios")[0], "pass")
        page = rd.render(dict(tag="v1", revision="123", checked_utc="today",
                             checks=[dict(name="A&B", status="info", detail="<script>")]))
        self.assertIn("A&amp;B", page)
        self.assertIn("&lt;script&gt;", page)
        self.assertNotIn("<script>", page)

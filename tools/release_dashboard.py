"""Read-only delivery checks. Save the JSON and open index.html offline."""

import argparse
from datetime import datetime, timezone
import hashlib
from html import escape
import json
from pathlib import Path
import re
import subprocess
from urllib.request import urlopen

if __package__:
    from .stage_release import DESKTOP
else:
    from stage_release import DESKTOP

REPO = "CrispStrobe/kerotakis"
PAGES = "https://crispstrobe.github.io/kerotakis"
VERCEL = "https://kerotakis-web-payload.vercel.app"


def gh(path):
    result = subprocess.run(["gh", "api", f"repos/{REPO}/{path}"], check=True,
                            capture_output=True, timeout=40)
    return json.loads(result.stdout)


def get(url):
    with urlopen(url, timeout=30) as response:
        data = response.read(1_000_001)
    if len(data) > 1_000_000:
        raise ValueError("unexpected response size")
    return data


def package_check(tag, release, manifest):
    if release["tag_name"] != tag or release["draft"] or release["prerelease"]:
        return "fail", "A public stable release is required."
    suffixes = [item for group in DESKTOP.values() for item in group] + ["universal.apk", "universal.aab"]
    expected = {f"Kerotakis_{tag[1:]}_{suffix}" for suffix in suffixes}
    assets = {x["name"]: x for x in release["assets"]}
    if set(assets) != expected | {"SHA256SUMS"} or len(assets) != len(release["assets"]):
        return "fail", "Missing, duplicate or unexpected assets."
    digests = {"SHA256SUMS": hashlib.sha256(manifest).hexdigest()}
    for line in manifest.decode("utf-8").splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  (\S+)", line)
        if not match or match[2] in digests:
            return "fail", "Malformed or duplicate checksum line."
        digests[match[2]] = match[1]
    if set(digests) != set(assets):
        return "fail", "Checksum names differ from the release assets."
    for name, asset in assets.items():
        if asset["state"] != "uploaded" or asset["size"] <= 0 or asset.get("digest") != "sha256:" + digests[name]:
            return "fail", f"Missing or mismatched GitHub digest or incomplete upload for {name}."
    return "pass", "All seven package digests and SHA256SUMS agree with GitHub asset metadata."


def shell_check(worker, revision, main=None):
    stamp = re.search(r'^const CACHE = "kero-([0-9a-f]{7,40})";', worker, re.M)
    if not stamp:
        return "unknown", "Unrecognized service worker stamp."
    short = stamp[1]
    if revision.startswith(short):
        return "pass", f"{short} matches the tag."
    if main and main.startswith(short):
        return "info", f"{short} tracks main, which differs from this release."
    return "fail", f"{short} differs from the expected revision."


def api_check(health, revision):
    engine = health.get("engine") or {}
    detail = f"API {health.get('revision')} · Engine {engine.get('source_head')}"
    valid = (health.get("service") == "kerotakis" and health.get("configured") is True
             and health.get("revision") == engine.get("source_head") == revision
             and all(re.fullmatch("[0-9a-f]{64}", engine.get(k) or "")
                     for k in ("binary_sha256", "cargo_lock_sha256")))
    return ("pass" if valid else "fail"), detail


def apple_check(jobs, platform):
    matches = [j for j in jobs if j["name"] == platform]
    if len(matches) != 1:
        return "unknown", "No unique platform job."
    steps = [s for s in matches[0]["steps"] if s["name"] == "Upload to App Store Connect"]
    if len(steps) != 1:
        return "unknown", "No unique upload step."
    conclusion = steps[0]["conclusion"]
    return ("pass" if conclusion == "success" else "fail" if conclusion else "unknown",
            f"Upload step · {conclusion or 'pending'}")


def tag_jobs(tag, revision):
    runs = gh(f"actions/workflows/appstore.yml/runs?event=push&head_sha={revision}")["workflow_runs"]
    run = next((r for r in runs if r["head_branch"] == tag and r["head_sha"] == revision), None)
    return gh(f"actions/runs/{run['id']}/jobs")["jobs"] if run else []


def collect(tag):
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise ValueError("expected a vMAJOR.MINOR.PATCH tag")
    target = gh("git/ref/tags/" + tag)["object"]
    if target["type"] == "tag":
        target = gh("git/tags/" + target["sha"])["object"]
    if target["type"] != "commit" or not re.fullmatch("[0-9a-f]{40}", target["sha"]):
        raise ValueError("tag must resolve to a commit")
    revision = target["sha"]
    checks = []

    def check(name, measure):
        try:
            status, detail = measure()
        except (OSError, ValueError, subprocess.SubprocessError, KeyError, TypeError) as err:
            status, detail = "unknown", f"Could not verify ({type(err).__name__})."
        checks.append(dict(name=name, status=status, detail=detail))

    check("GitHub packages", lambda: package_check(
        tag, gh("releases/tags/" + tag), get(f"https://github.com/{REPO}/releases/download/{tag}/SHA256SUMS")))
    check("GitHub Pages", lambda: shell_check(get(PAGES + "/sw.js").decode(), revision, gh("commits/main")["sha"]))
    check("Vercel", lambda: shell_check(get(VERCEL + "/sw.js").decode(), revision))
    check("Vercel API", lambda: api_check(json.loads(get(VERCEL + "/api/health")), revision))
    try:
        jobs = tag_jobs(tag, revision)
    except (OSError, ValueError, subprocess.SubprocessError, KeyError, TypeError):
        jobs = []
    for platform in ("macos", "ios"):
        check(f"Apple upload · {platform}", lambda: apple_check(jobs, platform))
    return dict(tag=tag, revision=revision, checked_utc=datetime.now(timezone.utc).isoformat(), checks=checks)


def render(report):
    tag = escape(report["tag"])
    labels = {"pass": "Pass", "fail": "Fail", "unknown": "Unknown", "info": "Info"}
    rows = []
    for check in report["checks"]:
        status = check["status"]
        rows.append(f'<li class="{status}"><h3>{escape(check["name"])}</h3>'
                    f'<strong>{labels[status]}</strong><p>{escape(check["detail"])}</p></li>')
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Release report for {tag}</title>
<style>
:root {{ color-scheme: light dark; }}
body {{ margin: 0; font: 1rem/1.55 system-ui, sans-serif; }}
main {{ max-width: 70ch; margin: auto; padding: 1rem; overflow-wrap: anywhere; }}
h1, h2, h3 {{ line-height: 1.2; }}
dt {{ font-weight: bold; }}
dd {{ margin: 0 0 .75rem; }}
ul {{ list-style: none; padding: 0; }}
li {{ margin-block: 1rem; padding: 0 1rem; border: 1px solid; border-left-width: .4rem; }}
.pass {{ border-left-color: #248856; }} .fail {{ border-left-color: #ce4533; }}
</style></head>
<body><main><h1>Release report for {tag}</h1>
<dl><dt>Revision</dt><dd><code>{escape(report["revision"])}</code></dd>
<dt>Checked in UTC</dt><dd>{escape(report["checked_utc"])}</dd></dl>
<h2>Checks</h2>
<p>A successful upload to Apple leaves processing and distribution unverified.</p>
<ul>{''.join(rows)}</ul></main></body></html>"""


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    report = collect(args.tag)
    args.out.mkdir(parents=True, exist_ok=False)
    (args.out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (args.out / "index.html").write_text(render(report), encoding="utf-8")
    for item in report["checks"]:
        print(item["status"], item["name"], item["detail"])
    raise SystemExit(int(any(c["status"] in ("unknown", "fail") for c in report["checks"])))

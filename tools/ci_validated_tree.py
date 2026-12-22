#!/usr/bin/env python3
"""Was the tree just pushed to main already tested by its pull request?

True only when an associated merged pull request's head has exactly this tree
and every protected check succeeded on that head. Anything else, including any
error, says nothing, and the caller then runs the full suite.
"""
import argparse
import json
import os
import subprocess

REQUIRED = frozenset({
    "Full preflight gate",
    "Test (native) (ubuntu-latest)",
    "Test (native) (macos-latest)",
    "The bench in WebAssembly",
    "The demo page, in a real browser",
})
# Not protected by GitHub, but a pull request that failed them is not validated.
ALSO = frozenset({"Light checks", "Windows (MSVC engine, payload, feos)"})


def validated(commit, pulls, tree_of, checks_of):
    """`commit` is a commit object; `tree_of`/`checks_of` look a head SHA up."""
    tree = commit["commit"]["tree"]["sha"]
    for pull in pulls:
        if not pull.get("merged_at") or pull["base"]["ref"] != "main":
            continue
        if pull.get("merge_commit_sha") != commit["sha"]:
            continue
        head = pull["head"]["sha"]
        if tree_of(head) != tree:
            continue
        outcomes = {}
        for check in sorted(checks_of(head), key=lambda c: c["id"]):
            outcomes[check["name"]] = check["conclusion"]
        if all(outcomes.get(name) == "success" for name in REQUIRED | ALSO):
            return head
    return None


def api(path):
    output = subprocess.check_output(["gh", "api", path], encoding="utf-8")
    return json.loads(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True)
    args = parser.parse_args()
    try:
        repo, sha = os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_SHA"]
        head = validated(
            api(f"repos/{repo}/commits/{sha}"),
            api(f"repos/{repo}/commits/{sha}/pulls"),
            lambda h: api(f"repos/{repo}/commits/{h}")["commit"]["tree"]["sha"],
            lambda h: api(f"repos/{repo}/commits/{h}/check-runs?per_page=100")["check_runs"],
        )
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"cannot tell ({error}); running everything")
        return
    if head is None:
        print("not a tree a green pull request tested; running everything")
        return
    print(f"identical to pull request head {head}, which passed; publishing only")
    with open(args.output, "a", encoding="utf-8") as stream:
        stream.write("mode=docs\nsite=true\n")


if __name__ == "__main__":
    main()

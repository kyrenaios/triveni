#!/usr/bin/env python3
"""The list by which Triveni knows whether its copy of our translations is old.

    ours.py            write translations/published.json
    ours.py --check    say whether it fits the files

Run it after a change to translations/SA_*.json, and commit both: every Triveni
looks at the list on GitHub. It has the sum of each finished text, and the sums
of what we had published before. A copy with one of those can be replaced; any
other was changed by its user. Files that git does not have are not finished,
and are left out.
"""

import hashlib
import json
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
LIST = ROOT / "translations/published.json"


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], check=True, capture_output=True).stdout


def main():
    known = json.loads(LIST.read_text()) if LIST.exists() else {}
    if "--check" in sys.argv:
        wrong = [n for n, k in known.items() if hashlib.sha256((ROOT / f"translations/{n}.json").read_bytes()).hexdigest() != k["sha256"]]
        sys.exit(f"run tools/ours.py: {', '.join(wrong)}" if wrong else 0)
    out = {}
    for path in git("ls-files", "-z", "translations/SA_*.json").decode().split("\0"):
        name = pathlib.Path(path).stem
        if not path or path.count("/") > 1 or name.endswith(".review"):
            continue
        body = (ROOT / path).read_bytes()
        sum_ = hashlib.sha256(body).hexdigest()
        was = known.get(name, {})
        before = {*was.get("before", []), was.get("sha256")}
        for commit in git("log", "--format=%H", "--diff-filter=AM", "--", path).decode().split():
            before.add(hashlib.sha256(git("show", f"{commit}:{path}")).hexdigest())
        out[name] = {"sha256": sum_, "size": len(body), "before": sorted(before - {sum_, None})}
    LIST.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print({n: len(k["before"]) for n, k in out.items()})


if __name__ == "__main__":
    main()

"""slo-canary に clippy をかけ、エラーになった規則が expected.txt と一致することを確かめる。

Run: python3 canary/rust/check.py
"""

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CLIPPY = ["cargo", "clippy", "--package=slo-canary", "--locked", "--message-format=json"]


def rule(message):
    """`clippy::panic` か `clippy::disallowed_types std::time::Instant` の形にする。"""
    code = message["code"]["code"]
    if code.startswith("clippy::disallowed_"):
        path = re.search(r"`(.+?)`", message["message"])
        return f"{code} {path[1] if path else message['message']}"
    return code


def main():
    clippy = subprocess.run(CLIPPY, cwd=HERE, capture_output=True, text=True)
    records = [json.loads(line) for line in clippy.stdout.splitlines()]
    messages = [r["message"] for r in records if r["reason"] == "compiler-message"]
    reported = {rule(m) for m in messages if m["level"] == "error" and m["code"]}
    expected = set((HERE / "expected.txt").read_text().splitlines())

    if not reported:
        print(f"NG: clippy は規則を 1 つも報告しなかった\n{clippy.stderr}")
        return 1
    if reported != expected:
        for name in sorted(expected - reported):
            print(f"NG: 報告されない: {name}")
        for name in sorted(reported - expected):
            print(f"NG: expected.txt にない: {name}")
        return 1
    print(f"OK: {len(reported)} 件の規則がすべて報告された")
    return 0


if __name__ == "__main__":
    sys.exit(main())

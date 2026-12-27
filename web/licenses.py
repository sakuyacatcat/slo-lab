"""配るファイルに入るソフトウェアのライセンスを、1 つのテキストにして標準出力に書く。

Run: python3 web/licenses.py > web/dist/licenses.txt

入れるのは 2 つである。

- npm。`web/package-lock.json` の、開発用でないパッケージ。画面のコードにまとめられる。
- Rust。`slo-wasm` が通常の依存としてたどる、workspace の外の crate。Wasm にコンパイルされる。
  ビルドのときだけ動く proc-macro も入る。区別せずに並べる。

どちらも、パッケージの中の LICENSE、NOTICE などのファイルを、そのまま写す。
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FILES = re.compile(r"^(licen[sc]e|copying|notice|third[-_]party)", re.IGNORECASE)

# ライセンスのファイルを同梱していないパッケージ。名前、版、ライセンスの名前、出どころだけを載せる。
# ここにないパッケージにファイルがなければ、落とす。
WITHOUT_FILE = {"ts-rs", "ts-rs-macros"}


def texts(directory):
    """ライセンスのファイルの名前と中身。名前の順。"""
    found = sorted(path for path in directory.iterdir() if path.is_file() and FILES.match(path.name))
    return [(path.name, path.read_text(encoding="utf-8", errors="replace").strip()) for path in found]


def npm():
    lock = json.loads((ROOT / "web/package-lock.json").read_text(encoding="utf-8"))
    for path, package in sorted(lock["packages"].items()):
        if path == "" or package.get("dev"):
            continue
        directory = ROOT / "web" / path
        manifest = json.loads((directory / "package.json").read_text(encoding="utf-8"))
        name = path.rpartition("node_modules/")[2]
        source = package.get("resolved", "")
        yield "npm", name, package["version"], manifest.get("license", ""), source, texts(directory)


def crates():
    metadata = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform=wasm32-unknown-unknown"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    )
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    start = next(id for id, package in packages.items() if package["name"] == "slo-wasm")
    seen, queue = {start}, [start]
    while queue:
        for dependency in nodes[queue.pop()]["deps"]:
            normal = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if normal and dependency["pkg"] not in seen:
                seen.add(dependency["pkg"])
                queue.append(dependency["pkg"])
    for package in sorted((packages[id] for id in seen), key=lambda package: package["name"]):
        if package["source"] is None:
            continue
        directory = pathlib.Path(package["manifest_path"]).parent
        source = package.get("repository") or ""
        yield "crate", package["name"], package["version"], package.get("license") or "", source, texts(directory)


def main():
    entries = [*npm(), *crates()]
    missing = [name for _, name, _, _, _, files in entries if not files and name not in WITHOUT_FILE]
    if missing:
        sys.exit(f"NG: ライセンスのファイルがない: {missing}")
    print("SLO Lab が配るファイルに入っているソフトウェアと、そのライセンス。")
    print(f"npm のパッケージと Rust の crate を合わせて {len(entries)} 個。\n")
    for kind, name, version, license, source, files in entries:
        note = "" if files else f"。ライセンスのファイルを同梱していない。出どころ: {source}"
        print(f"- {name} {version} ({kind}): {license}{note}")
    for kind, name, version, _, _, files in entries:
        for file, text in files:
            print(f"\n{'=' * 78}\n{name} {version} ({kind}): {file}\n{'=' * 78}\n\n{text}")


if __name__ == "__main__":
    main()

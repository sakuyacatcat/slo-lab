"""issue の定義の表 (kinds.json) から issue forms を作り、下書きを検査し、issue を作る。

Run: python3 issue/tool.py forms OUTDIR | show DRAFT | create DRAFT
"""

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ID = r"[A-Za-z0-9_-]+"
TYPES = {"textarea", "input", "dropdown"}
PLACEHOLDERS = {"tbd", "todo", "n/a", "-", "...", "_no response_", "未定", "不明", "あとで"}
TITLE_MAX = 80
NAME_MIN = 3
HEADER = "# 生成物。issue/kinds.json を直し、make issue-forms-write で作り直す。\n"


def table_errors(table):
    """表そのものの誤り。GitHub は壊れた form を画面でしか知らせない。"""
    found = []
    kinds = [k["id"] for k in table["kinds"]]
    for kind in table["kinds"]:
        name = kind["id"]
        ids = [f["id"] for f in kind["fields"]]
        gates = {f["id"]: f.get("options", []) for f in kind["fields"] if f["type"] == "dropdown"}
        # 種類の id は form のファイル名になる。config.yml は白紙の issue の設定に使う。
        if not re.fullmatch(ID, name):
            found.append(f"bad-id {name}")
        if name == "config":
            found.append(f"reserved-kind {name}")
        if kinds.count(name) > 1:
            found.append(f"duplicate-kind {name}")
        # GitHub は、名前が 3 文字に満たない form を選択肢に出さない。
        if len(kind["name"]) < NAME_MIN:
            found.append(f"short-name {name}")
        if not kind["labels"]:
            found.append(f"no-label {name}")
        if len(set(kind["labels"])) < len(kind["labels"]):
            found.append(f"duplicate-label {name}")
        for field in kind["fields"]:
            where = f"{name}.{field['id']}"
            options = field.get("options", [])
            if not re.fullmatch(ID, field["id"]):
                found.append(f"bad-id {where}")
            if len(set(options)) < len(options):
                found.append(f"duplicate-option {where}")
            when = field.get("required_when")
            if when and (field["required"] or when["is"] not in gates.get(when["field"], [])):
                found.append(f"bad-condition {where}")
            if ids.count(field["id"]) > 1:
                found.append(f"duplicate-id {where}")
            if field["type"] not in TYPES:
                found.append(f"unknown-type {where}")
            if (field["type"] == "dropdown") != bool(field.get("options")):
                found.append(f"options-mismatch {where}")
    return sorted(set(found))


def form(kind):
    """GitHub の issue form の形にする。form にない鍵 (min_items、required_when) は落とす。"""
    body = []
    for field in kind["fields"]:
        attributes = {"label": field["label"], "description": field["description"]}
        if field["type"] == "dropdown":
            attributes["options"] = field["options"]
        body.append(
            {
                "type": field["type"],
                "id": field["id"],
                "attributes": attributes,
                "validations": {"required": field["required"]},
            }
        )
    return {
        "name": kind["name"],
        "description": kind["description"],
        "title": kind["title_prefix"],
        "labels": kind["labels"],
        "body": body,
    }


def scalar(value):
    """JSON の書き方は YAML の二重引用符の書き方でもある。YAML が改行とみなす文字だけ足して逃がす。"""
    return re.sub(r"[\x7f-\x9f\u2028\u2029\ufeff]", lambda m: f"\\u{ord(m[0]):04x}", json.dumps(value, ensure_ascii=False))


def yaml_lines(value, depth=0):
    """dict、list、str、bool だけを block 形式の YAML にする。文字列は JSON の書き方で囲む。"""
    pad = "  " * depth
    if isinstance(value, dict):
        lines = []
        for key, item in value.items():
            if isinstance(item, (dict, list)):
                lines += [f"{pad}{key}:", *yaml_lines(item, depth + 1)]
            else:
                lines.append(f"{pad}{key}: {scalar(item)}")
        return lines
    lines = []
    for item in value:
        if isinstance(item, dict):
            first, *rest = yaml_lines(item, depth + 1)
            lines += [f"{pad}- {first.lstrip()}", *rest]
        else:
            lines.append(f"{pad}- {scalar(item)}")
    return lines


def forms(table):
    """ファイル名から中身への対応。.github/ISSUE_TEMPLATE の全部になる。"""
    files = {"config.yml": HEADER + "blank_issues_enabled: false\n"}
    for kind in table["kinds"]:
        files[f"{kind['id']}.yml"] = HEADER + "\n".join(yaml_lines(form(kind))) + "\n"
    return files


def required(field, values):
    """必須か。required_when を持つ項目は、指した dropdown がその値のときだけ必須になる。"""
    when = field.get("required_when")
    gate = values.get(when["field"]) if when else None
    return field["required"] or (isinstance(gate, str) and gate.strip() == when["is"])


def draft_errors(table, draft):
    """下書きの誤りを全部返す。最初の 1 つで止めない。"""
    if not isinstance(draft, dict):
        return ["not-an-object draft"]
    found = [f"unknown-key {key}" for key in draft if key not in {"kind", "title", "fields"}]
    kind = next((k for k in table["kinds"] if k["id"] == draft.get("kind")), None)
    if kind is None:
        found.append(f"unknown-kind {draft.get('kind')}")

    title = draft.get("title")
    title = title.strip() if isinstance(title, str) else ""
    if not title:
        found.append("missing-title title")
    if title.lower() in PLACEHOLDERS:
        found.append("placeholder title")
    if "\n" in title:
        found.append("multiline-title title")
    if len(title) > TITLE_MAX:
        found.append("long-title title")
    if kind and title.startswith(kind["title_prefix"].strip()):
        found.append("prefixed-title title")

    values = draft.get("fields")
    if not isinstance(values, dict):
        found.append("not-an-object fields")
    if kind is None or not isinstance(values, dict):
        return sorted(found)
    known = {f["id"] for f in kind["fields"]}
    found += [f"unknown-field {kind['id']}.{name}" for name in values if name not in known]
    for field in kind["fields"]:
        where = f"{kind['id']}.{field['id']}"
        value = values.get(field["id"], "")
        if not isinstance(value, str):
            found.append(f"not-text {where}")
            continue
        value = value.strip()
        if not value:
            if required(field, values):
                found.append(f"missing-required {where}")
            continue
        if value.lower() in PLACEHOLDERS:
            found.append(f"placeholder {where}")
        elif field["type"] == "dropdown" and value not in field["options"]:
            found.append(f"not-an-option {where}")
        elif field["type"] == "input" and "\n" in value:
            found.append(f"multiline-input {where}")
        elif len(re.findall(r"^- \S", value, re.M)) < field.get("min_items", 0):
            found.append(f"too-few-items {where}")
    return sorted(found)


def render(table, draft):
    """検査を通った下書きを、題、ラベル、本文にする。本文は form が作る形に合わせる。"""
    kind = next(k for k in table["kinds"] if k["id"] == draft["kind"])
    sections = []
    for field in kind["fields"]:
        value = draft["fields"].get(field["id"], "").strip() or "_No response_"
        sections.append(f"### {field['label']}\n\n{value}")
    return kind["title_prefix"] + draft["title"].strip(), kind["labels"], "\n\n".join(sections) + "\n"


def main(argv):
    table = json.loads((HERE / "kinds.json").read_text())
    broken = table_errors(table)
    if broken:
        print("\n".join(f"NG: {line}" for line in broken))
        return 1
    if len(argv) != 3 or argv[1] not in {"forms", "show", "create"}:
        print(__doc__)
        return 2

    if argv[1] == "forms":
        out = Path(argv[2])
        out.mkdir(parents=True, exist_ok=True)
        for name, text in forms(table).items():
            (out / name).write_text(text)
        return 0

    try:
        draft = json.loads(Path(argv[2]).read_text())
    except json.JSONDecodeError as error:
        print(f"NG: not-json draft {error.lineno}:{error.colno}")
        return 1
    found = draft_errors(table, draft)
    if found:
        print("\n".join(f"NG: {line}" for line in found))
        return 1
    title, labels, body = render(table, draft)
    if argv[1] == "show":
        print(f"題: {title}\nラベル: {', '.join(labels)}\n\n{body}", end="")
        return 0

    # gh は、いる場所からリポジトリを決める。
    listed = subprocess.run(
        ["gh", "issue", "list", "--state", "open", "--limit", "10000", "--json", "title,url"],
        cwd=HERE, stdout=subprocess.PIPE, text=True,
    )
    if listed.returncode != 0:
        print("NG: gh-failed issue list")
        return 1
    existing = next((i["url"] for i in json.loads(listed.stdout) if i["title"] == title), None)
    if existing:
        print(f"NG: same-title {existing}")
        return 1
    command = ["gh", "issue", "create", "--title", title, "--body-file", "-"]
    for label in labels:
        command += ["--label", label]
    return subprocess.run(command, cwd=HERE, input=body, text=True).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv))

"""わざと壊した表と下書きに本物の tool.py をかけ、報告が expected.txt と一致することを確かめる。

正しい下書きの例は、show の出力も create が gh に渡す内容も、隣の .txt と一致することを確かめる。

Run: python3 issue/canary/check.py
"""

import copy
import difflib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOL = HERE.parent / "tool.py"
TABLE = json.loads((HERE.parent / "kinds.json").read_text())
EXAMPLES = {p.stem: p for p in sorted((HERE.parent / "examples").glob("*.json"))}
DECISION = json.loads(EXAMPLES["decision-u64"].read_text())
TASK = json.loads(EXAMPLES["task-ci-ok"].read_text())
FEATURE = json.loads(EXAMPLES["feature-compare"].read_text())

# 呼ばれた引数と標準入力を calls に書き足し、issue list には open.json を返す。open.json がなければ失敗する。
FAKE_GH = f"""#!{sys.executable}
import json, sys
from pathlib import Path
here = Path(__file__).parent
stdin = sys.stdin.read() if "--body-file" in sys.argv else ""
with open(here / "calls", "a") as calls:
    calls.write(json.dumps([sys.argv[1:], stdin]) + "\\n")
if sys.argv[1:3] == ["issue", "list"]:
    if not (here / "open.json").exists():
        sys.exit(1)
    print((here / "open.json").read_text())
"""

# YAML が特別に扱う書き方と、改行とみなす文字。
AWKWARD = ["yes", "null", "123", "- a: b", "# c", "'q' \"d\" \\", "2 行\n\tと tab", "\u0085 \u2028 \ufeff"]

TABLE_BREAKS = {
    "id に空白": lambda t: t["kinds"][0]["fields"][0].update(id="q uestion"),
    "id の重複": lambda t: t["kinds"][0]["fields"][0].update(id="blocks"),
    "知らない型": lambda t: t["kinds"][0]["fields"][0].update(type="checkboxes"),
    "選択肢のない dropdown": lambda t: t["kinds"][0]["fields"][4].update(options=[]),
    "選択肢のある textarea": lambda t: t["kinds"][0]["fields"][0].update(options=["a"]),
    "ラベルのない種類": lambda t: t["kinds"][1].update(labels=[]),
    "2 文字の名前": lambda t: t["kinds"][1].update(name="作業"),
    "種類の重複": lambda t: t["kinds"][2].update(id="task"),
    "種類の id に斜線": lambda t: t["kinds"][2].update(id="a/b"),
    "config という種類": lambda t: t["kinds"][2].update(id="config"),
    "ラベルの重複": lambda t: t["kinds"][1].update(labels=["task", "task"]),
    "選択肢の重複": lambda t: t["kinds"][0]["fields"][4].update(options=["a", "a"]),
    "条件が知らない項目を指す": lambda t: t["kinds"][3]["fields"][4].update(required_when={"field": "nope", "is": "関数型コアに触る"}),
    "条件が dropdown でない項目を指す": lambda t: t["kinds"][3]["fields"][4].update(required_when={"field": "problem", "is": "x"}),
    "条件が選択肢にない値を指す": lambda t: t["kinds"][3]["fields"][4].update(required_when={"field": "core", "is": "はい"}),
    "条件つきの項目がいつも必須": lambda t: t["kinds"][3]["fields"][4].update(required=True),
    "2 か所": lambda t: (t["kinds"][0]["fields"][0].update(type="checkboxes"), t["kinds"][1].update(labels=[])),
}

# コアに触る下書きは、事前条件、不変条件、事後条件が必須になる。
CONTRACT_BREAKS = {
    "コアに触るのに事前条件がない": lambda d: d["fields"].pop("pre"),
    "コアに触るのに条件が 3 つともない": lambda d: [d["fields"].pop(name) for name in ("pre", "invariant", "post")],
    "事後条件が箇条書きでない": lambda d: d["fields"].update(post="Comparison を返す"),
    "コアに触るかを答えていない": lambda d: d["fields"].pop("core"),
}

DRAFT_BREAKS = {
    "知らない種類": lambda d: d.update(kind="idea"),
    "知らない鍵": lambda d: d.update(assignee="me"),
    "空の題": lambda d: d.update(title="  "),
    "埋め草の題": lambda d: d.update(title="未定"),
    "複数行の題": lambda d: d.update(title="a\nb"),
    "81 文字の題": lambda d: d.update(title="あ" * 81),
    "接頭辞つきの題": lambda d: d.update(title="決める: " + d["title"]),
    "fields が配列": lambda d: d.update(fields=[]),
    "知らない項目": lambda d: d["fields"].update(priority="high"),
    "必須の項目がない": lambda d: d["fields"].pop("blocks"),
    "必須の項目が空白だけ": lambda d: d["fields"].update(done=" \n "),
    "必須の項目が埋め草": lambda d: d["fields"].update(done="未定"),
    "任意の項目が埋め草": lambda d: d["fields"].update(known="TBD"),
    "選択肢にない値": lambda d: d["fields"].update(settled_by="あとで考える"),
    "選択肢が 1 つ": lambda d: d["fields"].update(options="- bigint にする"),
    "値が配列": lambda d: d["fields"].update(question=["a"]),
    "題と項目の 4 か所": lambda d: (
        d.update(title="決める: " + "あ" * 81),
        d["fields"].pop("blocks"),
        d["fields"].update(done="未定"),
    ),
    "種類と題と fields": lambda d: d.update(kind="idea", title="", fields=[]),
}


def changed(value, change):
    value = copy.deepcopy(value)
    change(value)
    return value


def run(command, draft, table=TABLE, open_titles=()):
    """終了コード、標準出力、gh の呼び出しを返す。PATH には偽の gh しか置かないので、本物は呼べない。"""
    with tempfile.TemporaryDirectory() as name:
        temp = Path(name)
        shutil.copy(TOOL, temp)
        (temp / "kinds.json").write_text(json.dumps(table))
        (temp / "draft.json").write_text(draft)
        if open_titles is not None:
            issues = [{"title": t, "url": f"https://example.invalid/issues/{n}"} for n, t in enumerate(open_titles, 1)]
            (temp / "open.json").write_text(json.dumps(issues))
        (temp / "calls").touch()
        (temp / "gh").write_text(FAKE_GH)
        (temp / "gh").chmod(0o755)
        done = subprocess.run(
            [sys.executable, temp / "tool.py", command, temp / "draft.json"],
            env={**os.environ, "PATH": name}, stdout=subprocess.PIPE, text=True,
        )
        calls = [json.loads(line) for line in (temp / "calls").read_text().splitlines()]
    return done.returncode, done.stdout, calls


def generated(table):
    """表から作った forms を、ファイル名から中身への対応で返す。"""
    with tempfile.TemporaryDirectory() as name:
        temp = Path(name)
        shutil.copy(TOOL, temp)
        (temp / "kinds.json").write_text(json.dumps(table))
        subprocess.run([sys.executable, temp / "tool.py", "forms", temp / "out"], check=True)
        return {path.name: path.read_text() for path in (temp / "out").iterdir()}


def report(code, stdout, calls):
    """終了コード 1 で出た誤りと、gh の呼び出しを 1 行ずつにする。"""
    errors = [line.removeprefix("NG: ") for line in stdout.splitlines()] if code == 1 else []
    return errors + [f"gh {' '.join(args[:2])}" for args, _ in calls]


def sent(calls):
    """gh issue create に渡った題、ラベル、本文を、show の出力の形にする。"""
    text = ""
    for args, body in calls:
        if args[:2] == ["issue", "create"]:
            labels = [value for flag, value in zip(args, args[1:]) if flag == "--label"]
            text += f"題: {args[args.index('--title') + 1]}\nラベル: {', '.join(labels)}\n\n{body}\n"
    return text


def difference(name, got, stored):
    if got == (0, stored.read_text()):
        return []
    lines = difflib.unified_diff(
        stored.read_text().splitlines(), got[1].splitlines(), stored.name, name, lineterm=""
    )
    return ["\n".join([f"{name} が {stored.name} と違う (終了コード {got[0]})", *lines])]


def main():
    decision = json.dumps(DECISION)
    cases = {f"表 {name}": run("show", decision, changed(TABLE, c)) for name, c in TABLE_BREAKS.items()}
    cases |= {f"下書き {name}": run("show", json.dumps(changed(DECISION, c))) for name, c in DRAFT_BREAKS.items()}
    cases |= {f"下書き {name}": run("show", json.dumps(changed(FEATURE, c))) for name, c in CONTRACT_BREAKS.items()}
    cases |= {
        "下書き 1 行の項目に改行": run("show", json.dumps(changed(TASK, lambda d: d["fields"].update(waits_for="a\nb")))),
        "下書き JSON でない": run("show", '{"kind": '),
        "下書き 配列": run("show", "[]"),
        "create 必須の項目がない": run("create", json.dumps(changed(DECISION, lambda d: d["fields"].pop("blocks")))),
        "create 同じ題の issue がある": run(
            "create", decision, open_titles=[DECISION["title"], "決める: " + DECISION["title"]]
        ),
        "create gh issue list が失敗する": run("create", decision, open_titles=None),
    }

    problems = []
    reported = set()
    for name, result in cases.items():
        lines = report(*result)
        if not lines:
            problems.append(f"何も報告しなかった: {name}")
        reported |= {f"{name}: {line}" for line in lines}
    expected = set((HERE / "expected.txt").read_text().splitlines())
    problems += [f"報告されない: {line}" for line in sorted(expected - reported)]
    problems += [f"expected.txt にない: {line}" for line in sorted(reported - expected)]

    for name, path in EXAMPLES.items():
        draft = path.read_text()
        stored = path.with_suffix(".txt")
        code, stdout, _ = run("show", draft)
        problems += difference(f"show {name}", (code, stdout), stored)
        # 接頭辞のない同じ題の issue があっても、別の issue として作る。
        code, _, calls = run("create", draft, open_titles=[json.loads(draft)["title"]])
        problems += difference(f"create {name}", (code, sent(calls)), stored)

    # form-body.md は、GitHub の画面の form が form-body.json と同じ値から作った本文である。
    _, _, calls = run("create", (HERE / "form-body.json").read_text())
    if [body for args, body in calls if args[:2] == ["issue", "create"]] != [(HERE / "form-body.md").read_text()]:
        problems.append("create が gh に渡す本文が、画面の form が作った form-body.md と違う")

    awkward = changed(TABLE, lambda t: t["kinds"][0]["fields"][4].update(description="".join(AWKWARD), options=AWKWARD))
    problems += difference("forms 扱いにくい文字", (0, generated(awkward)["decision.yml"]), HERE / "awkward.yml")

    for problem in problems:
        print(f"NG: {problem}")
    if problems:
        return 1
    print(f"OK: {len(cases)} 件の壊し方がすべて報告され、{len(EXAMPLES)} 件の例が決めた本文になった")
    return 0


if __name__ == "__main__":
    sys.exit(main())

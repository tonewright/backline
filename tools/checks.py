# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check source boundaries and documentation with Python 3.10 or later."""

import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
errors = []


def check(path, condition, message):
    if not condition:
        errors.append(f"{path.relative_to(ROOT)}: {message}")


manifest = ROOT / "Cargo.toml"
command = ["cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--no-deps"]
packages = json.loads(subprocess.check_output(command, cwd=ROOT))["packages"]
check(manifest, len(packages) == 1, "keep a single standalone crate")
deps = packages[0]["dependencies"]
for dep in deps:
    if dep["name"] == "prelude-launch":
        check(manifest, Path(dep["path"]) == ROOT / "vendor/prelude-launch", "use pinned Prelude")
    else:
        check(manifest, (dep["source"] or "").startswith("registry+"), "use public dependencies")
for folder in ("src", "tests", "examples", "benches"):
    for path in (ROOT / folder).rglob("*.rs"):
        text = path.read_text(encoding="utf-8")
        check(path, len(text.splitlines()) <= 500, "over 500 lines")
        check(path, re.match(r"// SPDX-FileCopyrightText: \d{4} stringwright\n"
                             r"// SPDX-License-Identifier: GPL-3.0-or-later\n", text), "missing SPDX header")
        check(path, path.stem not in {"common", "util", "helpers", "misc"}, "choose a subject name")
        if folder == "src" and path.stem not in {"files"}:
            check(path, "std::os::" not in text and "windows_sys::" not in text, "move OS calls to a platform module")
        if folder == "src":
            check(path, not re.search(r"\bunsafe\s*\{|allow\(unsafe_code\)", text), "unexpected unsafe code")

schema_path = ROOT / "docs/request.schema.json"
schema = json.loads(schema_path.read_text(encoding="utf-8"))
for field, size in (("target", 112), ("revision", 64)):
    pattern = re.compile(schema["$defs"][field]["pattern"])
    check(schema_path, pattern.fullmatch("a1" * (size // 2)), f"refuses valid {field}")
    for invalid in ("0" * (size - 1), "0" * (size + 1), "g" * size):
        check(schema_path, not pattern.fullmatch(invalid), f"accepts invalid {field}")
for variant in schema["properties"]["request"]["oneOf"]:
    for field, spec in variant["properties"].items():
        if field in {"game", "target", "revision", "hold_revision"}:
            key = "revision" if field == "hold_revision" else field
            check(schema_path, spec == {"$ref": f"#/$defs/{key}"}, f"use the shared {key} definition")

index = (ROOT / "DECISIONS.md").read_text(encoding="utf-8")
for doc in [*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")]:
    text = doc.read_text(encoding="utf-8")
    if doc.name != "AGENTS.md":
        check(doc, re.match(r"# [^\n]+\n\n\*\*Status:\*\* (built|partly built|design|record|superseded), "
                            r"\d{4}-\d\d-\d\d\. [^\n]{1,275}\n", text), "missing status and date")
    if doc.name != "DECISIONS.md":
        check(doc, f"({doc.relative_to(ROOT).as_posix()})" in index, "missing from DECISIONS.md")
    check(doc, len(text) <= 24000, "over 24000 characters")
    for link in re.findall(r"\]\(([^)]+)\)", text):
        if not link.startswith(("https://", "#")):
            target = (doc.parent / link.split("#")[0]).resolve()
            check(doc, target.is_relative_to(ROOT) and target.is_file(), f"broken local link {link}")

if errors:
    sys.exit("\n".join(errors))
print("Backline source and documentation checks passed")

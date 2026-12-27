# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check source boundaries and documentation with Python 3.10 or later."""

from functools import cache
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
kinds = [kind for target in packages[0]["targets"] for kind in target["kind"]]
check(manifest, kinds.count("lib") == 1 and "bin" not in kinds, "Backline ships a Rust library only")
deps = packages[0]["dependencies"]
prelude = None
for dep in deps:
    if dep["name"] == "prelude-launch":
        prelude = re.fullmatch(r"git\+https://github\.com/tonewright/prelude\?rev=([0-9a-f]{40})",
                               dep["source"] or "")
    else:
        check(manifest, (dep["source"] or "").startswith("registry+"), "use public dependencies")
check(manifest, prelude, "pin upstream Prelude by full commit")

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


@cache
def anchors(path):
    headings = re.findall(r"^#{1,6} (.+)$", path.read_text(encoding="utf-8"), re.MULTILINE)
    return {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}


index = (ROOT / "DECISIONS.md").read_text(encoding="utf-8")
for doc in [*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")]:
    text = doc.read_text(encoding="utf-8")
    if doc.name != "AGENTS.md":
        title = r"# [^\n]+" if doc != ROOT / "README.md" else r'(?:# [^\n]+|<h1 align="center">Backline</h1>)'
        check(doc, re.match(title + r"\n\n", text), "start with a title")
    if doc.name != "DECISIONS.md":
        check(doc, f"({doc.relative_to(ROOT).as_posix()})" in index, "missing from DECISIONS.md")
    check(doc, len(text) <= 24000, "over 24000 characters")
    links = re.findall(r"\]\(([^)]+)\)", text) + re.findall(r'<a href="([^"]+)"', text)
    for link in links:
        if prelude and link.startswith("https://github.com/tonewright/prelude/"):
            check(doc, prelude[1] in link.split("/"), "link to the pinned Prelude revision")
        if link.startswith("https://"):
            continue
        path, _, section = link.partition("#")
        target = (doc.parent / path).resolve() if path else doc
        if not target.is_relative_to(ROOT) or not target.is_file():
            check(doc, False, f"broken local link {link}")
        elif section and target.suffix == ".md":
            check(doc, section in anchors(target), f"missing section {link}")

if errors:
    sys.exit("\n".join(errors))
print("Backline source and documentation checks passed")

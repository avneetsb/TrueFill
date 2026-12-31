#!/usr/bin/env python3
"""Verify repo-relative markdown links and forbid absolute local /Users/ paths."""
from __future__ import annotations

import pathlib
import re
import sys
import urllib.parse

LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
CODE_FENCE_RE = re.compile(r"^```")


def strip_code_blocks(text: str) -> str:
    out_lines: list[str] = []
    in_fence = False
    for line in text.splitlines():
        if CODE_FENCE_RE.match(line.strip()):
            in_fence = not in_fence
            continue
        if not in_fence:
            out_lines.append(line)
    return "\n".join(out_lines)


def check_file(path: pathlib.Path, repo_root: pathlib.Path) -> list[str]:
    errors: list[str] = []
    if not path.is_file():
        return [f"Missing file: {path}"]
    raw = path.read_text(encoding="utf-8")
    body = strip_code_blocks(raw)
    if "/Users/" in body:
        errors.append(f"{path}: contains forbidden absolute local '/Users/' path")
    for match in LINK_RE.finditer(body):
        target = match.group(1).strip().strip("<>")
        if not target or target.startswith(("#", "http://", "https://", "mailto:")):
            continue
        target_no_frag = target.split("#", 1)[0].split("?", 1)[0]
        if not target_no_frag:
            continue
        decoded = urllib.parse.unquote(target_no_frag)
        if decoded.startswith("/"):
            resolved = (repo_root / decoded.lstrip("/")).resolve()
        else:
            resolved = (path.parent / decoded).resolve()
        if not resolved.exists():
            errors.append(f"{path}: broken relative link -> {target} (resolved {resolved})")
    return errors


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print("Usage: verify-docs-links.py <markdown_file> [...]", file=sys.stderr)
        return 2
    repo_root = pathlib.Path(__file__).resolve().parent.parent
    all_errors: list[str] = []
    checked = 0
    for arg in argv[1:]:
        p = pathlib.Path(arg).resolve()
        checked += 1
        all_errors.extend(check_file(p, repo_root))
    if all_errors:
        for err in all_errors:
            print(f"[DOCS-LINK ERROR] {err}", file=sys.stderr)
        return 1
    print(f"[DOCS-LINKS OK] Verified {checked} markdown file(s) with 0 broken links and 0 absolute paths.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))

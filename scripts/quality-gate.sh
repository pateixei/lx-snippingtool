#!/usr/bin/env bash
set -euo pipefail

# Zero-token deterministic quality gate for lx-snippingtool edits
# (especially outputs produced by local Qwen):
#   Layer 1: Diff Guard (protected files, task scope, Rust hygiene scan)
#   Layer 2: Documentation header (AGENTS.md) and script syntax
#   Layer 3: cargo fmt, strict clippy and doc
#   Layer 4: Workspace tests

usage() {
  cat <<'USAGE'
Usage: scripts/quality-gate.sh [options]

Options:
  --task <name>       Task scope: general (default), core, app, unit-tests, docs, pr-triage
  --base <git-ref>    Compare commits from <git-ref>...HEAD in addition to working tree changes (default: HEAD)
  --allow-protected   Allow modifications to protected files and to tests that already exist
  --skip-tests        Skip Layer 4 (still runs Layers 1-3)
  -h, --help          Show this help text
USAGE
}

TASK="general"
BASE="HEAD"
ALLOW_PROTECTED=0
SKIP_TESTS=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --task)
      TASK="${2:?--task requires a value}"
      shift 2
      ;;
    --base)
      BASE="${2:?--base requires a value}"
      shift 2
      ;;
    --allow-protected)
      ALLOW_PROTECTED=1
      shift
      ;;
    --skip-tests)
      SKIP_TESTS=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

case "$TASK" in
  general|core|app|unit-tests|docs|pr-triage) ;;
  *)
    echo "error: unknown --task '$TASK'" >&2
    exit 2
    ;;
esac

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

echo "==> [Layers 1-2] Diff Guard, documentation and syntax (task=$TASK, base=$BASE)"
KINDS="$(
  python3 - "$TASK" "$BASE" "$ALLOW_PROTECTED" <<'PY'
import ast, datetime, fnmatch, os, re, subprocess, sys

task, base, allow_protected = sys.argv[1], sys.argv[2], sys.argv[3] == "1"

def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout

def git_lines(*args):
    return [line for line in git(*args).splitlines() if line.strip()]

# --no-renames: a renamed protected file also shows up under its old name.
ranges = [["HEAD"]] + ([[f"{base}...HEAD"]] if base != "HEAD" else [])
changed = set(git_lines("ls-files", "--others", "--exclude-standard"))
for rng in ranges:
    changed.update(git_lines("diff", "--no-renames", "--name-only", *rng))
changed = sorted(changed)
existed = set(git_lines("ls-tree", "-r", "--name-only", base))

PROTECTED = ["AGENTS.md", "scripts/qwen.sh", "scripts/qwen_session.py", "scripts/quality-gate.sh"]

def scope_ok(path):
    if task == "pr-triage":
        return False
    if task == "core":
        return path.startswith("crates/lx-snip-core/")
    if task == "app":
        return (path.startswith("crates/lx-snippingtool/")
                or path == "packaging/io.github.lx_snippingtool.SnippingTool.desktop")
    if task == "docs":
        return path.startswith("docs/") or path.endswith(".md")
    return True

errors = []
if not allow_protected:
    for path in changed:
        if path in PROTECTED:
            errors.append(f"protected file modified without --allow-protected: {path}")
        elif path in existed and fnmatch.fnmatch(path, "crates/*/tests/*"):
            errors.append(f"existing test modified without --allow-protected: {path}")

out_of_scope = [p for p in changed if not scope_ok(p)]
if out_of_scope:
    errors.append(f"files outside '{task}' task scope: {out_of_scope}")

rs_files = [p for p in changed if p.endswith(".rs") and os.path.exists(p)]

def test_lines(path, lines):
    """1-based numbers of the lines that belong to test code."""
    if "/tests/" in path:
        return set(range(1, len(lines) + 1))
    found, pending, inside, depth = set(), False, False, 0
    for idx, line in enumerate(lines, 1):
        if line.strip().startswith("#[cfg(test)]"):
            pending = True
        opens, closes = line.count("{"), line.count("}")
        if pending and not inside:
            found.add(idx)
            if opens:
                pending, depth = False, opens - closes
                inside = depth > 0
        elif inside:
            found.add(idx)
            depth += opens - closes
            inside = depth > 0
    return found

FORBIDDEN = [
    (re.compile(r"\bunsafe\b"), "unsafe keyword"),
    (re.compile(r"#\[\s*ignore\b"), "#[ignore]"),
    (re.compile(r"#!?\[\s*allow\("), "#[allow(...)]"),
    (re.compile(r"\btodo!\s*\("), "todo!()"),
    (re.compile(r"\bunimplemented!\s*\("), "unimplemented!()"),
    (re.compile(r"\bdbg!\s*\("), "dbg!()"),
]
UNWRAP = re.compile(r"\.(unwrap|expect)\s*\(")

untracked = set(git_lines("ls-files", "--others", "--exclude-standard"))
for path in rs_files:
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        lines = f.read().splitlines()
    added = set()
    if path in untracked:
        added = set(range(1, len(lines) + 1))
    else:
        number = 0
        # Working tree against the base: covers commits and uncommitted edits.
        for raw in git("diff", "-U0", base, "--", path).splitlines():
            if raw.startswith("@@ "):
                number = int(re.search(r"\+(\d+)", raw).group(1))
            elif raw.startswith("+") and not raw.startswith("+++"):
                added.add(number)
                number += 1
    tests = test_lines(path, lines)
    for idx in sorted(added):
        code = lines[idx - 1] if idx <= len(lines) else ""
        if code.lstrip().startswith("//"):
            continue
        for pattern, label in FORBIDDEN:
            if pattern.search(code):
                errors.append(f"disallowed {label} added at {path}:{idx}")
        if UNWRAP.search(code) and idx not in tests:
            errors.append(f"added .unwrap()/.expect() outside test code at {path}:{idx}")

    # Documentation header required by AGENTS.md.
    header = []
    for line in lines:
        if not line.startswith("//!"):
            break
        header.append(line)
    text = "\n".join(header)
    for field in ("//! Módulo:", "//! Objetivos:", "//! Principais itens:"):
        if field not in text:
            errors.append(f"{path}: header lacks '{field}' (see AGENTS.md)")
    today = datetime.date.today().isoformat()
    if f"//! Última alteração: {today}" not in text:
        errors.append(f"{path}: header needs '//! Última alteração: {today}'")

for path in changed:
    if not os.path.exists(path):
        continue
    if path.endswith(".py"):
        try:
            with open(path, "r", encoding="utf-8") as f:
                ast.parse(f.read(), path)
        except SyntaxError as exc:
            errors.append(f"{path}:{exc.lineno}: {exc.msg}")
    elif path.endswith(".sh"):
        res = subprocess.run(["bash", "-n", path], capture_output=True, text=True)
        if res.returncode != 0:
            errors.append(res.stderr.strip())

if errors:
    for error in errors:
        sys.stderr.write(f"FAIL [Layers 1-2]: {error}\n")
    sys.exit(1)

# Anything under crates/ counts: sources can embed other files of the crate.
if any(p.startswith("crates/") or p in ("Cargo.toml", "Cargo.lock") for p in changed):
    print("rust")
PY
)" || exit 1
echo "  Changed files passed."

if [[ "$KINDS" != "rust" ]]; then
  echo "  No Rust workspace changes; skipping cargo."
  echo "PASS: quality-gate completed (task=$TASK)"
  exit 0
fi

echo "==> [Layer 3] Format, Clippy and Docs"
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo doc --locked --workspace --no-deps

echo "==> [Layer 4] Workspace Tests"
if [[ "$SKIP_TESTS" == "1" ]]; then
  echo "  Skipped (--skip-tests)."
else
  cargo test --locked --workspace
fi

echo "PASS: quality-gate completed (task=$TASK)"

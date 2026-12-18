"""Compare Python and Rust terminal snapshots for the ``run`` command.

The comparison deliberately normalizes presentation vocabulary and ANSI escape
codes, but keeps frame geometry and content significant.  This makes it useful
for migration work without turning formatting regressions into false positives.
"""
from __future__ import annotations

import argparse
import difflib
import re
import sys
from pathlib import Path

ANSI: re.Pattern[str] = re.compile(r"\x1b\[[0-9;]*m")
LABELS: dict[str, str] = {
    "INSERIDO": "input",
    "ESPERADO": "expected",
    "RECEBIDO": "received",
    "DESIGUAL": "difference",
    "primeiro": "first",
    "saída_incorreta": "wrong_output",
    "saída_correta__": "correct_output",
    "não_verificado_": "untested",
}


def normalize_line(line: str, *, ignore_trailing: bool) -> str:
    """Normalize only known presentation differences in one snapshot line."""
    normalized: str = ANSI.sub("", line)
    for source, target in LABELS.items():
        normalized = normalized.replace(source, target)
    if ignore_trailing:
        normalized = normalized.rstrip()
    return normalized


def snapshot_files(folder: Path) -> dict[Path, Path]:
    """Return snapshots indexed by relative path without its capture suffix."""
    return {
        path.relative_to(folder).with_suffix(""): path
        for path in folder.rglob("*")
        if path.is_file() and path.suffix in {".exp", ".rec", ".txt", ".out"}
    }


def compare_file(
    python_file: Path,
    rust_file: Path,
    relative: Path,
    *,
    ignore_trailing: bool,
) -> bool:
    """Compare a pair of files and print a unified diff when they diverge."""
    python_lines: list[str] = [
        normalize_line(line, ignore_trailing=ignore_trailing)
        for line in python_file.read_text(encoding="utf-8").splitlines()
    ]
    rust_lines: list[str] = [
        normalize_line(line, ignore_trailing=ignore_trailing)
        for line in rust_file.read_text(encoding="utf-8").splitlines()
    ]
    if python_lines == rust_lines:
        return True
    print(f"\nSnapshot mismatch: {relative}", file=sys.stderr)
    diff: str = "\n".join(
        difflib.unified_diff(
            python_lines,
            rust_lines,
            fromfile=f"python/{relative}",
            tofile=f"rust/{relative}",
            lineterm="",
        )
    )
    print(diff, file=sys.stderr)
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("python_snapshots", type=Path)
    parser.add_argument("rust_snapshots", type=Path)
    parser.add_argument(
        "--ignore-trailing",
        action="store_true",
        help="ignore only trailing spaces, preserving frame width otherwise",
    )
    arguments: argparse.Namespace = parser.parse_args()
    python_files: dict[Path, Path] = snapshot_files(arguments.python_snapshots)
    rust_files: dict[Path, Path] = snapshot_files(arguments.rust_snapshots)
    relative_paths: list[Path] = sorted(set(python_files) | set(rust_files))
    success: bool = True
    for relative in relative_paths:
        python_file: Path | None = python_files.get(relative)
        rust_file: Path | None = rust_files.get(relative)
        if python_file is None or rust_file is None:
            missing: str = "Python" if python_file is None else "Rust"
            print(f"Missing {missing} snapshot: {relative}", file=sys.stderr)
            success = False
            continue
        success = compare_file(
            python_file,
            rust_file,
            relative,
            ignore_trailing=arguments.ignore_trailing,
        ) and success
    print(f"Compared {len(relative_paths)} snapshot(s): {'OK' if success else 'FAILED'}")
    return 0 if success else 1


if __name__ == "__main__":
    raise SystemExit(main())

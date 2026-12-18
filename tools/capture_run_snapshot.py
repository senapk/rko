"""Capture a terminal ``tko run`` session without pseudo-terminal metadata."""
from __future__ import annotations

import argparse
import os
import pty
import select
import subprocess
import sys
from pathlib import Path


def capture(command: list[str], cwd: Path) -> tuple[int, str]:
    """Run a command attached to a pseudo-terminal and return status/output."""
    master: int
    slave: int
    master, slave = pty.openpty()
    environment: dict[str, str] = os.environ.copy()
    environment["NO_COLOR"] = "1"
    environment["FORCE_COLOR"] = "0"
    process = subprocess.Popen(
        command,
        cwd=cwd,
        stdin=subprocess.DEVNULL,
        stdout=slave,
        stderr=slave,
        env=environment,
        close_fds=True,
    )
    os.close(slave)
    chunks: list[bytes] = []
    try:
        while True:
            ready, _, _ = select.select([master], [], [], 0.2)
            if ready:
                try:
                    chunks.append(os.read(master, 65536))
                except OSError:
                    break
            if process.poll() is not None and not ready:
                break
    finally:
        os.close(master)
    return process.wait(), b"".join(chunks).decode("utf-8", errors="replace").replace("\r\n", "\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cwd", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    arguments: argparse.Namespace = parser.parse_args()
    if arguments.command and arguments.command[0] == "--":
        arguments.command.pop(0)
    if not arguments.command:
        parser.error("a command is required after the options")
    status, output = capture(arguments.command, arguments.cwd)
    arguments.output.write_text(output, encoding="utf-8")
    print(f"captured {len(output.splitlines())} lines; exit code: {status}")
    return status


if __name__ == "__main__":
    raise SystemExit(main())

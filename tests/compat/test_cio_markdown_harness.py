"""Recaptura do oráculo CIO/Markdown."""
from pathlib import Path
import subprocess
import sys

ROOT: Path = Path(__file__).resolve().parents[2]


def test_cio_markdown_oracle_is_reproducible(tmp_path: Path) -> None:
    actual: Path = tmp_path / "cio-markdown.json"
    capture = subprocess.run([sys.executable, str(ROOT / "tools/cio_compat.py"), str(actual)], cwd=ROOT, capture_output=True, text=True, timeout=15, check=False)
    assert capture.returncode == 0, capture.stderr
    assert actual.read_bytes() == (ROOT / "tests/compat/cio-markdown.expected.json").read_bytes()
    assert actual.with_suffix(".provenance.json").read_bytes() == (ROOT / "tests/compat/cio-markdown.expected.provenance.json").read_bytes()

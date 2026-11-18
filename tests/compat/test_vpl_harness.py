"""A captura Python VPL deve continuar reproduzindo o oráculo revisado."""
from pathlib import Path
import subprocess
import sys

ROOT: Path = Path(__file__).resolve().parents[2]


def test_vpl_oracle_is_reproducible(tmp_path: Path) -> None:
    actual: Path = tmp_path / 'vpl.json'
    capture: subprocess.CompletedProcess[str] = subprocess.run(
        [sys.executable, str(ROOT / 'tools/vpl_compat.py'), str(actual)],
        cwd=ROOT, capture_output=True, text=True, timeout=15, check=False,
    )
    assert capture.returncode == 0, capture.stderr
    comparison: subprocess.CompletedProcess[str] = subprocess.run(
        [sys.executable, str(ROOT / 'tools/tio_compat.py'), 'compare', 'tests/compat/vpl.expected.json', str(actual)],
        cwd=ROOT, capture_output=True, text=True, timeout=15, check=False,
    )
    assert comparison.returncode == 0, comparison.stderr
    assert actual.with_suffix('.provenance.json').read_bytes() == (ROOT / 'tests/compat/vpl.expected.provenance.json').read_bytes()

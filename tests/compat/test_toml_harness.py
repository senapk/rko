"""Recaptura TOML sem alterar o oráculo revisado."""
from pathlib import Path
import subprocess
import sys

ROOT: Path=Path(__file__).resolve().parents[2]


def test_toml_reference_is_reproducible(tmp_path: Path) -> None:
    actual: Path=tmp_path/'toml.json'
    result: subprocess.CompletedProcess[str]=subprocess.run(
        [sys.executable,str(ROOT/'tools/toml_compat.py'),str(actual)],cwd=ROOT,
        capture_output=True,text=True,timeout=15,check=False,
    )
    assert result.returncode==0,result.stderr
    comparison: subprocess.CompletedProcess[str]=subprocess.run(
        [sys.executable,str(ROOT/'tools/tio_compat.py'),'compare','tests/compat/toml.expected.json',str(actual)],
        cwd=ROOT,capture_output=True,text=True,timeout=15,check=False,
    )
    assert comparison.returncode==0,comparison.stderr
    assert actual.with_suffix('.provenance.json').read_bytes()==(ROOT/'tests/compat/toml.expected.provenance.json').read_bytes()

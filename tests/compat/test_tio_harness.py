"""Verifica a captura do oráculo e a sensibilidade da comparação de contratos."""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys

import pytest

ROOT: Path = Path(__file__).resolve().parents[2]
TOOL: Path = ROOT / 'tools/tio_compat.py'


def invoke(*arguments: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, str(TOOL), *arguments], cwd=ROOT, capture_output=True, text=True, timeout=15, check=False)


def write_json(path: Path, payload: object) -> None:
    path.write_text(json.dumps(payload, ensure_ascii=False), encoding='utf-8')


def test_capture_reproduces_reviewed_oracle(tmp_path: Path) -> None:
    actual: Path = tmp_path / 'actual.json'
    result: subprocess.CompletedProcess[str] = invoke('capture', '--output', str(actual))
    assert result.returncode == 0, result.stderr
    comparison: subprocess.CompletedProcess[str] = invoke('compare', 'tests/compat/tio.expected.json', str(actual))
    assert comparison.returncode == 0, comparison.stderr
    assert actual.with_suffix('.provenance.json').read_bytes() == (ROOT / 'tests/compat/tio.expected.provenance.json').read_bytes()


def test_compare_ignores_object_key_order(tmp_path: Path) -> None:
    expected: Path = tmp_path / 'expected.json'
    actual: Path = tmp_path / 'actual.json'
    write_json(expected, {'input': 'x\n', 'grade': None})
    write_json(actual, {'grade': None, 'input': 'x\n'})
    assert invoke('compare', str(expected), str(actual)).returncode == 0


@pytest.mark.parametrize(('left', 'right'), [
    ('', '\n'),
    ('x\n', 'x\r\n'),
    ('x ', 'x'),
    ('café', 'cafe\u0301'),
    ([{'id': 'a'}, {'id': 'b'}], [{'id': 'b'}, {'id': 'a'}]),
    ({'grade': None}, {'grade': 0}),
    ({'grade': 1}, {'grade': True}),
    ({'error': None}, {'error': {'type': 'ValueError', 'message': 'inválido'}}),
])
def test_compare_rejects_contract_changes(tmp_path: Path, left: object, right: object) -> None:
    expected: Path = tmp_path / 'expected.json'
    actual: Path = tmp_path / 'actual.json'
    write_json(expected, left)
    write_json(actual, right)
    result: subprocess.CompletedProcess[str] = invoke('compare', str(expected), str(actual))
    assert result.returncode == 1
    assert '--- ' in result.stderr and '+++ ' in result.stderr

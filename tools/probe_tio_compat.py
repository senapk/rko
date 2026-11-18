"""Sondas diferenciais determinísticas das fronteiras regex/int Python × Rust."""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT: Path = Path(__file__).resolve().parents[1]
EVIDENCE: Path = ROOT / 'docs/migration/evidence'


def main() -> int:
    labels: list[str] = [
        '', 'nome', ' nome  ', '25%', 'nome 25%', 'nome 25% ',
        'nome -0%', 'nome +٢_٥%', 'nome 1__0%', 'nome _1%', 'nome 1_%',
        'nome ²%', 'nome \t25%', 'nome \u008525%', 'nome \u001c25%',
        'nome 1\t%', 'nome ９９%', 'nome ' + '0' * 4300 + '%',
        'nome ' + '0' * 4301 + '%',
    ]
    texts: list[str] = []
    for label in labels:
        for indent in ['', '  ', '\t']:
            for end in ['', '\n', '\r\n']:
                texts.append(f'{indent}>>> INSERT {label}\nx\n{indent}=== EXPECT\ny\n{indent}<<< FINISH{end}')
    for control in ['INSERT', 'EXPECT', 'FINISH']:
        for suffix in [' ', '\t', '\r', ' extra']:
            texts.append('>>>>>>>> INSERT nome\nx\n======== EXPECT\ny\n<<<<<<<< FINISH\n'.replace(control, control + suffix))
    with TemporaryDirectory(prefix='tko-tio-probes-') as temporary:
        directory: Path = Path(temporary)
        manifest: list[dict[str, str]] = []
        for index, text in enumerate(texts):
            name: str = f'probe-{index:04}'
            (directory / f'{name}.tio').write_bytes(text.encode('utf-8'))
            manifest.append({'id': name, 'file': f'{name}.tio', 'description': 'Sonda determinística regex/int'})
        (directory / 'manifest.json').write_text(json.dumps(manifest))
        expected: Path = directory / 'python.json'
        actual: Path = directory / 'rust.json'
        capture: subprocess.CompletedProcess[str] = subprocess.run(
            [sys.executable, str(ROOT / 'tools/tio_compat.py'), 'capture', '--reference', str(ROOT / 'reference/tko-python'), '--fixtures', str(directory), '--output', str(expected)],
            capture_output=True, text=True, timeout=30, check=False,
        )
        if capture.returncode:
            print(capture.stderr, file=sys.stderr)
            return capture.returncode
        with actual.open('w') as output:
            rust: subprocess.CompletedProcess[str] = subprocess.run(
                [str(ROOT / 'target/debug/tko'), 'compat-tio', str(directory / 'manifest.json')],
                stdout=output, stderr=subprocess.PIPE, text=True, timeout=30, check=False,
            )
        if rust.returncode:
            print(rust.stderr, file=sys.stderr)
            return rust.returncode
        comparison: subprocess.CompletedProcess[str] = subprocess.run(
            [sys.executable, str(ROOT / 'tools/tio_compat.py'), 'compare', str(expected), str(actual)],
            capture_output=True, text=True, timeout=30, check=False,
        )
        if comparison.returncode:
            # Preservar documentos e saídas para reproduzir qualquer divergência.
            import shutil
            shutil.copytree(directory, EVIDENCE / 'tio-probe-failure', dirs_exist_ok=True)
            print(comparison.stderr, file=sys.stderr)
        print(f'{len(texts)} sondas; retorno da comparação: {comparison.returncode}')
        return comparison.returncode


if __name__ == '__main__':
    raise SystemExit(main())

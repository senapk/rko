"""Captura importação e exportação VPL da referência Python local."""
from __future__ import annotations

from contextlib import redirect_stderr, redirect_stdout
import hashlib
import importlib
import io
import json
from pathlib import Path
import sys
from typing import Protocol, TypedDict, cast


class Fixture(TypedDict):
    id: str
    file: str


class Data(Protocol):
    case: str
    input: str
    output: str
    grade: int | None


class Parser(Protocol):
    def parse_vpl(self, text: str) -> list[Data]: ...
    def to_vpl(self, unit: Data) -> str: ...


class Module(Protocol):
    VplParser: Parser
    __file__: str


def main() -> None:
    root: Path = Path(__file__).resolve().parents[1]
    source: Path = root / 'reference/tko-python/src'
    sys.path.insert(0, str(source))
    module: Module = cast(Module, importlib.import_module('tko.loader.vpl_parser'))
    if not Path(module.__file__).resolve().is_relative_to(source):
        raise RuntimeError('Parser importado fora da referência')
    fixtures: Path = root / 'tests/compat/fixtures/vpl'
    manifest: list[Fixture] = cast(list[Fixture], json.loads((fixtures / 'manifest.json').read_text()))
    scenarios: list[dict[str, object]] = []
    hashes: dict[str, str] = {}
    for fixture in manifest:
        raw: bytes = (fixtures / fixture['file']).read_bytes()
        hashes[fixture['file']] = hashlib.sha256(raw).hexdigest()
        stdout: io.StringIO = io.StringIO()
        stderr: io.StringIO = io.StringIO()
        cases: list[dict[str, object]] = []
        error: dict[str, str] | None = None
        with redirect_stdout(stdout), redirect_stderr(stderr):
            try:
                units: list[Data] = module.VplParser.parse_vpl(raw.decode('utf-8'))
                cases = [{'name': unit.case, 'input': unit.input, 'expected': unit.output, 'grade': unit.grade, 'source': f'fixtures/vpl/{fixture["file"]}', 'vpl': module.VplParser.to_vpl(unit)} for unit in units]
            except Exception as exc:
                error = {'type': type(exc).__name__, 'message': str(exc)}
        scenarios.append({'id': fixture['id'], 'cases': cases, 'stdout': stdout.getvalue(), 'stderr': stderr.getvalue(), 'error': error})
    output: Path = Path(sys.argv[1])
    output.write_text(json.dumps({'schema_version': 1, 'scenarios': scenarios}, ensure_ascii=False, indent=2) + '\n')
    provenance: dict[str, object] = {'reference_commit': '66b1b77827146e0ab2091c75cad87b9f0061594d', 'python_version': sys.version.split()[0], 'fixtures_sha256': hashes, 'normalizations': ['source lógica relativa; nenhum conteúdo normalizado'], 'sources_sha256': {str(path.relative_to(source)): hashlib.sha256(path.read_bytes()).hexdigest() for path in [Path(module.__file__), source / 'tko/loader/case_data.py']}, 'manifest_sha256': hashlib.sha256((fixtures / 'manifest.json').read_bytes()).hexdigest()}
    output.with_suffix('.provenance.json').write_text(json.dumps(provenance, ensure_ascii=False, indent=2) + '\n')
    print(f'{len(scenarios)} cenários; {sum(len(cast(list[object], item["cases"])) for item in scenarios)} casos')


if __name__ == '__main__':
    main()

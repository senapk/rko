"""Captura TIO da referência ou compara JSON de qualquer implementação."""
from __future__ import annotations

import argparse
from contextlib import redirect_stderr, redirect_stdout
import difflib
import hashlib
import importlib
import io
import json
from pathlib import Path
import sys
from typing import Protocol, TypedDict, cast


type Json = None | bool | int | float | str | list[Json] | dict[str, Json]


class Fixture(TypedDict):
    id: str
    file: str
    description: str


class Unit(Protocol):
    case: str
    input: str
    grade: int | None
    source: Path

    def get_expected(self) -> str: ...


class Parser(Protocol):
    def parse_tio(self, text: str, source: Path) -> list[Unit]: ...


class Commands(Protocol):
    def add_parser(self, name: str) -> argparse.ArgumentParser: ...


class ParserModule(Protocol):
    TioParser: Parser
    __file__: str


def canonical(value: object) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2, allow_nan=False) + '\n'


def compare(expected: Path, actual: Path) -> int:
    # json.loads é uma fronteira não tipada; o resultado fica restrito ao modelo JSON.
    left: Json = cast(Json, json.loads(expected.read_text(encoding='utf-8')))
    right: Json = cast(Json, json.loads(actual.read_text(encoding='utf-8')))
    first: str = canonical(left)
    second: str = canonical(right)
    if first == second:
        print('JSON equivalente (ordem de chaves ignorada; arrays e texto preservados).')
        return 0
    sys.stderr.writelines(difflib.unified_diff(first.splitlines(keepends=True), second.splitlines(keepends=True), fromfile=str(expected), tofile=str(actual)))
    return 1


def capture(reference: Path, fixtures: Path, output: Path) -> int:
    source_root: Path = reference.resolve() / 'src'
    sys.path.insert(0, str(source_root))
    module: ParserModule = cast(ParserModule, importlib.import_module('tko.loader.tio_parser'))
    parser_path: Path = Path(module.__file__).resolve()
    if not parser_path.is_relative_to(source_root):
        raise RuntimeError(f'Parser importado fora da referência: {parser_path}')
    # Manifesto interno do corpus; não aceitar caminhos que escapem da pasta de fixtures.
    manifest: list[Fixture] = cast(list[Fixture], json.loads((fixtures / 'manifest.json').read_text(encoding='utf-8')))
    records: list[dict[str, object]] = []
    fingerprints: dict[str, str] = {}
    seen: set[str] = set()
    for fixture in manifest:
        name: str = fixture['id']
        if name in seen:
            raise ValueError(f'ID duplicado: {name}')
        seen.add(name)
        path: Path = (fixtures / fixture['file']).resolve()
        if not path.is_relative_to(fixtures.resolve()):
            raise ValueError(f'Caminho fora do corpus: {path}')
        raw: bytes = path.read_bytes()
        text: str = raw.decode('utf-8')  # Sem universal-newline ou NFC: fronteira do parser puro.
        logical_source: Path = Path('fixtures/tio') / fixture['file']
        stdout: io.StringIO = io.StringIO()
        stderr: io.StringIO = io.StringIO()
        units: list[Unit] = []
        error: dict[str, str] | None = None
        with redirect_stdout(stdout), redirect_stderr(stderr):
            try:
                units = module.TioParser.parse_tio(text, logical_source)
            except Exception as exc:
                error = {'type': type(exc).__name__, 'message': str(exc)}
        cases: list[dict[str, object]] = [
            {'name': unit.case, 'input': unit.input, 'expected': unit.get_expected(), 'grade': unit.grade, 'source': unit.source.as_posix()}
            for unit in units
        ]
        records.append({'id': name, 'cases': cases, 'stdout': stdout.getvalue(), 'stderr': stderr.getvalue(), 'error': error})
        fingerprints[fixture['file']] = hashlib.sha256(raw).hexdigest()
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(canonical({'schema_version': 1, 'scenarios': records}), encoding='utf-8')
    provenance: dict[str, object] = {
        'parser': 'tko.loader.tio_parser.TioParser.parse_tio',
        'python_version': sys.version.split()[0],
        'reference_commit': '66b1b77827146e0ab2091c75cad87b9f0061594d',
        'parser_sha256': hashlib.sha256(parser_path.read_bytes()).hexdigest(),
        'unit_sha256': hashlib.sha256((source_root / 'tko/run/unit.py').read_bytes()).hexdigest(),
        'manifest_sha256': hashlib.sha256((fixtures / 'manifest.json').read_bytes()).hexdigest(),
        'fixtures_sha256': fingerprints,
        'normalizations': ['origem lógica relativa fixtures/tio/<arquivo>; nenhuma normalização de conteúdo'],
    }
    output.with_suffix('.provenance.json').write_text(canonical(provenance), encoding='utf-8')
    print(f'{len(records)} cenários; {sum(len(cast(list[object], record["cases"])) for record in records)} casos -> {output}')
    return 0


def main() -> int:
    parser: argparse.ArgumentParser = argparse.ArgumentParser(description=__doc__)
    commands: Commands = parser.add_subparsers(dest='command', required=True)
    capture_parser: argparse.ArgumentParser = commands.add_parser('capture')
    capture_parser.add_argument('--reference', type=Path, default=Path('reference/tko-python'))
    capture_parser.add_argument('--fixtures', type=Path, default=Path('tests/compat/fixtures/tio'))
    capture_parser.add_argument('--output', type=Path, required=True)
    compare_parser: argparse.ArgumentParser = commands.add_parser('compare')
    compare_parser.add_argument('expected', type=Path)
    compare_parser.add_argument('actual', type=Path)
    args: argparse.Namespace = parser.parse_args()
    if args.command == 'capture':
        return capture(args.reference, args.fixtures, args.output)
    return compare(args.expected, args.actual)


if __name__ == '__main__':
    raise SystemExit(main())

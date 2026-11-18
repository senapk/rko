"""Capture the reference CIO parser and Markdown source loader."""
from __future__ import annotations

import hashlib
import importlib
import json
from pathlib import Path
import sys
from typing import Protocol, TypedDict, cast


class Fixture(TypedDict):
    id: str
    file: str


class Unit(Protocol):
    case: str
    input: str
    grade: int | None

    def get_expected(self) -> str: ...


class CioParser(Protocol):
    def parse_cio(self, text: str, source: Path) -> list[Unit]: ...


class LoaderClass(Protocol):
    def parse_source(self, source: Path) -> list[Unit]: ...


class ParserModule(Protocol):
    CioParser: CioParser
    __file__: str


def case_data(unit: Unit, source: str) -> dict[str, object]:
    return {
        "name": unit.case,
        "input": unit.input,
        "expected": unit.get_expected(),
        "grade": unit.grade,
        "source": source,
    }


def main() -> None:
    root: Path = Path(__file__).resolve().parents[1]
    source_root: Path = root / "reference/tko-python/src"
    sys.path.insert(0, str(source_root))
    cio_module: ParserModule = cast(ParserModule, importlib.import_module("tko.loader.cio_parser"))
    loader_module = importlib.import_module("tko.loader.loader")
    loader: LoaderClass = cast(LoaderClass, loader_module.Loader)
    if not Path(cio_module.__file__).resolve().is_relative_to(source_root):
        raise RuntimeError("CioParser importado fora da referência")
    fixture_root: Path = (root / "tests/compat/fixtures/cio").resolve()
    manifest: list[Fixture] = cast(list[Fixture], json.loads((fixture_root / "manifest.json").read_text()))
    scenarios: list[dict[str, object]] = []
    for fixture in manifest:
        path: Path = fixture_root / fixture["file"]
        content: str = path.read_bytes().decode("utf-8")
        units: list[Unit] = cio_module.CioParser.parse_cio(content, Path("fixtures/cio") / fixture["file"])
        scenarios.append({
            "id": fixture["id"],
            "cases": [case_data(unit, f"fixtures/cio/{fixture['file']}") for unit in units],
        })

    markdown_root: Path = (root / "tests/compat/fixtures/markdown").resolve()
    markdown_manifest: list[Fixture] = cast(list[Fixture], json.loads((markdown_root / "manifest.json").read_text()))
    markdown: list[dict[str, object]] = []
    for fixture in markdown_manifest:
        path = markdown_root / fixture["file"]
        units = loader.parse_source(path)
        markdown.append({
            "id": fixture["id"],
            "cases": [case_data(unit, f"fixtures/markdown/{fixture['file']}") for unit in units],
        })

    output: Path = Path(sys.argv[1])
    output.write_text(json.dumps({"schema_version": 1, "cio": scenarios, "markdown": markdown}, ensure_ascii=False, indent=2) + "\n")
    files: list[Path] = [path for path in fixture_root.rglob("*") if path.is_file()] + [path for path in markdown_root.rglob("*") if path.is_file()]
    provenance: dict[str, object] = {
        "reference_commit": "66b1b77827146e0ab2091c75cad87b9f0061594d",
        "python_version": sys.version.split()[0],
        "sources_sha256": {
            "tko/loader/cio_parser.py": hashlib.sha256((source_root / "tko/loader/cio_parser.py").read_bytes()).hexdigest(),
            "tko/loader/loader.py": hashlib.sha256((source_root / "tko/loader/loader.py").read_bytes()).hexdigest(),
            "tko/loader/tio_parser.py": hashlib.sha256((source_root / "tko/loader/tio_parser.py").read_bytes()).hexdigest(),
            "tko/loader/toml_parser.py": hashlib.sha256((source_root / "tko/loader/toml_parser.py").read_bytes()).hexdigest(),
        },
        "fixtures_sha256": {path.relative_to(root).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in files},
        "normalizations": ["origens lógicas relativas; Loader.parse_source usa Decoder na entrada Markdown"],
    }
    output.with_suffix(".provenance.json").write_text(json.dumps(provenance, ensure_ascii=False, indent=2) + "\n")
    print(f"{len(scenarios)} CIO e {len(markdown)} Markdown capturados")


if __name__ == "__main__":
    main()

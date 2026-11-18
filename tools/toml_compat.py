"""Captura TOML: conteúdo, inclusões, diagnósticos e exportação por caso."""
from __future__ import annotations
from contextlib import redirect_stderr, redirect_stdout
import datetime
import math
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


class Unit(Protocol):
    label: object
    input: str
    output: str


class Parser(Protocol):
    def extract_toml_units(self, content: str, file: Path) -> list[Unit]: ...
    def data_to_toml_test(self, label: object, input: str, output: str) -> str: ...
    def create_empty_toml(self) -> str: ...


class Module(Protocol):
    TomlParser: Parser
    __file__: str


class Writer(Protocol):
    def getvalue(self) -> str: ...


class Console(Protocol):
    def capture(self) -> object: ...


class ConsoleModule(Protocol):
    Console: Console


class Language(Protocol):
    def set_language(self, language: str) -> str: ...


class Capture(Protocol):
    def __enter__(self) -> Writer: ...
    def __exit__(self, exc_type: object, exc_value: object, traceback: object) -> object: ...


def json_label(value: object) -> object:
    if isinstance(value, (datetime.date, datetime.time)):
        return {'$python_type':type(value).__name__,'iso':value.isoformat()}
    if isinstance(value,float) and not math.isfinite(value):
        return {'$python_float':str(value)}
    if isinstance(value,list):
        return [json_label(item) for item in cast(list[object],value)]
    if isinstance(value,dict):
        return {key:json_label(item) for key,item in cast(dict[str,object],value).items()}
    return value


def main() -> None:
    root: Path = Path(__file__).resolve().parents[1]
    source: Path = root/'reference/tko-python/src'
    sys.path.insert(0,str(source))
    module: Module = cast(Module,importlib.import_module('tko.loader.toml_parser'))
    if not Path(module.__file__).resolve().is_relative_to(source):
        raise RuntimeError('Parser importado fora da referência')
    console: ConsoleModule = cast(ConsoleModule,importlib.import_module('tko.util.console'))
    language: Language = cast(Language,importlib.import_module('tko.i18n'))
    language.set_language('pt')
    fixtures: Path = (root/'tests/compat/fixtures/toml').resolve()
    manifest: list[Fixture] = cast(list[Fixture],json.loads((fixtures/'manifest.json').read_text()))
    scenarios: list[dict[str,object]]=[]
    for fixture in manifest:
        file: Path = fixtures/fixture['file']
        content: str = file.read_bytes().decode('utf-8').replace('{ROOT}',fixtures.as_posix())
        stdout: io.StringIO=io.StringIO()
        stderr: io.StringIO=io.StringIO()
        cases: list[dict[str,object]]=[]
        error: dict[str,str]|None=None
        with redirect_stdout(stdout),redirect_stderr(stderr),cast(Capture,console.Console.capture()) as captured:
            try:
                units: list[Unit]=module.TomlParser.extract_toml_units(content,file)
                cases=[{'name':json_label(unit.label),'input':unit.input,'expected':unit.output,'toml':module.TomlParser.data_to_toml_test(unit.label,unit.input,unit.output)} for unit in units]
            except Exception as exc:
                error={'type':type(exc).__name__,'message':str(exc).replace(fixtures.as_posix(),'{ROOT}')}
        scenarios.append({'id':fixture['id'],'cases':cases,'stdout':stdout.getvalue()+captured.getvalue(),'stderr':stderr.getvalue(),'error':error})
    output: Path=Path(sys.argv[1])
    output.write_text(json.dumps({'schema_version':1,'empty_template':module.TomlParser.create_empty_toml(),'scenarios':scenarios},indent=2,ensure_ascii=False,allow_nan=False)+'\n')
    files: list[Path]=sorted(fixtures.rglob('*'))
    origins: list[Path]=[source/'tko/loader/toml_parser.py',source/'tko/loader/unit_data.py',source/'tko/util/decoder.py']
    provenance: dict[str,object]={'reference_commit':'66b1b77827146e0ab2091c75cad87b9f0061594d','python_version':sys.version.split()[0],'language':'pt','fixtures_sha256':{path.relative_to(fixtures).as_posix():hashlib.sha256(path.read_bytes()).hexdigest() for path in files if path.is_file()},'sources_sha256':{path.relative_to(source).as_posix():hashlib.sha256(path.read_bytes()).hexdigest() for path in origins},'normalizations':['{ROOT} no load absoluto e mensagens de caminhos; conteúdo principal sem Decoder; inclusões usam Decoder original']}
    output.with_suffix('.provenance.json').write_text(json.dumps(provenance,indent=2,ensure_ascii=False)+'\n')
    print(f'{len(scenarios)} cenários TOML')


if __name__=='__main__':
    main()

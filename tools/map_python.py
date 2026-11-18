"""Gera um inventário estático reproduzível; não importa nem executa o original."""
from __future__ import annotations

import argparse
import ast
import csv
import json
from collections import Counter
from pathlib import Path


def main() -> None:
    parser: argparse.ArgumentParser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--output", type=Path, default=Path("docs/migration"))
    args: argparse.Namespace = parser.parse_args()
    source: Path = args.source.resolve()
    output: Path = args.output
    output.mkdir(parents=True, exist_ok=True)
    root: Path = source / "src"
    files: list[Path] = sorted((root / "tko").rglob("*.py"))
    modules: dict[str, Path] = {}
    for path in files:
        parts: tuple[str, ...] = path.relative_to(root).with_suffix("").parts
        name: str = ".".join(parts[:-1] if parts[-1] == "__init__" else parts)
        modules[name] = path
    rows: list[dict[str, str | int]] = []
    edges: set[tuple[str, str]] = set()
    external: Counter[str] = Counter()
    for name, path in sorted(modules.items()):
        text: str = path.read_text(encoding="utf-8")
        tree: ast.Module = ast.parse(text, filename=str(path))
        imports: set[str] = set()
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                imports.update(alias.name for alias in node.names)
            elif isinstance(node, ast.ImportFrom):
                base: str = node.module or ""
                if node.level:
                    package: list[str] = name.split(".") if path.name == "__init__.py" else name.split(".")[:-1]
                    base = ".".join(package[:len(package) - node.level + 1] + ([base] if base else []))
                imports.add(base)
                imports.update(f"{base}.{alias.name}" for alias in node.names)
        internal: set[str] = set()
        for imported in imports:
            candidate: str = imported
            while candidate and candidate not in modules:
                candidate = candidate.rpartition(".")[0]
            if candidate and candidate != name:
                internal.add(candidate)
            elif imported and not imported.startswith("tko"):
                external[imported.split(".")[0]] += 1
        edges.update((name, target) for target in internal)
        symbols: list[str] = [node.name for node in tree.body if isinstance(node, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef))]
        rows.append({"file": str(path.relative_to(source)), "module": name,
                     "subsystem": name.split(".")[1] if "." in name else "root",
                     "lines": len(text.splitlines()), "summary": ast.get_docstring(tree) or "",
                     "symbols": "; ".join(symbols), "internal_dependencies": "; ".join(sorted(internal)),
                     "responsibility_review": "pending", "rust_target": "", "migration_status": "mapped_static"})
    with (output / "inventory.csv").open("w", newline="", encoding="utf-8") as stream:
        writer: csv.DictWriter[str] = csv.DictWriter(stream, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    graph: dict[str, object] = {"source": str(source), "scope": "src/tko/**/*.py; static imports only", "nodes": sorted(modules), "edges": sorted(edges), "import_roots": dict(external.most_common())}
    (output / "dependencies.json").write_text(json.dumps(graph, indent=2, ensure_ascii=False) + "\n")
    counts: Counter[str] = Counter(str(row["subsystem"]) for row in rows)
    lines: list[str] = ["# Inventário estático", "", "Gerado por `tools/map_python.py`. Responsabilidades ainda exigem revisão humana.", "", f"{len(rows)} módulos; {sum(int(row['lines']) for row in rows)} linhas; {len(edges)} dependências internas.", "", "| Subsistema | Módulos |", "|---|---:|"]
    lines.extend(f"| {key} | {count} |" for key, count in counts.most_common())
    lines.extend(["", "Limites: imports condicionais são incluídos; imports dinâmicos, chamadas, arquivos compartilhados e efeitos externos não são inferidos. Raízes de imports misturam biblioteca padrão e pacotes externos.", ""])
    (output / "inventory.md").write_text("\n".join(lines))
    print(f"{len(rows)} modules, {len(edges)} edges -> {output}")


if __name__ == "__main__":
    main()

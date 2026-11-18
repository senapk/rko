"""Resume ciclos e dependências externas ao subsistema a partir do mapa estático."""
from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path
from typing import TypedDict, cast


class Graph(TypedDict):
    nodes: list[str]
    edges: list[list[str]]


def components(adjacency: dict[str, set[str]]) -> list[list[str]]:
    next_index: int = 0
    indices: dict[str, int] = {}
    low: dict[str, int] = {}
    stack: list[str] = []
    active: set[str] = set()
    result: list[list[str]] = []

    def visit(node: str) -> None:
        nonlocal next_index
        indices[node] = next_index
        low[node] = next_index
        next_index += 1
        stack.append(node)
        active.add(node)
        for target in sorted(adjacency[node]):
            if target not in indices:
                visit(target)
                low[node] = min(low[node], low[target])
            elif target in active:
                low[node] = min(low[node], indices[target])
        if low[node] == indices[node]:
            group: list[str] = []
            while True:
                member: str = stack.pop()
                active.remove(member)
                group.append(member)
                if member == node:
                    break
            result.append(sorted(group))

    for node in sorted(adjacency):
        if node not in indices:
            visit(node)
    return sorted(result, key=lambda group: (-len(group), group))


def main() -> None:
    parser: argparse.ArgumentParser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, default=Path("docs/migration"))
    args: argparse.Namespace = parser.parse_args()
    directory: Path = args.directory
    # Leitura do JSON produzido por map_python.py; contrato interno conhecido.
    graph: Graph = cast(Graph, json.loads((directory / "dependencies.json").read_text()))
    adjacency: dict[str, set[str]] = {name: set() for name in graph["nodes"]}
    for source, target in graph["edges"]:
        adjacency[source].add(target)
    cycles: list[list[str]] = [group for group in components(adjacency) if len(group) > 1]
    incoming: Counter[str] = Counter(target for targets in adjacency.values() for target in targets)
    loader: set[str] = {name for name in adjacency if name.startswith("tko.loader.")}
    outgoing: list[tuple[str, str]] = sorted((source, target) for source in loader for target in adjacency[source] if target not in loader)
    lines: list[str] = ["# Análise das dependências estáticas", "", "Gerado por `python tools/analyze_dependencies.py`. Origem → dependência. Ciclos são componentes fortemente conexos com mais de um módulo; não são necessariamente ciclos de execução.", "", f"{len(cycles)} componentes cíclicos; {sum(map(len, cycles))} módulos envolvidos.", "", "## Componentes cíclicos", ""]
    if not cycles:
        lines.append("Nenhum componente cíclico encontrado neste mapa.")
    for index, group in enumerate(cycles, 1):
        lines.extend([f"### Componente {index} — {len(group)} módulos", ""])
        lines.extend(f"- `{node}`" for node in group)
        lines.append("")
    lines.extend(["## Módulos mais importados", "", "| Módulo | Importadores |", "|---|---:|"])
    lines.extend(f"| `{node}` | {count} |" for node, count in incoming.most_common(15))
    lines.extend(["", "## Saídas do loader", "", "| Origem | Dependência |", "|---|---|"])
    lines.extend(f"| `{source}` | `{target}` |" for source, target in outgoing)
    lines.extend(["", "## Limitações", "", "O mapa inclui imports em ramos condicionais e dentro de funções. Resolução de imports não mede chamadas, inicialização efetiva, frequência nem estado compartilhado. Revisar cada fronteira antes de refatorar.", ""])
    (directory / "dependency-analysis.md").write_text("\n".join(lines))
    print(f"{len(cycles)} cyclic components; {len(outgoing)} loader boundary edges")


if __name__ == "__main__":
    main()

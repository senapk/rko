# TKO em Rust

Migração do TKO Python com preservação dos comportamentos observáveis e revisão das fronteiras entre módulos.

- [Guia de marcos e checkpoints](docs/migration/roadmap.md)
- [Primeiro fluxo Rust: TIO e comandos](docs/migration/m3-tio.md)
- [Plano](docs/migration/plan.md)
- [Progresso e próxima sessão](docs/migration/progress.md)
- [Linha de base dos testes](docs/migration/baseline.md)
- [Análise de ciclos e fronteiras](docs/migration/dependency-analysis.md)
- [Inventário por subsistema](docs/migration/inventory.md)
- [Inventário por arquivo](docs/migration/inventory.csv)
- [Arquitetura e dependências](docs/migration/architecture.md)
- [Contratos de carregamento](tests/compat/README.md)
- [Contrato TIO e comparação](tests/compat/tio-contract.md)
- [Contrato VPL/cases e exportação](tests/compat/vpl-contract.md)
- [Contrato TOML e inclusões](tests/compat/toml-contract.md)
- [Contrato CIO e Markdown](tests/compat/cio-markdown-contract.md)
- [Contrato de diretórios e descoberta](tests/compat/loader-contract.md)
- [Contrato inicial de execução](tests/compat/executor-contract.md)
- [Contrato inicial do SolverBuilder](tests/compat/solver-contract.md)
- [Contrato inicial do relatório de execução](tests/compat/run-report-contract.md)
- [Escopo da CLI terminal](docs/migration/cli-scope.md)
- [Contrato inicial de repositório local](tests/compat/repository-contract.md)

Código, documentação, ferramentas, fixtures e evidências deste projeto ficam neste diretório. O clone Python é a referência; não é destino da implementação.

## TUI de navegação

Execute `rko play` ou `rko open` dentro de um repositório TKO.

| Atalho | Ação |
| --- | --- |
| `g`, `l`, `p` | Abrir ou selecionar Graph, Log ou Preview |
| `x` | Fechar a aba visível |
| `P` / `Ctrl+P` | Abrir a paleta de comandos |
| `[` / `]` | Recolher ou expandir todas as quests |
| `Tab` / `Shift+Tab` | Percorrer o foco nos dois sentidos |
| `↑` / `↓` | Navegar na árvore ou rolar a aba em foco |
| `/` | Buscar na árvore |
| `q` | Sair |

Ao voltar o foco para a árvore, a última aba continua visível. Fechar todas as abas expande a árvore. Na aba Graph, clique nos controles para alternar entre diário e matriz ou entre execução e tempo. Os modos são preservados ao trocar de aba.

## Executar o primeiro fluxo Rust

```sh
cargo run --locked --offline --bin rko -- parse-tio tests/compat/fixtures/tio/basic.tio
cargo test --locked --offline
```

A CLI atual valida parsing TIO, importação/exportação VPL/cases, TOML com inclusões, CIO/Markdown, diretórios, descoberta, subprocessos e o primeiro fluxo de execução (`parse-source`, `discover`, `run-command` e `run`). Histórico, apresentação textual e demais comandos públicos ainda estão em migração. O binário Rust executa sem Python; a comparação com a referência utiliza as ferramentas de compatibilidade.

### Ativação de tarefas na TUI

Na árvore, `Enter` expande ou recolhe uma quest. Em uma tarefa externa ainda ausente, baixa a atividade e continua a abertura. Para tarefas avaliáveis sem solução no idioma configurado, cria `src/<idioma>/draft.<ext>` sem sobrescrever arquivos. Com uma solução disponível, abre o Tester e executa os casos. No Tester, use as setas para selecionar um caso, `r` para repetir e `Esc` para voltar.

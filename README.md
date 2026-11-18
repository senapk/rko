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

## Executar o primeiro fluxo Rust

```sh
cargo run --locked --offline --bin tko -- parse-tio tests/compat/fixtures/tio/basic.tio
cargo test --locked --offline
```

A CLI atual valida parsing TIO, importação/exportação VPL/cases, TOML com inclusões, CIO/Markdown, diretórios, descoberta, subprocessos e o primeiro fluxo de execução (`parse-source`, `discover`, `run-command` e `run`). Histórico, apresentação textual e demais comandos públicos ainda estão em migração. O binário Rust executa sem Python; a comparação com a referência utiliza as ferramentas de compatibilidade.

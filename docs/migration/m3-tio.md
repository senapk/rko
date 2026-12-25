# M3 — Primeira entrega vertical Rust

Concluído em 2026-11-17. Referência e contrato em tests/compat/tio-contract.md; decisão em docs/decisions/0002-tio-rust-model.md.

## Entrega

| Arquivo | Responsabilidade |
|---|---|
| Cargo.toml / Cargo.lock | Crate único e dependências fixadas |
| src/case.rs | Dados do caso, com inteiro amplo opcional e origem |
| src/parser/tio.rs | Parsing puro, fallback legado e percentual |
| src/parser/decimal_digits.rs | Tabela Unicode gerada, sem dependência de Python em runtime |
| src/bin/tko.rs | CLI, leitura de arquivos e adaptação JSON |
| tests/tio_compat.rs | Comparação do corpus e comportamento da CLI |
| tools/generate_decimal_digits.py | Regeneração da tabela a partir da referência Unicode |
| tools/probe_tio_compat.py | 183 sondas diferenciais determinísticas |

## Executar

Da raiz do projeto:

```sh
cargo run --locked --offline --bin tko -- debug parse-tio tests/compat/fixtures/tio/basic.tio
cargo run --locked --offline --bin tko -- debug parse-tio tests/compat/fixtures/tio/grade-large.tio --source exemplo.tio

cargo run --locked --offline --bin tko -- debug compat-tio tests/compat/fixtures/tio/manifest.json > /tmp/tio-rust.json
reference/tko-python/.venv/bin/python tools/tio_compat.py compare tests/compat/tio.expected.json /tmp/tio-rust.json

cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
pyright --project tests/compat/pyrightconfig.json

cargo build --locked --offline --bin tko
reference/tko-python/.venv/bin/python tools/probe_tio_compat.py
```

--offline pressupõe os pacotes em cache. O binário resultante é target/debug/tko e roda sem Python. A captura do oráculo e as sondas usam o Python local; o comparador JSON isolado usa apenas a biblioteca padrão.

`debug parse-tio` recebe um arquivo e retorna uma lista JSON de casos. `--source` substitui somente a origem lógica. `debug compat-tio` recebe o manifesto e retorna o envelope de cenários. Erros de uso, arquivo ou manifesto retornam 1 e diagnóstico em stderr, sem JSON parcial em stdout. Texto inválido para TIO pode ser válido como entrada da ferramenta e retornar uma lista vazia.

A CLI usa os dados de todos os documentos do manifesto, sem ler tio.expected.json. O oráculo só é lido pela validação, evitando comparação com uma saída previamente copiada.

## Validação e evidências

| Verificação | Resultado | Evidência em docs/migration/evidence |
|---|---|---|
| Corpus Python × Rust | 31 cenários, 31 casos, sem diferenças | tio-rust.actual.json e tio-python-rust-compare.txt |
| cargo test | 1 teste unitário e 5 de integração aprovados; teste de corpus percorre 31 cenários | rust-tio-tests.txt |
| Sondas adicionais | 183 documentos equivalentes | tio-probes.txt |
| cargo fmt --check | Aprovado, saída vazia | rust-fmt.txt |
| Clippy com -D warnings | Aprovado | rust-clippy.txt |
| Pyright estrito | Sem erros/avisos, incluindo novas ferramentas e testes Python | tio-typecheck.txt |

As sondas cruzam rótulos, percentuais, indentação e finais de linha; incluem limites de 4.300/4.301 dígitos e variações dos marcadores. São verificações adicionais reproduzíveis, sem alegar equivalência para todo texto possível. Em caso de divergência futura, a ferramenta preserva corpus e saídas em evidence/tio-probe-failure.

Para regenerar a tabela de dígitos, executar a ferramenta com reference/tko-python/.venv/bin/python e depois cargo fmt. Usar outro Python pode mudar a versão Unicode e exige revisar o contrato, não apenas substituir o arquivo.

## Próximo marco

M4 começa com VPL/cases: capturar contratos e fixtures antes de implementar. Depois TOML, CIO/Markdown, leitura compatível com Decoder, diretórios e descoberta. TIO puro está validado; carregamento integrado e CLI pública continuam pendentes.

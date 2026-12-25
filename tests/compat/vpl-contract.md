# Contrato VPL/cases — M4, primeira entrega

Referência: TKO 12.6.0, commit `66b1b77827146e0ab2091c75cad87b9f0061594d`. APIs: VplParser.parse_vpl, CaseData.finish/unwrap e VplParser.to_vpl, chamado sobre cada caso retornado pelo parser.

## Escopo e protocolo

34 documentos UTF-8 em fixtures/vpl, incluindo vazios, inválidos, múltiplos casos e erros de percentual. O resultado soma 23 casos. O manifesto fixa a ordem; a captura lê bytes sem normalizar CRLF ou Unicode. Decoder, despacho por extensão, descoberta e outros formatos não fazem parte desta entrega.

O envelope mantém schema_version=1 e scenarios, como no TIO. Cada caso contém name, input, expected, grade, source e **vpl**, a exportação literal de seu CaseData. source é atribuído pelo adaptador como fixtures/vpl/<arquivo>; parse_vpl Python não recebe origem. stdout/stderr são capturados; erro contém type e message. Erro invalida a operação inteira, com cases vazio, mesmo se já havia casos válidos no documento.

## Comportamentos preservados

| Aspecto | Regra observada |
|---|---|
| Capitalização | case/Case, input/Input e output/Output; palavras inteiramente maiúsculas não são aceitas |
| Início de caso | O primeiro cabeçalho não exige início de linha; pode aparecer após texto na mesma linha |
| Próxima fronteira | Início de linha, espaços e case/Case= encerram saída anterior, mesmo se o próximo caso estiver incompleto |
| Input sem output | A busca pode atravessar o próximo cabeçalho até encontrar output; não há validação estrutural adicional |
| Entrada | CaseData.finish garante newline final, inclusive em texto vazio; não remove aspas |
| Saída | Remove todos os newlines finais, retira um par externo de aspas quando presente e garante newline final |
| Uma única aspa | É tratada como início e fim; resulta em uma quebra de linha |
| Texto e espaços | Mantém espaços finais do nome e dos dados e preserva Unicode decomposto |
| CRLF direto | O cenário contratado não produz caso; Decoder é uma fronteira posterior |
| Grade reduction | Pode ocorrer na mesma linha da saída ou em outra linha; usa o último trecho reconhecível devido à captura gulosa |
| Grade presente | Corta a saída no começo do trecho capturado e descarta texto posterior ao percentual reconhecido |
| Inteiros | Preserva sintaxe decimal Python, Unicode, underscores, negativos e inteiro além de 64 bits |
| Grade inválida | ValueError, diferente de TIO, que mantém o rótulo e retorna grade=null |
| Limite de dígitos | O limite decimal padrão da referência gera ValueError específico, reproduzido no cenário de 4.301 dígitos |
| Mensagem de erro | Preserva representação de aspas/controles e truncamento da representação do literal em 200 caracteres nos cenários contratados |
| Exportação | Emite case=, input=, output entre aspas literais e grade reduction quando presente; não escapa texto |

Não supor que exportar e reler seja identidade para todo caso: a referência possui normalizações e regras de regex que podem perder informação. Esta entrega compara importação e exportação à referência, sem substituir esse contrato por um roundtrip idealizado.

## Implementação

src/parser/vpl.rs contém leitura e exportação puras. O regex Rust não suporta o lookahead usado pelo Python; a implementação localiza o cabeçalho, encontra a próxima fronteira com posição no texto completo e mantém a fronteira disponível para o próximo caso. Isso evita tratar case= no meio da linha de saída como novo caso.

Conversão decimal foi extraída do TIO para src/parser/integer.rs e compartilhada. O erro de conversão distingue literal inválido e excesso de dígitos; TIO transforma ambos em grade ausente, enquanto VPL propaga erro estruturado. Case não recebeu estado de execução nem regras de apresentação.

A fronteira CLI adapta erros VPL para ValueError no protocolo de comparação. A CLI temporária retorna código 1 e mensagem em stderr quando `debug parse-vpl` falha, sem JSON parcial. `debug compat-vpl` representa o erro de cada cenário no JSON e continua o corpus.

## Comandos

```sh
reference/tko-python/.venv/bin/python tools/vpl_compat.py /tmp/vpl-python.json
cargo run --locked --offline --bin rko -- debug compat-vpl tests/compat/fixtures/vpl/manifest.json > /tmp/vpl-rust.json
reference/tko-python/.venv/bin/python tools/tio_compat.py compare /tmp/vpl-python.json /tmp/vpl-rust.json
cargo run --locked --offline --bin rko -- debug parse-vpl tests/compat/fixtures/vpl/basic.cases

cargo test --locked --offline
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
reference/tko-python/.venv/bin/python -m pytest -q -p no:cacheprovider tests/compat
pyright --project tests/compat/pyrightconfig.json
```

A ferramenta tio_compat.py compare é independente de formato e compara os envelopes VPL sem normalizações adicionais. O oráculo revisado é vpl.expected.json, com hashes de fixtures, manifesto, VplParser e CaseData em vpl.expected.provenance.json. Não atualizar o oráculo para encobrir uma divergência Rust.

## Evidências

Em docs/migration/evidence:

- vpl-rust.actual.json e vpl-compare.txt: 34 cenários equivalentes, incluindo exportações e erros.
- m4-vpl-rust-tests.txt: nove testes Rust aprovados (um unitário compartilhado, cinco de integração TIO e três VPL); os testes de corpus percorrem 31 cenários TIO e 34 VPL.
- m4-vpl-python-tests.txt: 11 testes aprovados, incluindo recaptura e proveniência VPL.
- m4-vpl-clippy.txt, m4-vpl-fmt.txt e m4-vpl-types.txt: Clippy, formatação e tipagem estrita aprovados.

Validação no Linux/Python 3.12 disponíveis. O corpus não prova equivalência para toda string possível; a representação de caracteres não imprimíveis depende das categorias Unicode do regex Rust e deve ser revista se aparecer diferença em versões Unicode. Não houve mudança intencional de comportamento nem dúvida pendente para a próxima entrega.

## Continuidade

Esta entrega conclui VPL/cases puro com exportação de casos carregados. **M4 continua em andamento.** Próximo incremento: contrato TOML, incluindo load, ciclos, diagnósticos e formato de exportação, antes da implementação.

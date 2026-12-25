# Contrato TOML — M4

Referência: TKO 12.6.0, commit `66b1b77827146e0ab2091c75cad87b9f0061594d`. APIs contratadas: TomlParser.extract_toml_units, data_to_toml_test e create_empty_toml. A migração Rust adota UTF-8 estrito para arquivos; o fallback Latin-1 do Decoder Python não faz parte do novo contrato.

## Escopo entregue

46 cenários, 40 casos retornados e dois cenários com exceção, além de avisos e documentos ignorados. O corpus está em fixtures/toml; inclusões ficam em includes/. Os dois arquivos históricos `load-latin1.toml` e `load-nfc.toml` permanecem fora do manifesto porque exercitam comportamentos específicos do Decoder Python. O oráculo é toml.expected.json e seus hashes ficam em toml.expected.provenance.json.

A entrada principal é conteúdo UTF-8 sem Decoder. A referência recebe sua origem absoluta; inclusões usam Decoder original. O marcador {ROOT} é substituído pela pasta do corpus em load absoluto, e essa pasta é substituída de volta por {ROOT} nas mensagens de erro. Nenhum conteúdo comum recebe essa normalização fora da ferramenta de corpus.

## Regras preservadas

| Aspecto | Comportamento observado |
|---|---|
| Sintaxe TOML inválida | Retorna lista vazia sem diagnóstico |
| tests ausente ou não lista | Retorna somente casos eventualmente incluídos |
| Item que não é tabela | ValueError com índice iniciado em 1; sem casos parciais |
| input/output ausente | Emite aviso com índice e representação Python da tabela; ignora o item |
| Aviso seguido de erro | O aviso permanece, mas os casos da operação não são retornados |
| Entrada e saída | Convertidas com str do Python; acrescenta newline se não vazias e sem newline final |
| Texto vazio | Permanece vazio na leitura, mas a exportação inclui newline no bloco multiline |
| Label | Não é convertido obrigatoriamente para string; tipo preservado nesta fronteira |
| Valores | Strings, booleanos, inteiros amplos, floats, listas, tabelas e datas conforme o corpus |
| load | Processado antes dos casos locais; somente load string é interpretado |
| Caminho relativo | Resolvido em relação ao arquivo que contém load |
| Caminho absoluto | Usado como origem da inclusão |
| Ciclo | Conjunto visited por operação; arquivos já visitados não acrescentam casos |
| Leitura de ciclo | Decoder lê a inclusão antes da verificação de visited no parser recursivo |
| Inclusão inválida | Não acrescenta casos; os locais ainda são processados |
| Inclusão ausente | Propaga FileNotFoundError e interrompe a operação |
| Leitura Rust nas inclusões | UTF-8 estrito; bytes inválidos geram erro; não há fallback Latin-1, normalização NFC, conversão de newline ou newline automático |
| Exportação | Label truthy usa repr Python; input/output usam aspas simples triplas, sem escape corretivo |
| Template vazio | Preservado literalmente, distinto da exportação de um caso com strings vazias |

Rótulos com aspas ou dados contendo aspas triplas podem gerar exportação inadequada para releitura; a referência não faz escaping completo. Esta entrega preserva o texto exportado e não altera o formato em silêncio.

## Protocolo da comparação

Envelope com schema_version=1, empty_template e scenarios. Cada cenário contém id, cases, stdout, stderr e error. Casos contêm name (tipo preservado), input, expected e toml (exportação). A origem não faz parte de UnitData Python e não é acrescentada aos casos deste protocolo.

Datas em rótulos são representadas no JSON como {"$python_type":"date|time|datetime","iso":"..."}; floats não finitos em rótulos usam {"$python_float":"nan|inf|-inf"}. São codificações explícitas de tipos sem representação nativa no JSON, não conversões do domínio para strings comuns. Inteiros amplos permanecem números JSON exatos. Entrada e saída já são strings convertidas pelo comportamento Python.

O idioma foi fixado em português e o console capturado em modo sem cor. Erro de leitura pode carregar caminho normalizado com {ROOT}. Arquivo ausente e item inválido têm tipo e mensagem contratados. Outros erros de sistema, configurações de idioma e plataformas ainda precisam de cenários próprios quando integrados à CLI pública.

## Arquitetura implementada

| Arquivo | Responsabilidade |
|---|---|
| src/parser/toml.rs | Documento, extração de casos, avisos estruturados e exportação |
| src/parser/toml_value.rs | Valores tipados que preservam label e conversões compatíveis com Python |
| src/parser/toml_numbers.rs | Proteção lexical de inteiros além de i64 e recuperação de seu valor |
| src/application/toml.rs | Coordenação de load, visited e erros, com leitor injetado |
| src/file_io.rs | Leitura estrita de arquivos UTF-8 |
| src/bin/toml_cli/mod.rs | Caminhos, leitura concreta, mensagens em português e adaptação JSON |
| tools/toml_compat.py | Captura da referência e proveniência |

A biblioteca toml usa i64 internamente, enquanto tomllib aceita inteiros maiores. A proteção lexical troca somente tokens inteiros válidos e amplos por sentinelas que não ocorrem no texto original; não altera strings/comentários. Após o parsing, recupera inteiros e chaves originais. Casos cobrem decimal, hexadecimal, binário, valor em coleção, chave numérica, número dentro de string e zero inicial inválido. Não normalizar todo número para float nem aceitar sintaxe inválida como efeito dessa adaptação.

Case dos parsers TIO/VPL permanece separado. Unit TOML conserva label não textual por meio de Value tipado; a futura integração com Loader deve resolver essa fronteira sem descartar informações. O parser não acessa console, idioma ou disco. O leitor de inclusões é injetado na coordenação para testes determinísticos.

## Executar

Da raiz do projeto:

```sh
reference/tko-python/.venv/bin/python tools/toml_compat.py /tmp/toml-python.json
cargo run --locked --offline --bin rko -- debug compat-toml tests/compat/fixtures/toml/manifest.json > /tmp/toml-rust.json
reference/tko-python/.venv/bin/python tools/tio_compat.py compare /tmp/toml-python.json /tmp/toml-rust.json
cargo run --locked --offline --bin rko -- debug parse-toml tests/compat/fixtures/toml/load-relative.toml

cargo test --locked --offline
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
reference/tko-python/.venv/bin/python -m pytest -q -p no:cacheprovider tests/compat
pyright --project tests/compat/pyrightconfig.json
```

`debug parse-toml` retorna um relatório JSON com casos, avisos e erro semântico; nesse comando de diagnóstico, um erro semântico consta no relatório, enquanto falhas para abrir a entrada/argumentos encerram o processo com código 1. Essa interface é temporária e não afirma equivalência de códigos de retorno com a CLI Python. `debug compat-toml` percorre o corpus e inclui os erros esperados por cenário.

## Validação

- 46 cenários equivalentes à referência, incluindo exportação de cada caso e template vazio; os dois cenários de codificação legada foram deliberadamente retirados do contrato Rust.
- 14 testes Rust aprovados; o corpus TOML é percorrido por um teste, além de testes de coordenação e regressões TIO/VPL.
- 12 testes Python aprovados, incluindo recaptura e proveniência.
- Clippy, formatação e Pyright estrito aprovados.

Evidências em docs/migration/evidence: toml-rust.actual.json, toml-compare.txt, m4-toml-rust-tests.txt, m4-toml-python-tests.txt, m4-toml-clippy.txt, m4-toml-fmt.txt e m4-toml-types.txt. toml-boundary-audit.txt preserva a descoberta das diferenças de codificação; elas foram convertidas em decisão de contrato, não mascaradas como equivalência.

## Limites e continuidade

Não se afirma equivalência para todo documento TOML ou representação numérica possível. Configuração dinâmica/limites extremos da conversão decimal do Python, todos os limites de floats, erros de permissões, caminhos com symlinks não existentes e plataformas diferentes ainda não estão cobertos. A aplicação deve escrever seus próprios arquivos como UTF-8; arquivos em Latin-1 passam a ser erro explícito. As versões de bibliotecas estão fixadas no Cargo.lock e foram usadas offline; uma atualização exige repetir o corpus.

As funções agregadoras load_and_expand_from_content/load_and_expand_from_path ainda não possuem comandos públicos equivalentes. A entrega valida sua base de extração e exportação por caso; o despacho integrado por extensão será validado com Loader no restante do M4, usando leitura UTF-8 estrita.

Próximo incremento: CIO/Markdown; depois integrar Decoder, diretórios, descoberta e despacho. M4 continua em andamento.

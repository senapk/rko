# Contrato CIO e Markdown — M4

Referência: TKO 12.6.0, commit `66b1b77827146e0ab2091c75cad87b9f0061594d`. APIs: `CioParser.parse_cio` e `Loader.parse_source` para arquivos Markdown.

## CIO

O corpus contém dez documentos. O parser primeiro seleciona apenas o conteúdo de cercas Markdown com regex equivalente a ```` ```.*?\n(.*?)``` ````. Texto fora de cercas é ignorado, inclusive cabeçalhos `#__case`. A cerca não exige linguagem específica; qualquer texto após os três backticks até a quebra inicial é aceito. Uma cerca sem fechamento não gera conteúdo.

Dentro do conteúdo selecionado, linhas que começam exatamente com `#__case` ou `#TEST_CASE` abrem um caso. Indentação ou tab antes do marcador não são aceitos. O nome é o restante da linha separado por espaço literal; tabs permanecem no nome quando o marcador é reconhecido.

Linhas seguintes ficam no bloco aberto até uma linha que começa com `$end`. Linhas começando com `$` formam a entrada sem o primeiro caractere; linhas vazias e comentários começando com `#` são removidos da saída, mas podem participar da entrada. O caso recebe sempre newline final, inclusive quando entrada ou saída ficaram vazias.

Se um caso não termina com `$end` antes do próximo cabeçalho, seu conteúdo é prefixado ao caso seguinte e `$end` é inserido no caso anterior. Isso é uma regra de compatibilidade peculiar e é preservado. O parser não deduplica e não calcula grade.

## Markdown via Loader

Para um arquivo `.md`, o Python executa, nessa ordem:

1. `TioParser.parse_tio` sobre o documento inteiro;
2. `CioParser.parse_cio` sobre o documento inteiro, portanto somente cercas;
3. extrai cercas que começam exatamente com ` ```toml\n `, concatena seu conteúdo e executa `TomlParser`.

O resultado mantém essa ordem. Cercas `toml extra` são ignoradas pela extração TOML. O extrator não restringe TIO ao Markdown cercado; um bloco TIO no texto comum é encontrado. TOML inválido é ignorado pelo parser. Casos CIO fora de cercas não aparecem.

Na implementação Rust, `parser::cio` é puro. `application::markdown` coordena TIO, CIO e TOML e injeta o leitor de inclusões. `file_io` é usado apenas quando o conteúdo TOML precisa resolver `load`. A CLI temporária expõe `debug compat-cio`, `debug compat-markdown` e `debug parse-markdown`; esses comandos não constituem ainda a CLI pública completa.

## Protocolo e validação

`tools/cio_compat.py` produz um envelope com `schema_version`, `cio` e `markdown`; cada cenário contém `id` e lista ordenada de casos. A origem é lógica e relativa (`fixtures/cio/...` ou `fixtures/markdown/...`). O resultado Rust de cada corpus é comparado diretamente às seções correspondentes do oráculo.

Validação M4:

- 10 cenários CIO e 6 Markdown capturados e equivalentes;
- texto fora de cercas, continuidade sem `$end`, `#TEST_CASE`, `$end extra`, cercas com linguagem e combinação TIO/CIO/TOML cobertos;
- os corpora TIO, VPL e TOML anteriores continuam sendo executados como regressão;
- nenhuma alteração funcional foi feita na referência Python.

Limites: a combinação com diretórios, descoberta, padrões `@.in @.sol` e despacho de extensões ainda não fecha M4. O Rust adota leitura UTF-8 estrita para arquivos; normalização de newline, NFC e fallback Latin-1 do Decoder Python foram deliberadamente excluídos do contrato.

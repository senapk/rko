# Arquitetura: levantamento inicial

O grafo completo, com origem → dependência, está em `dependencies.json`. O inventário registra símbolos públicos de topo, docstrings disponíveis e imports por arquivo. Isso não substitui a leitura das responsabilidades.

## Carregamento: arquivos revisados

| Arquivo em src/tko/loader | Responsabilidade observada | Acoplamentos relevantes |
|---|---|---|
| loader.py | Despachar formato e combinar testes no Markdown | Disco, Decoder, Console, tradução, run.Unit |
| test_discovery.py | Buscar fontes recursivamente, deduplicar pela entrada e reindexar | Loader e run.Unit |
| tio_parser.py | Interpretar marcadores atuais e legados, rótulo e peso | Regex e run.Unit |
| cio_parser.py | Extrair interação em blocos Markdown e concatenar casos | Regex e run.Unit |
| toml_parser.py | Interpretar e exportar TOML, resolver load e evitar revisitas | Disco, Decoder, Console e tradução |
| vpl_parser.py | Interpretar e exportar VPL/cases | Regex e CaseData |
| dir_parser.py | Ordenar e carregar pares de arquivos por padrão | Disco, Decoder, PatternLoader, logging e run.Unit |
| case_data.py | Normalizar quebras e aspas dos casos VPL | Sem integração externa |
| unit_data.py | Transportar rótulo, entrada e saída TOML | dataclass |
| __init__.py | Marcador do pacote | Sem lógica identificada |

```mermaid
flowchart TD
    Discovery["TestDiscovery"] --> Loader["Loader"]
    Loader --> Parsers["Parsers TIO / CIO / diretório"]
    Loader --> Toml["TomlParser"]
    Loader --> Vpl["VplParser"]
    Parsers --> Unit["run.Unit"]
    Loader --> Unit
    Toml --> IO["Disco / console / tradução"]
    Parsers --> IO
    Vpl --> Data["CaseData"]
```

## Fronteira candidata em Rust

Dados de caso devem representar rótulo, entrada, saída esperada, peso e origem sem depender de executor ou apresentação. Parsers de texto retornam dados e diagnósticos; leitura de arquivos, resolução de inclusões TOML e descoberta ficam na coordenação com integração de disco. A CLI decide como apresentar diagnósticos. Esse desenho é uma proposta, ainda sem implementação.

A descoberta atual descarta entradas vazias, deduplica por conteúdo de entrada (mesmo que as saídas sejam diferentes), e atribui índices consecutivos. Esses detalhes estão cobertos por testes de integração.

## Limites

Ainda faltam revisão dos demais subsistemas, detecção de ciclos, efeitos compartilhados e dependências dinâmicas. Não se afirma que o grafo de imports seja um grafo de chamadas.

## Revisão das fronteiras do loader — M1

- O antigo `Decoder.load` Python combinava UTF-8, fallback Latin-1, NFC, normalização de finais de linha e newline final. No Rust, a decisão 0004 substitui isso por leitura UTF-8 estrita; qualquer conversão de arquivos legados será uma etapa explícita de importação.
- `PatternLoader`: padrão padrão `@.in @.sol`; valida quantidade de nomes e curingas; pares incompletos são diagnosticados e omitidos. `DirParser` ordena os nomes antes de pareá-los.
- `Unit.__init__`: preserva entrada e saída recebidas, sem acrescentar newline; `set_expected` remove caracteres CR. Não substituir essas duas rotas por uma normalização única sem fixtures.
- TOML possui acesso indireto ao disco em `load`; os demais parsers de texto não precisam herdar essa integração.
- `TestDiscovery` inspeciona caminhos e deduplica por texto de entrada. Identidade do caso e política de deduplicação pertencem a etapas diferentes.

O modelo Rust representa dados do caso; resultado de execução e saída recebida ficam em `executor::CaseExecution`, fora de `Case`. A CLI apresenta diagnósticos estruturados; parsers puros não consultam idioma global. O `SolverBuilder` depende da configuração de linguagens e da fronteira de subprocessos, mas ainda não recebe um executor injetável.

## Avaliação após M5 inicial

- **Coesão:** parser, leitura de arquivos, carregamento, configuração, preparação de soluções e execução estão separados em módulos distintos.
- **Acoplamento baixo:** `Case` não conhece loader, processo, configuração ou apresentação; parsers de conteúdo também permanecem independentes do processo.
- **Acoplamento moderado:** `loader` é uma fachada que conhece todos os formatos; isso é aceitável como ponto de entrada, mas deve ser mantido fino. `application::markdown` e `application::toml` coordenam disco por callbacks/leitores.
- **Acoplamento resolvido nesta etapa:** `executor::CommandRunner` separa a porta de subprocesso da implementação real `SystemRunner`. `SolverBuilder::with_runner` aceita doubles nos testes, sem depender de `rustc`, `gcc`, `node` ou outras ferramentas instaladas.
- **Erros:** alguns limites ainda retornam `Box<dyn Error>` ou mensagens textuais. Antes da CLI pública, convém consolidar erros tipados para distinguir arquivo ausente, configuração inválida, compilação, execução e timeout.
- **CLI:** `src/bin/tko.rs` ainda mistura comandos temporários e adaptadores JSON dos corpora. Deve ser tratada como camada de validação, não como arquitetura definitiva.

## Ciclos encontrados

Ver `dependency-analysis.md` para componentes e fronteiras completas. Foram encontrados dois componentes cíclicos, com 12 módulos. O componente de i18n inclui um import local em Msg.t; a interface Textual inclui imports condicionais e tardios. São sinais de acoplamento para revisão, não prova de falha de inicialização. O loader não participa dos componentes cíclicos encontrados.

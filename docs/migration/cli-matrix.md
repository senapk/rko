# Matriz da CLI do RKO

Referência da interface implementada no binário `rko`. O texto e as opções de ajuda vêm do Clap em `src/bin/rko.rs`; a coluna de efeitos resume o comportamento dos handlers e serviços Rust. “Remoto” indica acesso a fonte Git/URL ou ao remoto Git do aluno.

## Regras gerais

- `rko --help` e `rko <comando> --help` mostram a sintaxe e as opções disponíveis.
- `rko --version` imprime a versão compilada do binário.
- `--json` e `--offline` (`-O`) são globais. `--offline` ignora a consulta de release e impede `git clone`/`pull` para atualizar fontes, usando o cache remoto existente se houver. Comandos que oferecem resposta estruturada imprimem JSON; nos demais, `--json` só garante erro operacional JSON quando o handler suporta esse caminho. `git sync` recusa `--json` por ser interativo. Erros de parsing do Clap continuam sendo mensagens de uso.
- Caminhos sem qualificação são relativos ao diretório atual. `tui` e `web` aceitam uma pasta opcional e, sem ela, procuram o repositório no diretório atual.
- A configuração global de preferências fica separada dos arquivos do repositório. `config reset settings`, `languages` e `cache` afetam alvos diferentes; consulte a confirmação/saída do comando antes de repetir a operação.
- Salvo indicação abaixo, um comando que consulta uma fonte remota pode precisar de rede. `--refresh` força atualização da fonte/cache quando disponível.

## Comandos de primeiro nível

| Comando | Sintaxe resumida | Resultado e efeitos |
|---|---|---|
| `init` | `rko init [FOLDER] [--profile URI]` | Cria configuração de repositório em `FOLDER` ou no diretório atual se omitido; com `--profile`, vincula e aplica o perfil publicado. Escreve no destino. |
| `tui` | `rko tui [FOLDER]` | Abre a árvore de atividades no terminal e inicia os serviços associados à sessão, incluindo auditoria contínua quando habilitada. |
| `web` | `rko web [FOLDER] [--output HTML] [--port PORT]` | Sem `--output`, inicia servidor HTTP local (porta padrão `8765`; `0` escolhe porta livre). Com `--output`, exporta a página para HTML em vez de abrir o servidor. |
| `run` | `rko run [TARGET...] [opções]` | Descobre/resolve testes e soluções, executa casos e apresenta o resultado. Pode compilar ou executar programas do aluno; ver opções abaixo. |
| `app` | `rko app <subcomando>` | Administra a instalação do RKO. `update` executa o instalador da release atual; `uninstall` remove apenas uma instalação gerenciada. Instalações via Cargo continuam sob controle do Cargo. |
| `repo` | `rko repo <subcomando>` | Consulta fontes e administra fontes, auditoria e perfil do repositório. |
| `task` | `rko task <subcomando>` | Exibe, baixa ou valida uma atividade. |
| `config` | `rko config <subcomando>` | Lê ou altera preferências globais. |
| `build` | `rko build <subcomando>` | Gera artefatos de atividade e sincroniza/baixa índices Markdown. |
| `tests` | `rko tests <subcomando>` | Lista, converte ou atualiza saídas esperadas de casos de teste. |
| `collect` | `rko collect <subcomando>` | Extrai dados de progresso/curso para terminal, JSON ou TSV. |
| `git` | `rko git <subcomando>` | Sincroniza repositório de aluno ou restaura cópias a partir do remoto. |
| `tool` | `rko tool <subcomando>` | Ferramentas de Markdown, diff, arquivos e auditoria. |
| `debug` | `rko debug <subcomando>` | Diagnóstico, migração legada e corpus de compatibilidade; não é parte do fluxo normal do aluno. |

## Execução e tarefas

| Comando | Opções | Efeito principal |
|---|---|---|
| `run TARGET...` | `--timeout SEC`, `-i/--index N`, `-l/--language LANG`, `-F/--filter`, `-e/--eval`, `-c/--compact`, `-w/--width N`, `--all`, `--none`, `--side`, `--down` | Timeout por caso; índice de teste começando em zero; extensão/linguagem para descoberta; filtro de arquivos marcados; saída resumida de avaliação; resumo compacto; largura do diff; mostrar todos os diffs com falha ou nenhum; layout lado a lado ou vertical. `--all` e `--none` conflitam; `--side` e `--down` conflitam. Preferências globais podem fornecer timeout e layout padrão. |
| `task show [PATH]` | `-w/--width N` (100), `--height N` (12), `--graph-only`, `--reference SOURCE@TASK` | Mostra resumo/casos e gráfico opcional. `--reference` escolhe o histórico para o gráfico. |
| `task down PATTERN [DESTINATION]` | `--refresh` | Baixa/materializa a atividade indicada como `source@element`; pode atualizar a fonte. |
| `task check [TARGET...]` | — | Verifica estrutura e arquivos das atividades informadas; sem alvos, usa a descoberta suportada pelo handler. |
| `repo source run LABEL SOLUTION` | `--element ELEMENT`, `--timeout SEC` (0, sem limite), `--refresh` | Resolve casos da fonte e executa a solução; o filtro de elemento pode selecionar uma atividade específica. |

No autoload de `run`, uma única pasta fornece casos apenas dos arquivos de teste no nível superior. O solver é procurado nesta ordem: pasta informada, `<pasta>/<linguagem>` e `<pasta>/src/<linguagem>`. Arquivos em caminhos iniciados por `_` são ignorados; C também admite headers `.h`, e C++ admite `.h`/`.hpp`. Fontes explícitas seguem a ordem de formato `.toml`, `.tio`, `.vpl`, `.cases`, `.md`. O RKO também aceita caminhos `.in`/`.sol` e múltiplas pastas explicitamente, expandindo os casos; esse suporte é uma extensão em relação ao resolvedor legado Python.

## Fontes, repositório e auditoria

| Comando | Sintaxe | Efeito principal |
|---|---|---|
| `repo source list` | — | Lista fontes configuradas e URI/caminho local. |
| `repo source add LABEL URI` | `--authoring` | Adiciona fonte local ou índice GitHub; aceita os aliases `@fup`, `@ed` e `@poo`. A opção `--authoring` seleciona uma fonte local como fonte de autoria. Altera a configuração do repositório. |
| `repo source set LABEL` | `--uri URI`, `--authoring` | Atualiza URI ou alias (`@fup`, `@ed`, `@poo`) e/ou marca a fonte de autoria. |
| `repo source remove LABEL` | — | Remove fonte da configuração. |
| `repo source elements LABEL` / `repo source cases LABEL` | `--refresh` | Lista atividades ou casos de uma fonte; pode consultar/atualizar cache remoto. |
| `repo source select LABEL [QUERY]` | `--interactive` | Busca atividade por consulta ou abre seleção interativa. |
| `repo source download LABEL [ELEMENT] [DESTINATION]` | `--refresh` | Copia/baixa uma atividade da fonte para o destino. |
| `repo list` | `-a/--all`, `--downloaded`, `-q/--quest`, `--refresh` | Lista atividades das fontes; os filtros mostram todas, apenas baixadas ou quests, conforme opção. Pode atualizar fontes remotas. |
| `repo audit on` | `--interval SEC` (mínimo 1; padrão 20) | Habilita auditoria contínua e grava configuração. O watcher é iniciado pela TUI/Web enquanto a interface está aberta. |
| `repo audit off` / `status` | — | Desabilita captura contínua ou mostra configuração atual. Não apaga histórico já capturado. |
| `repo profile link URI` | — | Vincula perfil publicado pelo professor e aplica configuração permitida. Pode acessar rede e grava vínculo/configuração local. |
| `repo profile status` / `update` / `unlink` | — | Mostra vínculo; força atualização; ou remove vínculo preservando configuração local atual. `update` pode acessar rede. |

## Construção, testes e relatórios

| Comando | Sintaxe resumida | Efeito principal |
|---|---|---|
| `build task [TARGET...]` | `-c/--check`, `-b/--brief`, `-m/--moodle`, `-e/--erase` | Gera starter e artefatos derivados de atividades. `--check` só reconstrói quando fontes são mais novas; `--moodle` gera HTML/testes de publicação; `--erase` remove esses artefatos após gerar. Escreve arquivos derivados na atividade. |
| `build download INDEX [PATH...]` | `--replace` | Baixa/materializa as atividades listadas no índice Markdown. `--replace` permite substituir destino existente conforme o fluxo de download. |
| `build index INDEX --from SOURCE...` | `-y/--yes`, `--no-align`, `--save`, `--load` | Sincroniza índice Markdown com fontes locais. `--yes` aceita remover entradas locais sem README; `--no-align` desliga alinhamento; `--save` copia títulos do índice para READMEs; `--load` lê títulos dos READMEs para o índice. `--save` e `--load` conflitam. |
| `tests list TARGET...` | — | Lista casos sem executar solver. |
| `tests convert ORIGIN...` | `-o/--output PATH`, `--read-pattern STR`, `--write-pattern STR`, `-u/--unlabel`, `-n/--number`, `-s/--sort` | Converte formatos de casos suportados. Os padrões padrão são `@.in @.sol`; opções de saída determinam destino, rótulos, numeração e ordenação. Pode escrever o arquivo de saída. |
| `tests update-outputs TEST_FILE --lang LANG --solver PATH` | `--write`, `--timeout SEC` | Executa solver para casos TOML e mostra resultados. Só atualiza saídas esperadas com `--write`; timeout zero desliga o limite. |
| `collect repo` | `--resume`, `--history`, `--log`, `--game`, `--daily`, `--width N` (100), `--height N` (10) | Coleta seções solicitadas do repositório atual: progresso, histórico, log, estrutura ou gráfico diário. `--json` fornece estrutura JSON. |
| `collect tasks PATH... --csv OUT` | — | Exporta uma linha por atividade/aluno para arquivo separado por tabulação (TSV), apesar do nome da opção `--csv`. Repositórios inválidos são reportados como ignorados sem interromper os demais. |
| `collect skills` | — | Resume XP obtido, alvo e disponível agrupado por habilidade. |

## Git e configuração

| Comando | Sintaxe | Efeito principal |
|---|---|---|
| `git sync` | — | Fluxo interativo que verifica estado, oferece salvar alterações, busca atualizações, guia merge/conflitos e tenta enviar commits. Não aceita `--json`. |
| `git reset-to-remote PATH...` | `-t/--threads N` (10) | Apaga mudanças locais e arquivos não rastreados/ignorados e restaura as pastas a partir do remoto. É destrutivo; confirma a pasta remota antes de executar. |
| `config show` | — | Mostra preferências globais. |
| `config set` | `--side`, `--down`, `--editor NAME`, `--images 0|1`, `--timeout SEC` | Atualiza layout, editor, imagens e timeout global. `--side` conflita com `--down`; timeout precisa ser pelo menos 1 segundo. |
| `config reset settings|languages|cache` | — | Limpa a categoria global indicada. Afeta dados globais do usuário (settings, configurações de linguagens ou cache). |

## Ferramentas

| Comando | Sintaxe resumida | Efeito principal |
|---|---|---|
| `tool mdpp [TARGET...]` | `--clean`; alvo padrão `README.md` | Atualiza/remova seções geradas por diretivas `mdpp` nos Markdown indicados. Escreve os documentos de entrada. |
| `tool newest [TARGET...]` | — | Imprime o arquivo mais recentemente modificado entre alvos. |
| `tool diff A B` | `--input-type text|file` (text), `--side`, `--down` | Compara strings ou conteúdo de arquivos e imprime diff; layout padrão vertical. |
| `tool rebase SOURCE` | `-o/--output PATH`, `--base STR`, `--preserve-assets` | Reescreve links Markdown para novo local. Fonte pode ser caminho local, `@alias` ou URL GitHub blob/raw; grava no output. URL GitHub requer rede. |
| `tool filter TARGET` | `-o/--output PATH`, `--update`, `--recursive`, `--force`, `--cheat` | Extrai/filtra código marcado ou gera cópia filtrada recursiva; combinação de opções controla destino e atualização. Pode escrever arquivos de saída. |
| `tool unpack SOURCE` | `-o/--output DIR` | Extrai versões de arquivo de um histórico audit JSONL. Sem destino, cria pasta temporária e imprime seu caminho. |
| `tool timeline [TARGET...]` | — | Navega interativamente entre versões consecutivas e diffs. Sem alvos usa `.tko/history` e `.tko/audit` do repositório atual; aceita arquivo JSONL/pasta para limitar a busca. |
| `tool html INPUT OUTPUT` | `--title STR`, `--mode indexed|self-contained` (indexed) | Converte Markdown em HTML. `indexed` mantém assets relativos; `self-contained` os embute no documento. Fórmulas usam MathJax via CDN. |

## Diagnóstico e compatibilidade

Estes comandos são voltados a desenvolvimento, diagnóstico e migração. As formas `compat-*` leem manifestos de fixtures e imprimem relatórios JSON.

| Comando | Efeito |
|---|---|
| `debug audit capture SOURCE@TASK FILE...` | Captura pontualmente arquivos da atividade para diagnóstico e acrescenta evento ao histórico. |
| `debug history migrate SOURCE@TASK [--dry-run]` | Migra `run.json`, `track.jsonl` ou `track.csv` legado da atividade para `events.jsonl`; preserva as fontes legadas, pula registros já importados e mantém os pares `arquivo:timestamp` de `track.csv` em `file_stamps`. `--dry-run` informa a ação sem gravar. |
| `debug history migrate-legacy [--dry-run]` | Migra arquivos legados de histórico/log do repositório atual. |
| `debug run-command TIMEOUT COMMAND...` | Executa processo com stdin da entrada padrão e imprime resultado capturado em JSON. |
| `debug parse-tio FILE [--source PATH]`, `parse-vpl FILE`, `parse-toml FILE`, `parse-markdown FILE`, `parse-source FILE`, `discover PATH` | Lê um arquivo ou descobre casos e imprime representação normalizada/diagnóstico JSON. `--source` define caminho-fonte associado ao TIO. |
| `debug compat-tio MANIFEST`, `compat-vpl MANIFEST`, `compat-toml MANIFEST`, `compat-cio MANIFEST`, `compat-markdown MANIFEST` | Roda corpus de compatibilidade descrito no manifesto e imprime relatório JSON. |

## Limitações e trabalho de paridade

- O checklist de migração ainda marca comparação final de resolução de alvos de `run` com o seletor Python e testes em terminal interativo/redirecionado como pendentes.
- A matriz descreve opções existentes; não afirma equivalência integral para todo formato histórico, configuração ou estado de repositório que o Python aceitava.
- `git reset-to-remote` é destrutivo por definição. `build`, `tool mdpp`, `tool filter`, `tool html`, `tests convert/update-outputs` e migrações podem escrever arquivos; confira os alvos antes de executar.
- Consulte `rko <comando> --help` para a descrição gerada pelo próprio binário quando uma opção tiver dependência de versão.

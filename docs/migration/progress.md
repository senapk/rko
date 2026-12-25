# Progresso

## Checkpoint — catálogo e renderer de `repo list`

- `src/catalog.rs` representa quests e tarefas do índice e compartilha a formatação `StyledText` entre listagem e futuros clientes.
- `repo list` deixa de percorrer arquivos avulsos. `--quest` inclui cabeçalhos e `--downloaded` filtra atividades materializadas.
- Comparação em um índice temporário com a CLI Python confirmou texto e alinhamento de `--quest` para os exemplos básicos.
- Testes em `tests/catalog.rs` cobrem ordem, cores, filtros e progresso fornecido ao renderer.
- Pendências incluem fórmulas de XP por fonte, restrições de idioma, leitura de tempo e autoavaliação no formato completo do Python, além de comparação ANSI automatizada. `--all` ainda não altera o filtro da listagem.

Atualizado em 2026-11-17.

Guia de execução: [roadmap.md](roadmap.md). Marco atual: **M5 — execução de soluções**, com o primeiro fluxo terminal integrado. A GUI Textual foi retirada do escopo desta conversão; a próxima frente será a CLI terminal de repositórios, fontes, listagem, download e `fzf`. M4 permanece validado; M1 concluído com limitações registradas em [baseline.md](baseline.md).

| Entrega | Estado | Evidência / pendência |
|---|---|---|
| Fixar referência Python | Concluído | Versão, commit e caminho em plan.md |
| Inventário estático | Concluído | 286 módulos, 27.466 linhas e 1.058 arestas; CSV, JSON e gerador |
| Revisão das responsabilidades | Parcial | 10 arquivos do loader revisados em architecture.md |
| Diagnóstico dos testes | Concluído com limitações | 890 testes classificados: 888 passaram, 1 falha ambiental e 1 timeout; baseline.md |
| Testes focados em carregamento | Validado no Python | 5 passaram em cópia gravável; não valida Rust |
| Contratos diferenciais TIO | Validado no Rust | 31 cenários e 31 casos equivalentes, mais 183 sondas; m3-tio.md |
| Implementação Rust | Carregamento completo validado | 31 TIO, 34 VPL, 46 TOML, 10 CIO, 6 Markdown, testes de UTF-8, diretório e descoberta aprovados |
| Executor de subprocessos | Núcleo inicial validado | stdin/stdout/stderr, código de saída, diretório, timeout e comando ausente; avaliação de casos ainda pendente |
| Configuração de linguagens | Camada inicial validada | Defaults e sobrescrita por `programming-languages.toml`; integração com `SolverBuilder` ainda pendente |
| SolverBuilder | Preparação inicial validada | Placeholders, cache `.build`, build e comando de execução; orquestração completa ainda pendente |
| Fluxo integrado de execução | Primeiro vertical slice validado | `SolverBuilder` → casos → `RunReport`, com abortamento opcional e percentual |
| Repositório local | Configuração, cache e resolução iniciais validados | `.tko`, perfil padrão, fontes TOML, autoria, cache Git por sistema, resolução de índice e UTF-8 estrito; CLI/download ainda pendentes |

## Evidências

- `evidence/python-tests.txt`: execução geral com o Python do .venv original, pytest -q, cache e bytecode desabilitados; interrompida com Ctrl+C após deixar de apresentar progresso além de 88%. Não representa uma execução completa.
- `evidence/python-first-failure.txt`: reprodução com --maxfail=1. A primeira falha é OSError, filesystem somente leitura: Compare.load_and_save tenta gravar compare/out1.rec dentro do clone. Não classificar como bug funcional do TKO.
- `evidence/python-loader-tests.txt`: loader + 05_loading no clone: 1 passou, 4 falharam por tentativa de gravar arquivos .rec no clone somente leitura.
- `evidence/python-loader-writable.txt`: os mesmos diretórios copiados para /tmp/tko-migration-baseline/tests; 5 passaram em 0,23 s, usando o Python e imports da referência. Essa cópia é temporária e reproduzível com cp -R dos dois diretórios; o resultado durável fica aqui.
- `evidence/map-typecheck.txt`: pyright tools/map_python.py, zero erros e avisos.

## Próxima entrega

1. Revisar a configuração mínima de execução e o contrato de subprocessos.
2. Implementar o primeiro fluxo de execução de solução, começando por Python.
3. Manter os corpora de carregamento como regressão durante M5.

## Checkpoint 2026-11-17 — M6 iniciado: configuração e fontes

- `RepositoryConfig` agora representa `version`, perfil, fonte de autoria e mapa de fontes em TOML tipado.
- `Repository::init` cria uma configuração padrão com a fonte local editável `labs → README.md`.
- A leitura usa UTF-8 estrito; a gravação usa arquivo temporário seguido de renomeação, evitando configuração parcialmente escrita.
- Foram adicionadas operações de terminal reutilizáveis para inserir/remover fontes e trocar a fonte de autoria, rejeitando autoria remota ou não editável.
- `Source` distingue fontes locais e Git e preserva URI e permissões para a próxima etapa de resolução/cache.
- Testes em `tests/repository.rs` cobrem round-trip TOML, restrições de autoria e bytes inválidos.
- Validação: `cargo fmt`, `cargo test --locked --offline` (todos aprovados) e `cargo clippy --locked --offline --all-targets -- -D warnings` (aprovado).
- Limite atual: ainda não há CLI pública para `source`, resolução de GitHub, cache/clone ou download dos elementos.
- Próxima ação: implementar resolução/materialização de fontes remotas com uma porta de Git/cache testável, antes de expor os comandos de listagem e download.

## Checkpoint 2026-11-17 — M6: cache e resolução de fontes remotas

- Criado `src/remote.rs` com `GitClient`, implementação `SystemGit`, `GitCache` e `SourceResolver`.
- O cache usa chaves determinísticas, diretórios separados por repositório/branch, marca de atualização e clonagem rasa pelo executável `git`.
- A porta `GitClient` permite testar resolução e cache sem rede ou ferramenta externa.
- Fontes GitHub no formato `.../blob/<branch>/<arquivo>` são convertidas para repositório, branch e índice local; fontes locais continuam resolvidas diretamente no workspace.
- Testes em `tests/remote.rs` cobrem materialização remota com cliente falso e resolução local sem Git.
- Validação: `cargo fmt`, `cargo test --locked --offline` (todos aprovados) e `cargo clippy --locked --offline --all-targets -- -D warnings` (aprovado).
- Limite atual: atualização expirada, locks entre processos, autenticação Git, cópia de snapshot para a pasta de trabalho e comandos CLI de listagem/download ainda precisam ser contratados.
- Próxima ação: expor `repository source list/add/remove` e o download de índice por uma camada de serviço terminal, mantendo `GitClient` injetável.

## Checkpoint 2026-11-17 — M6: comandos terminais de fontes

- A CLI agora expõe `source list`, `source add`, `source remove` e `source download`.
- `source add` reconhece fontes GitHub e locais; `--authoring` troca a fonte de autoria após validar que ela é local e editável.
- `source download` resolve o índice configurado, usa o cache Git quando necessário e copia o arquivo para um destino explícito ou para `<repositório>/<rótulo>/`.
- Os comandos reutilizam `Repository`, `RepositoryConfig` e `SourceResolver`; não duplicam regras de persistência.
- A interface continua deliberadamente terminal e a seleção por `fzf` permanece opcional, para ser adicionada como camada de seleção posteriormente.
- Validação: suíte Rust completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: os comandos ainda são uma CLI de transição; faltam opções nomeadas, mensagens estruturadas, locks de cache e download de múltiplos elementos.
- Próxima ação: contratar listagem/download de elementos por fonte e integrar `fzf` sem acoplar o domínio ao processo interativo.

## Checkpoint 2026-11-17 — M6: elementos de fontes

- `SourceResolver::list_elements` enumera arquivos da árvore materializada, ordenados e sem atravessar `.git`, `.tko` ou arquivos ocultos.
- `source elements RÓTULO [--refresh]` lista esses elementos no terminal.
- `source download` agora aceita um elemento relativo e rejeita caminhos absolutos ou com `..`, evitando escapar da fonte.
- O download continua funcionando para o índice inteiro e para destinos explícitos.
- Testes remotos cobrem índice, árvore com subdiretório, listagem determinística e cliente Git falso.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: a enumeração ainda é baseada em arquivos; a interpretação semântica de tarefas e seleção por `fzf` serão adicionadas sobre essa camada.
- Próxima ação: criar um seletor de elementos com entrada opcional do usuário e integrar a descoberta dos formatos TIO/VPL/TOML/Markdown.

## Checkpoint 2026-11-17 — carregamento semântico da fonte

- A CLI agora oferece `source cases RÓTULO [--refresh]`.
- O comando resolve o índice da fonte por meio do cache/resolvedor e reutiliza `loader::parse_source`, preservando os formatos já contratados: TIO, VPL/cases, TOML, Markdown e diretórios.
- A saída usa o mesmo `JsonCase` da CLI de validação; não foi criada uma segunda representação de caso.
- Testes e Clippy continuam aprovados; nenhum acesso de rede é necessário para os testes.
- Limite atual: `source cases` processa o índice configurado; a seleção de uma tarefa individual ainda é baseada em caminho de arquivo, não em chave semântica do jogo.
- Próxima ação: adicionar um seletor de caminho (`fzf` opcional) e mapear chaves de tarefa para arquivos materializados sem acoplar o loader ao UI.

## Checkpoint 2026-11-17 — seleção terminal opcional

- Criado `src/selector.rs` com filtro determinístico e adaptador `FzfSelector` separado do domínio.
- A CLI oferece `source select RÓTULO CONSULTA`, selecionando o primeiro caminho correspondente sem processo externo.
- A opção `source select RÓTULO --fzf` delega a seleção ao `fzf`, quando instalado; cancelamento retorna sem alterar o repositório.
- Testes cobrem busca case-insensitive, preservação da ordem e consulta vazia.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: a seleção retorna caminhos de arquivo; ainda não traduz caminhos em chaves de tarefa ou executa download automaticamente.
- Próxima ação: integrar seleção, download e `run` em um fluxo terminal único para uma tarefa escolhida.

## Checkpoint 2026-11-17 — execução direta a partir da fonte

- A CLI agora oferece `source run RÓTULO SOLUÇÃO [TIMEOUT_S] [--refresh]`.
- O fluxo resolve a fonte, carrega seu índice com o loader contratado, prepara o `SolverBuilder` e produz o mesmo `RunReport` do comando `run`.
- A execução funciona para fontes locais e remotas já presentes/materializadas pelo cache; o solver continua independente do modo de seleção.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: o comando executa o conjunto de casos do índice; seleção individual ainda não está conectada ao executor.
- Próxima ação: permitir `source select ... | source download ... | source run ...` com uma referência de caso estável e registrar histórico básico da execução.

## Checkpoint 2026-11-17 — tarefa individual e histórico

- `source run` aceita agora `RÓTULO ELEMENTO SOLUÇÃO [TIMEOUT_S]`, executando apenas o arquivo selecionado.
- A referência estável da execução é `fonte@elemento`; caminhos absolutos e `..` são rejeitados.
- `Repository::save_history` grava o relatório em `.tko/history/<fonte>/<elemento>/run.json` com escrita atômica.
- O relatório continua sendo emitido em JSON; o caminho do histórico é informado no stderr.
- Teste de repositório cobre o caminho persistente e a proteção contra escape de diretório.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: o comando ainda recebe o elemento explicitamente; a composição automática com `source select --fzf` e histórico de múltiplas execuções será refinada depois.
- Próxima ação: criar uma camada de serviço terminal para encadear seleção, download e execução sem sobrecarregar o `main` da CLI.

## Checkpoint 2026-11-17 — serviço reutilizável de fontes

- Criado `application::source::SourceService`, concentrando resolução de índice, enumeração de elementos, validação de caminhos e carregamento de casos.
- A CLI passou a usar o serviço para `source elements` e `source cases`; regras de domínio não ficam mais duplicadas nesses comandos.
- O serviço não conhece argumentos, stdout, stderr ou `fzf`, podendo ser consumido por uma futura interface browser.
- Teste em `tests/source_service.rs` valida uso sem CLI e proteção contra travessia de diretórios.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: alguns comandos antigos ainda acessam o resolvedor diretamente; a próxima refatoração pode migrá-los gradualmente para o serviço.
- Próxima ação: completar a migração de `source download` e `source run` para `SourceService`, depois iniciar o histórico de execução como caso de uso separado.

## Checkpoint 2026-11-17 — serviço de fontes consolidado

- `SourceService` agora centraliza também a materialização de índice/elemento, incluindo criação do destino e cópia segura.
- `source download` usa o serviço para resolver e materializar arquivos.
- `source run RÓTULO ELEMENTO SOLUÇÃO` usa o serviço para validar e resolver o elemento antes de carregar os casos.
- A CLI permanece responsável apenas por argumentos, preparação do solver, saída e código de processo.
- Testes de serviço validam resolução sem CLI; toda a suíte e Clippy continuam aprovados.
- Limite atual: a execução ainda é orquestrada na CLI; o próximo passo é extrair o caso de uso de execução/histórico para uma camada de aplicação semelhante.
- Próxima ação: criar `RunService`, unindo carregamento de casos, preparação do solver e persistência do relatório.

## Checkpoint 2026-11-17 — RunService

- `application::run::execute_solution` centraliza configuração de linguagem, preparação do `SolverBuilder` e execução do relatório.
- `application::run::execute_source` combina `SourceService`, carregamento de casos, execução e persistência opcional do histórico.
- `source run` deixou de resolver índice, parser e histórico diretamente; a CLI apenas adapta argumentos e imprime o resultado.
- O fluxo mantém `CommandRunner` injetável no nível do solver e não introduz dependência de GUI.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: `execute_source` ainda usa o executor de sistema via `SolverBuilder::new`; uma fábrica de solver injetável será útil para testes de aplicação mais isolados.
- Próxima ação: adicionar testes diretos de `RunService` com runner falso e definir códigos de saída da CLI para sucesso, erro de compilação e falha de execução.

## Checkpoint 2026-11-17 — contrato de códigos de saída

- `application::run::exit_code` define o contrato: `0` sucesso, `1` saída incorreta, `2` erro de compilação e `3` erro de execução/timeout.
- Teste em `tests/run_service.rs` cobre os quatro estados sem executar ferramentas externas.
- O contrato está separado do formato JSON do relatório, permitindo que shell/CI use o código sem interpretar a saída.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: o binário ainda retorna sucesso para qualquer execução que produza relatório; a próxima alteração deve propagar `exit_code` ao `main` sem quebrar comandos de parsing.
- Próxima ação: ajustar o despacho da CLI para distinguir comandos que retornam relatório de comandos de consulta e aplicar os códigos públicos somente a `run`/`source run`.

## Checkpoint 2026-11-17 — códigos de saída na CLI

- O `main` agora preserva o código calculado por `application::run::exit_code` nos comandos `run` e `source run`.
- Relatórios continuam sendo enviados para stdout; o código de processo comunica o resultado ao shell/CI.
- Erros operacionais continuam usando código de falha genérico e diagnóstico em stderr; consultas e parsers não foram alterados.
- `CliExit` mantém a propagação do código sem transformar o relatório em exceção de domínio.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Próxima ação: adicionar teste de integração que invoque o binário e confirme códigos 0/1/2/3, depois melhorar mensagens estruturadas de erro.

## Checkpoint 2026-11-17 — integração do binário CLI

- `tests/cli_exit.rs` agora invoca o executável real via `CARGO_BIN_EXE_tko`.
- Foram validados código `0` para ajuda e código `1` para comando inválido, confirmando a fronteira processo/shell.
- Os códigos `1/2/3` de relatórios permanecem cobertos por testes unitários de `exit_code`, sem depender de compiladores ou runtimes instalados no ambiente.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: a validação end-to-end de cada estado de execução depende de runtimes externos disponíveis; os contratos unitários isolam essa dependência.
- Próxima ação: ampliar a matriz de comandos terminal (`init`, `open`, `source`, `run`) e padronizar mensagens de erro estruturadas.

## Checkpoint 2026-11-17 — ciclo de vida terminal do repositório

- A CLI agora oferece `tko init DIRETÓRIO`, criando `.tko/repository.toml` com configuração padrão.
- `tko open [DIRETÓRIO]` localiza o repositório no diretório informado ou no diretório atual e seus pais.
- Teste de integração invoca o binário real, cria um projeto, abre a partir de subdiretório e verifica o código de saída.
- A matriz mínima terminal passa a cobrir criação/localização, fontes, carregamento, execução e histórico.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: a ajuda ainda é uma mensagem de transição e não lista todos os subcomandos; mensagens estruturadas de erro continuam pendentes.
- Próxima ação: atualizar a ajuda, padronizar `--json`/texto e consolidar códigos de erro operacionais.

## Decisão de arquitetura — interface English-only

- A conversão Rust adotará inglês como único idioma da CLI, logs, diagnósticos e ajuda.
- Strings serão constantes fixas dentro dos módulos que as utilizam; não haverá tradução em tempo de execução.
- `Msg`, `RT`, `TKO_LANG` e `--ui-language` do Python ficam fora do escopo Rust atual.
- Compatibilidade funcional permanece obrigatória; compatibilidade literal com mensagens portuguesas não é mais requisito.
- Decisão registrada em `docs/decisions/0006-english-only-interface.md`.

## Checkpoint 2026-11-17 — aplicação English-only

- A ajuda e as mensagens operacionais da CLI Rust foram convertidas para inglês fixo.
- Erros do executor (`command not found`) e operações de repositório/fonte agora usam texto inglês.
- Mensagens de compatibilidade dos parsers permanecem inalteradas quando fazem parte do oráculo Python; isso preserva os contratos diferenciais sem reintroduzir i18n no domínio.
- Testes foram ajustados somente onde verificavam mensagens da CLI operacional; toda a suíte e Clippy continuam aprovados.
- Próxima ação: consolidar constantes de mensagens por módulo e separar claramente saídas de compatibilidade das mensagens da CLI pública.

## Checkpoint 2026-11-17 — constantes de mensagens operacionais

- A ajuda da CLI foi movida para `HELP_TEXT` e as mensagens de repositório/fonte para constantes locais em `src/bin/tko.rs`.
- O erro de comando ausente usa `COMMAND_NOT_FOUND` em `src/executor.rs`.
- As constantes são fixas em inglês e não possuem resolução por idioma.
- Textos em português restantes estão restritos aos módulos de compatibilidade dos parsers, onde fazem parte dos oráculos Python.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Próxima ação: criar um módulo de erro operacional tipado para substituir mensagens ad hoc sem reintroduzir uma camada de tradução.

## Checkpoint 2026-11-17 — erros operacionais tipados

- Criado `src/error.rs` com `ErrorKind` e `TkoError` em inglês fixo.
- Categorias atuais: entrada inválida, recurso ausente, configuração, compilação, execução e I/O.
- Cada erro possui código operacional coerente com a CLI; compilação usa `2`, execução usa `3` e falhas operacionais usam `1`.
- A conversão de `io::Error` preserva a causa original e classifica os casos comuns.
- Testes em `tests/error.rs` validam classificação, mensagem e código de saída.
- Validação: suíte completa, `cargo fmt --check` e Clippy com `-D warnings` aprovados.
- Limite atual: os módulos existentes ainda retornam gradualmente `io::Error`/`Box<dyn Error`; a adoção de `TkoError` será incremental para não misturar contratos de compatibilidade.
- Próxima ação: integrar `TkoError` ao repositório e aos serviços de fonte, depois adaptar o adaptador CLI.

## Checkpoint 2026-11-17 — TkoError na fronteira da CLI

- `current_repository` agora produz `TkoError::NotFound` em vez de uma string solta.
- O `main` reconhece `TkoError` e usa seu código operacional para o processo.
- O diagnóstico permanece em inglês fixo e a causa tipada fica disponível para futuras saídas JSON.
- Testes de CLI e da camada de erros continuam aprovados.
- Limite atual: operações de fonte e persistência ainda convertem `io::Error` diretamente; a migração será feita por serviço, sem alterar os contratos dos parsers.
- Próxima ação: migrar `SourceService` para `TkoError` e adicionar uma representação JSON de erro operacional.

## Checkpoint 2026-11-17 — M4 concluído: despacho, diretórios e descoberta

- Implementado `src/loader.rs`: `PatternLoader`, `parse_directory`, `parse_source`, `sources` e `discover`.
- O despacho usa `read_utf8` para todos os formatos; `.tio`, `.vpl`, `.cases`, `.toml` e `.md` passam pelos parsers já validados.
- Diretórios respeitam `@.in @.sol`, ordenação, pares completos e newline final; descoberta ignora metadados, inclui pastas de pares e deduplica entradas preservando a primeira ocorrência.
- CLI temporária ampliada com `parse-source CAMINHO` e `discover CAMINHO`.
- Contrato: `tests/compat/loader-contract.md`; testes de integração em `tests/loader.rs`.
- Validação: `cargo test --locked --offline` (todos os testes aprovados) e `cargo clippy --locked --offline --all-targets -- -D warnings` (limpo). UTF-8 permanece estrito; cenários Latin-1/NFC legados continuam fora do contrato.
- Nenhuma alteração funcional na referência Python, commit ou publicação.
- Próxima ação: iniciar M5 com execução controlada de soluções.

## Checkpoint 2026-11-17 — M5 iniciado: executor de subprocessos

- Implementado `src/executor.rs` com execução direta e via shell, stdin UTF-8, captura separada de stdout/stderr, diretório de trabalho, ambiente sem cores e timeout com encerramento do processo. A mesma fronteira já possui `run_case`, com estados `Success`, `WrongOutput` e `ExecutionError`.
- CLI temporária ampliada com `debug run-command TIMEOUT_MS COMANDO [ARGUMENTOS...]`.
- Testes em `tests/executor.rs` cobrem saída normal, código de erro, diretório de trabalho, timeout, comando inexistente e avaliação de caso.
- Contrato: `tests/compat/executor-contract.md`; evidência: `evidence/m5-executor-tests.txt`.
- Validação: `cargo test --locked --offline`, `cargo clippy --locked --offline --all-targets -- -D warnings` e `cargo fmt --check` aprovados.
- Limite atual: ainda não há `SolverBuilder`, compilação por linguagem, seleção de comandos por linguagem ou orquestração de vários casos.
- Próxima ação: contratar a configuração de comando Python e implementar o primeiro `SolverBuilder` Rust.

## Descoberta confirmada — configuração de linguagens

- A referência usa `tko.config.languages_settings.LanguagesSettings`, que carrega `programming-languages.toml` e começa com `default_lang_settings`.
- Cada entrada é um `LanguageSetup` com `build_cmd`, `run_cmd` e `draft`.
- O `SolverBuilder` consulta a extensão do primeiro arquivo, substitui `{files}`, `{output}`, `{main}`, `{cache}` e `{entry}`, executa o `build_cmd` e registra o `run_cmd` final.
- A migração Rust inicial está em `src/config.rs`, com os dez conjuntos de comandos padrão e sobrescrita TOML em UTF-8 estrito; testes em `tests/config.rs`.
- Próxima ação: implementar a expansão de placeholders e o `SolverBuilder` sobre essa configuração.

## Checkpoint 2026-11-17 — M5: configuração e SolverBuilder

- Implementado `src/config.rs` com `LanguageSetup`, `LanguagesSettings`, dez configurações padrão e sobrescrita por `programming-languages.toml` em UTF-8 estrito.
- Implementado `src/solver.rs` com cache `.build`, expansão de `{files}`, `{output}`, `{main}`, `{cache}` e `{entry}`, execução de `build_cmd` e preparação de `run_cmd`.
- Testes em `tests/config.rs` e `tests/solver.rs` cobrem defaults, sobrescrita TOML, comando customizado e compilação real de uma solução Rust.
- Contrato: `tests/compat/solver-contract.md`.
- Validação: todos os testes Rust passaram; Clippy com `-D warnings` passou.
- Limite atual: falta integrar o `SolverBuilder` com descoberta de fontes, execução de todos os casos, pontuação e histórico.
- Próxima ação: criar o fluxo integrado `sources → solver → cases → relatório`.

## Ajuste de design — executor injetável

- `executor::CommandRunner` agora é a porta de execução; `SystemRunner` encapsula subprocessos reais.
- `SolverBuilder::new` mantém o caminho normal com execução do sistema; `SolverBuilder::with_runner` permite usar um executor falso nos testes.
- O teste `solver_builder_can_test_compilation_without_system_tools` valida a separação sem invocar compilador externo.
- Todos os testes e Clippy continuam aprovados.

## Checkpoint 2026-11-17 — M5: primeiro fluxo integrado

- Implementado `application::run::execute`: executa casos em sequência sobre um solver preparado.
- `RunReport` agrega total, aprovados, percentual, casos não executados e erro de compilação.
- O fluxo suporta abortamento no primeiro erro de execução, preservando os casos restantes como não testados.
- Teste integrado usa uma solução shell temporária e valida sucesso, erro de execução, abortamento e percentual.
- Validação final: `cargo test --locked --offline` e Clippy com `-D warnings` aprovados.
- Limite atual: ainda falta transformar o relatório em saída da CLI e integrar descoberta automática de solução e casos em um comando público.
- Próxima ação: criar o comando de execução da CLI e definir o formato persistente do relatório.

## Checkpoint 2026-11-17 — M5: comando `run` e relatório JSON

- A CLI temporária agora expõe `tko run SOLUÇÃO TESTES [TIMEOUT_S]`.
- O comando carrega `programming-languages.toml` ao lado da solução, prepara o `SolverBuilder`, descobre os casos no alvo e executa o fluxo integrado.
- `RunReport` foi tornado serializável e passou a incluir identificação da fonte e do caso em cada resultado.
- Contrato: `tests/compat/run-report-contract.md`.
- Validação: todas as suítes Rust passaram após a integração; o fluxo anterior de parsers e carregamento permanece em regressão.
- Limite atual: timeout e abortamento ainda não são opções nomeadas da CLI; relatório persistente e códigos de saída públicos ficam para a próxima etapa.
- Próxima ação: validar o comando `run` com fixtures de solução e criar códigos de saída/diagnósticos da CLI.

## Decisão de escopo — terminal primeiro

- A interface Textual não será convertida para Rust nesta fase.
- O alvo é a manipulação direta por terminal: `run`, criação/carregamento de repositórios, fontes remotas, listagem, download/materialização, configuração e seleção opcional com `fzf`.
- A decisão está registrada em `docs/decisions/0005-terminal-cli-scope.md`.
- A matriz inicial de comandos está em `docs/migration/cli-scope.md`.
- O design deve manter casos de uso e serviços independentes da apresentação para posterior interface browser.
- Próxima ação: fechar o comando `run` com fixtures e iniciar a descoberta/contratação dos serviços de repositório e fontes.

## Checkpoint 2026-11-17 — repositório local

- Implementado `src/repository.rs` com `RepositoryPaths` e `Repository`.
- A busca no pai encontra o repositório mais próximo; a busca recursiva lista repositórios filhos em ordem determinística.
- `Repository::init` cria `.tko/repository.toml` mínimo em UTF-8.
- Testes em `tests/repository.rs` cobrem inicialização, busca a partir de subdiretório, descoberta de filhos e caminhos de histórico.
- Contrato: `tests/compat/repository-contract.md`.
- Limite atual: nenhuma configuração de fontes, Git, remote resolver ou download foi alterada ainda.
- Próxima ação: migrar a leitura/escrita da configuração do repositório e o registro de fontes remotas.

## Cuidados de continuidade

O gerador sobrescreve inventory.csv, inventory.md e dependencies.json. Não registrar revisões manuais nesses arquivos sem antes separar os dados gerados dos curados. Manter decisões e evidências neste projeto. Nenhum commit ou publicação foi realizado.

## Referência local gravável — 2026-11-17

Criada `reference/tko-python` com código, testes e recursos do original, sem .git e caches. Ambiente virtual local criado com cópia dos pacotes instalados e editable apontando ao src local. Instruções em reference/README.md.

- Import de tko confirmado no src da cópia.
- CLI local --help: código de saída 0; evidence/python-local-cli.txt.
- Loader + 05_loading na cópia: 5 passaram em 0,30 s; evidence/python-local-loader-tests.txt.
- Suíte geral local com -vv: os primeiros testes, incluindo os legados de gravação, passaram. Execução deixou de avançar em tests/06_failures/test_failures.py::Test::test_all e foi interrompida. Log parcial em evidence/python-local-tests.txt; sem conclusão da suíte geral.

Nas próximas execuções, usar a referência local gravável; manter o clone original como fonte preservada. Investigar o teste de falhas com timeout isolado antes de repetir toda a suíte.

## Checkpoint 2026-11-17 — guia de execução

- Criado roadmap.md com marcos M0–M9, dependências, critérios de saída e protocolo de retomada.
- M0 concluído; M1 em andamento; implementação Rust não iniciada.
- Próxima ação: investigar isoladamente tests/06_failures/test_failures.py::Test::test_all na referência local, com timeout e diagnóstico.
- Nenhum teste reexecutado nesta alteração documental.

## Checkpoint 2026-11-17 — M1 concluído

- Estado: M1 concluído com limitações; próximo marco M2.
- Diagnóstico: compilação TypeScript aguardava subprocesso npx; cache offline não possui esbuild. Falha ambiental reproduzida sem espera de rede.
- Linha de base: 827 passaram fora da pasta UI e 61 passaram na pasta UI; 1 falha ambiental e 1 timeout de encerramento asyncio. Não afirmar aprovação integral da suíte.
- Arquivos: baseline.md, dependency-analysis.md, tools/analyze_dependencies.py e tools/check_python_baseline.sh; fronteiras complementadas em architecture.md.
- Evidências: python-nonui.xml/.txt, failures-isolated.txt, esbuild-offline.txt, ui-class-isolated.txt, ui-files/status.tsv e logs por arquivo.
- Verificação das ferramentas: pyright do analisador sem diagnósticos; SCC verificado com três grafos; bash -n do runner aprovado. O runner agregado está preparado; os resultados atuais vieram dos comandos equivalentes por grupos descritos no relatório.
- Nenhuma implementação Rust ou mudança funcional na referência Python.
- Próxima ação: criar corpus de fixtures TIO e captura JSON da referência local, começando pelos casos de vazio/newline e fallback legado.

## Checkpoint 2026-11-17 — M2 concluído

- Contrato: tests/compat/tio-contract.md; corpus em fixtures/tio; oráculo em tio.expected.json e proveniência em tio.expected.provenance.json.
- Escopo: parse_tio puro, sem Decoder, descoberta ou parse_tio2. Captura preserva CRLF e Unicode; origem lógica estável é a única normalização.
- Descobertas: fallback legado global; percentual depende de espaço literal e fim exato do nome; inteiros negativos, acima de 100 e além de 64 bits aceitos.
- Ferramentas: tools/tio_compat.py capture/compare; testes em tests/compat/test_tio_harness.py; config estrita em tests/compat/pyrightconfig.json.
- Validação: 10 testes passaram em 0,35 s; pyright estrito sem erros/avisos. Logs em evidence/tio-harness-tests.txt e evidence/tio-typecheck.txt.
- A comparação foi validada com recaptura Python e divergências intencionais; nenhum Rust foi implementado ou comparado.
- Próxima ação: iniciar M3 lendo o contrato TIO; escolher representação que preserve grade amplo e implementar primeiro o modelo e o parser.
- Nenhuma dúvida de migração exige decisão do usuário nesta entrega; manter o comportamento contratado como solicitado.

## Checkpoint 2026-11-17 — M3 concluído

- Estado: TIO puro validado em Rust; próximo marco M4, começando por VPL/cases.
- Código: crate único, Case independente de execução, parser puro e CLI de validação parse-tio/compat-tio.
- Compatibilidade: 31 cenários/31 casos Python × Rust sem diferenças; 183 sondas adicionais sem diferenças; grade além de 64 bits e dígitos Unicode preservados.
- Validação: seis testes Rust passaram, cargo fmt --check e cargo clippy --all-targets -- -D warnings aprovados; Pyright estrito nas ferramentas e testes Python sem diagnósticos.
- Evidências: m3-tio.md e evidence/rust-tio-tests.txt, rust-clippy.txt, rust-fmt.txt, tio-rust.actual.json, tio-python-rust-compare.txt, tio-probes.txt e tio-typecheck.txt.
- Decisão: docs/decisions/0002-tio-rust-model.md registra BigInt, Unicode e a fronteira da CLI temporária.
- Limites: nenhuma validação de CLI Python completa, Decoder ou outros formatos; não há publicação nem commit.
- Próxima ação: revisar VplParser e CaseData da referência, criar corpus de importação/exportação e capturar o oráculo antes da implementação.
- Nenhuma dúvida de migração exigiu decisão do usuário nesta entrega.

## Checkpoint 2026-11-17 — M4, VPL/cases concluído

- Estado: M4 em andamento; VPL/cases puro e exportação de casos carregados validados.
- Contrato: tests/compat/vpl-contract.md; 34 fixtures e oráculo com proveniência.
- Código: src/parser/vpl.rs; conversão decimal compartilhada em src/parser/integer.rs; CLI parse-vpl e compat-vpl.
- Comportamentos preservados: normalizações de CaseData, fronteira mesmo para próximo caso incompleto, último grade reduction, falha integral em percentual inválido e mensagens dos cenários contratados.
- Validação: 34 cenários VPL equivalentes, incluindo 23 casos e erros; 31 cenários TIO continuam aprovados. Nove testes Rust e 11 Python passaram. Formatação, Clippy e Pyright estrito aprovados.
- Evidências: evidence/vpl-compare.txt, vpl-rust.actual.json e m4-vpl-*.txt.
- Nenhuma alteração funcional na referência Python; nenhuma correção intencional de semântica; nenhum commit ou publicação.
- Próxima ação: revisar TomlParser e Decoder, definir contratos de conteúdo e resolução de load e capturar fixtures antes de implementar.

## Checkpoint 2026-11-17 — M4, CIO/Markdown validado

- Estado: M4 em andamento; CIO puro e combinação Markdown validados. TIO, VPL/cases e TOML permanecem em regressão.
- Corpus: 10 cenários CIO e 6 Markdown equivalentes ao Python. Texto fora de cercas, continuidade sem `$end`, `#TEST_CASE`, cercas de linguagem e ordem TIO → CIO → TOML cobertos.
- Código: `src/parser/cio.rs`, `src/application/markdown.rs`, `src/markdown_cli.rs`, e os comandos de diagnóstico `debug compat-cio`, `debug compat-markdown` e `debug parse-markdown`.
- Validação: três testes Rust novos nesta entrega, 13 testes Python de compatibilidade, Clippy, formatação e Pyright estrito aprovados. A suíte Rust de regressão continua aprovando 31 TIO, 34 VPL e 46 TOML.
- Contrato: `tests/compat/cio-markdown-contract.md`; evidências em `evidence/m4-cio-*.txt`.
- Limites: diretórios, leitura UTF-8 integrada, descoberta e despacho completo ainda não fecham M4.
- Nenhuma alteração funcional na referência Python; nenhum commit ou publicação.
- Próxima ação: contratar leitura UTF-8 estrita e `Loader.parse_source` por extensão antes de implementar diretórios e descoberta.
- Nenhuma dúvida de migração exigiu decisão do usuário nesta entrega.

## Decisão incorporada — UTF-8 estrito

- O usuário confirmou que o projeto Rust controlará a gravação e leitura dos arquivos em UTF-8.
- `src/file_io.rs` agora expõe `read_utf8`: bytes inválidos são erro; não há fallback Latin-1, NFC, conversão de newline ou newline automático.
- A decisão está em `docs/decisions/0004-utf8-only-files.md`. Os cenários históricos Latin-1/NFC foram retirados do manifesto TOML equivalente; o corpus passou de 48 para 46 cenários.
- Próxima ação: integrar essa leitura estrita ao despacho por extensão, diretórios e descoberta.

## Checkpoint anterior — M4, TOML com inclusões validado

- Escopo: extração TOML, exportação por caso, template vazio, load relativo/absoluto, ciclos, diagnósticos e leitura das inclusões com Decoder compatível.
- Corpus: 48 cenários, 40 casos e dois cenários com exceção; testes/compat/toml-contract.md detalha o protocolo e limites.
- Arquitetura: parser de conteúdo, Value tipado, coordenação com leitor injetado e integração de disco separados. Rótulos não textuais, inteiros amplos e datas preservados no corpus.
- Auditoria: diferenças de inteiro além de i64 e datas em coleções descobertas, corrigidas e acrescentadas ao corpus. O log anterior permanece identificado como anterior à correção.
- Validação: 14 testes Rust e 12 Python aprovados; Clippy, formatação e tipagem estrita sem diagnósticos. 48 cenários TOML equivalentes; TIO e VPL continuam aprovados.
- Evidências: evidence/toml-compare.txt, toml-rust.actual.json e m4-toml-*.txt; decisão em docs/decisions/0003-toml-boundaries.md.
- Limites: validação do corpus não equivale a cobertura de todo TOML; agregadores de exportação e leitura principal por Decoder serão integrados com Loader. M4 não está concluído.
- Nenhum commit/publicação ou mudança funcional na referência Python. Nenhuma decisão do usuário foi necessária.
- Próxima ação: ler CioParser e os testes 08_cio, criar fixtures de interação e capturar o oráculo.

## Checkpoint 2026-11-17 — fronteira de erros tipados

- `SourceService` agora retorna `TkoError`, mantendo a resolução de fontes, índices, elementos e materialização independente da CLI.
- `TkoError` classifica falhas (`invalid_input`, `not_found`, `configuration`, `compilation`, `execution` e `io`) e fornece códigos de saída estáveis.
- `ErrorPayload` expõe a mesma informação em estrutura serializável para futura saída JSON da CLI; o comando atual continua usando texto humano em inglês.
- Teste dedicado verifica classificação, código de saída e serialização do payload.
- Validação: `cargo fmt --check`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próxima ação: decidir e implementar, quando necessário, uma opção explícita `--json` na CLI; sem alterar a compatibilidade textual dos parsers legados.

## Checkpoint 2026-11-17 — erros operacionais em JSON

- A CLI aceita `--json` em qualquer posição dos argumentos.
- Falhas operacionais passam a ser emitidas como `{"kind": ..., "message": ..., "code": ...}` no stdout quando essa opção é usada.
- Sem `--json`, o comportamento textual em inglês e os códigos de saída permanecem inalterados.
- O teste de integração cobre comando inválido com saída JSON e código 1.
- Validação: `cargo fmt --check`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próxima ação: aplicar o mesmo contrato JSON aos comandos de execução, distinguindo relatório de execução e falha operacional.

## Checkpoint 2026-11-17 — validação de erros tipados na CLI

- Adicionado teste de integração para `source list --json` sem repositório.
- A saída confirma `kind: "not_found"`, mensagem operacional e código 1, sem depender de parsing textual.
- A suíte específica da CLI, Clippy e a suíte Rust completa continuam aprovados.
- Próxima ação: cobrir o contrato JSON dos caminhos de execução (`run` e `source run`), incluindo compilação e falha de runtime.

## Checkpoint 2026-11-17 — contrato JSON do relatório de execução

- `RunReport` foi validado como estrutura JSON consumível por CLI, scripts e futura camada browser.
- O teste confirma campos de resumo, ausência de erro de compilação e status serializado do caso (`WRONG_OUTPUT`).
- Os códigos de saída continuam separados: sucesso 0, saída incorreta 1, compilação 2 e execução 3.
- A execução real com ferramentas externas não foi forçada nesta etapa, pois o ambiente de testes não disponibiliza os comandos de shell necessários; o serviço continua coberto por executor falso.
- Próxima ação: criar fixtures de execução usando um `CommandRunner` injetável também na fronteira da CLI, evitando dependência ambiental nos testes.

## Checkpoint 2026-11-17 — runner injetável na aplicação

- Adicionada `execute_solution_with_runner`, que permite preparar e executar soluções com qualquer implementação de `CommandRunner`.
- `execute_solution` permanece como fachada de produção usando `SystemRunner`.
- Teste dedicado simula falha de compilação sem chamar ferramentas externas e confirma o código de saída 2.
- A suíte Rust completa e Clippy continuam aprovados.
- Próxima ação: usar essa fronteira para construir fixtures determinísticas de `run` e, depois, conectar o fluxo aos comandos remotos.

## Checkpoint 2026-11-17 — regressão geral após desacoplamento

- Formatação, suíte Rust completa e Clippy foram executados novamente.
- Todos os testes passaram, incluindo os 31 cenários TIO, 34 VPL, 46 TOML, CIO/Markdown, CLI, repositório, fontes e execução.
- Nenhuma regressão foi introduzida pela API de runner injetável.

## Checkpoint 2026-11-17 — uniformização de erros do SourceService

- `SourceService::cases` agora retorna `TkoError`, assim como `elements`, `index`, `element` e `materialize`.
- Falhas de parsing de uma fonte são convertidas em `invalid_input` na fronteira da aplicação.
- A CLI e `execute_source` continuam usando o mesmo serviço sem adaptadores especiais.
- Suíte Rust completa e Clippy aprovados após a alteração.

## Checkpoint 2026-11-17 — execução remota com erro tipado

- `application::run::execute_source` agora retorna `TkoError` em vez de `Box<dyn Error>`.
- Falhas de parsing do elemento remoto são classificadas como `invalid_input`; falhas de execução, configuração e I/O mantêm suas categorias próprias.
- O fluxo de histórico continua preservado para execuções por elemento.
- Suíte Rust completa e Clippy aprovados.

## Checkpoint 2026-11-17 — teste integrado de execução por fonte

- Adicionado teste de `execute_source_with_runner` cobrindo repositório, fonte local, carregamento TIO, preparação da solução e falha simulada de compilação.
- O relatório preserva o total de casos e o código de saída 2; como a execução não é por elemento, nenhum histórico é criado.
- A suíte Rust completa, os testes da CLI e Clippy continuam aprovados.

## Checkpoint 2026-11-17 — histórico de execução por elemento

- Adicionado teste de execução com `element=Some(...)` usando runner injetável.
- O relatório mantém o código de compilação `2` e o histórico é criado no caminho estável do repositório.
- Isso valida a diferença entre executar uma fonte inteira e executar um elemento específico.
- Suíte Rust completa, testes de execução e Clippy aprovados.
- Próximo passo: revisar o formato do histórico persistido e definir um contrato versionado para consumo futuro pelo browser.

## Checkpoint 2026-11-17 — contrato versionado do histórico

- Históricos de execução por elemento agora usam o envelope `HistoryRecord`.
- O formato contém `schema_version`, `reference` e `report`.
- A versão inicial é `1`; o relatório continua reutilizando o mesmo contrato JSON da execução.
- O teste integrado lê o arquivo persistido e verifica a versão, a referência e o erro de compilação.
- Suíte Rust completa, testes de execução e Clippy aprovados.
- Próximo passo: criar um leitor de histórico independente da CLI, preparando a futura API/browser.

## Checkpoint 2026-11-17 — timestamp RFC 3339

- `HistoryRecord.timestamp` agora é gerado em UTC no formato RFC 3339, com milissegundos e sufixo `Z`.
- O teste valida o timestamp com um parser RFC 3339, em vez de comparar uma string proprietária.
- O formato legado `YYYY-MM-DD_HH-MM-SS` permanece apenas como entrada histórica a ser migrada.
- Dependência `chrono` adicionada; suíte Rust completa, Clippy e testes de execução aprovados.
- Próximo passo: substituir o `run.json` sobrescrito por `events.jsonl` append-only e criar leitor compatível com ambos os formatos.

## Checkpoint 2026-11-17 — escrita append-only em JSONL

- `Repository::append_history` grava eventos em `.tko/history/<source>/<task>/events.jsonl`.
- Cada chamada acrescenta uma linha JSON compacta e não sobrescreve execuções anteriores.
- `execute_source_with_runner` passou a usar esse método para históricos por elemento.
- `save_history` e `run.json` continuam disponíveis para compatibilidade legada.
- Teste verifica duas gravações, duas linhas independentes e conteúdo JSON válido.
- Suíte Rust completa, testes de repositório/execução e Clippy aprovados.
- Próximo passo: implementar o leitor que reconhece `events.jsonl` e faz fallback para `run.json`.

## Checkpoint 2026-11-17 — leitor compatível de histórico

- Adicionado `Repository::load_history<T>` para leitura genérica de históricos.
- O leitor prioriza `events.jsonl`, interpreta cada linha independentemente e informa arquivo/linha em erros de JSON.
- Na ausência de JSONL, carrega o documento legado `run.json` como uma lista de um elemento.
- `RunReport` e seus tipos de execução agora são desserializáveis para consumo por serviços e browser.
- Testes cobrem múltiplos eventos JSONL e fallback legado.
- Suíte Rust completa, testes de repositório/execução e Clippy aprovados.
- Próximo passo: criar uma rotina explícita de migração que converta `run.json` para `events.jsonl` sem apagar o original.

## Checkpoint 2026-11-17 — migração não destrutiva de `run.json`

- Adicionado `Repository::migrate_history<T>`.
- Quando só existe `run.json`, o conteúdo é validado, convertido em uma linha de `events.jsonl` e o arquivo original é preservado.
- Se o JSONL já existir, a rotina não duplica o evento.
- Teste cobre conversão, preservação do legado e idempotência.
- Suíte Rust completa, testes de repositório e Clippy aprovados.
- Próximo passo: expor essa migração como comando explícito da CLI, com modo de simulação e relatório JSON.

## Checkpoint 2026-11-17 — comando de migração de histórico

- Adicionado `tko debug history migrate SOURCE@TASK`.
- `--dry-run` informa o que seria convertido sem criar o JSONL.
- `--json` produz um relatório com referência, status e caminhos dos arquivos.
- A migração real cria `events.jsonl` e preserva `run.json`.
- Teste de integração cobre simulação e conversão efetiva.
- Suíte Rust completa, testes da CLI e Clippy aprovados.
- Próximo passo: adicionar migração dos formatos Python antigos (`history.csv` e logs KV).

## Checkpoint 2026-11-18 — migração de `track.jsonl` na CLI

- `tko debug history migrate SOURCE@TASK` agora reconhece tanto `run.json` quanto o histórico legado `.tko/track/.../track.jsonl`.
- Eventos de `track.jsonl` são convertidos para eventos JSONL com timestamp RFC 3339 UTC, tipo `track`, referência e campos legados preservados.
- O arquivo de origem permanece intacto; a operação continua idempotente quando `events.jsonl` já existe.
- O relatório textual/JSON identifica corretamente a origem migrada.
- Teste de integração cobre a migração via CLI e a normalização do timestamp.
- Suíte Rust completa, testes da CLI, formatação e Clippy aprovados.
- Próximo passo: implementar parser dos logs diários KV e de `history.csv`, preservando campos desconhecidos e reportando linhas inválidas.

## Checkpoint 2026-11-18 — migração de `history.csv` e logs KV

- Adicionado `tko debug history migrate-legacy [--dry-run]` para migrar os formatos históricos globais do Python.
- `history.csv` é lido em UTF-8, aceita campos entre aspas e converte cada linha para um evento `legacy_history` associado à referência da quarta coluna.
- Logs diários `.tko/log/*.log` são convertidos para eventos `legacy_log`; pares KV desconhecidos são preservados, inclusive valores contendo `:`.
- Timestamps legados `YYYY-MM-DD HH:MM:SS` são normalizados para RFC 3339 UTC com milissegundos.
- Linhas inválidas retornam erro com caminho e número da linha; arquivos de origem não são alterados.
- A migração evita duplicar referências que já possuem `events.jsonl`.
- Testes unitários e de integração cobrem CSV, logs, campos desconhecidos, idempotência e execução pela CLI.
- `cargo fmt`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próximo passo: unificar os eventos `track`, `run`, `history.csv` e logs KV em um modelo tipado de histórico, preparando a API/browser sem acoplamento à CLI.

## Checkpoint 2026-11-18 — envelope tipado de eventos

- Adicionado `HistoryEvent`, um envelope comum com `schema_version`, `timestamp`, `type`, `reference` e payload achatado.
- Eventos de execução agora gravam explicitamente `type: "execution"`; registros antigos sem esse campo continuam sendo interpretados como execução.
- `Repository::load_history_events` fornece uma leitura tipada única para eventos de execução, `track`, `legacy_history` e `legacy_log`.
- O payload específico de cada tipo permanece extensível, permitindo campos adicionais sem quebrar o leitor.
- Teste cobre a leitura de eventos de execução e `track` no mesmo arquivo JSONL.
- `cargo fmt`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próximo passo: separar o modelo de histórico em módulo próprio e adicionar validação explícita de `schema_version`, `type`, `timestamp` e `reference` para consumo seguro pela futura API/browser.

## Checkpoint 2026-11-18 — contrato validado de histórico

- O modelo `HistoryEvent` foi movido para o módulo independente `src/history.rs`.
- `Repository::load_history_events` agora valida versão de esquema, timestamp RFC 3339, tipo não vazio e correspondência da referência solicitada.
- Eventos com versão incompatível, timestamp inválido ou referência divergente são rejeitados com erro de dados inválidos.
- A validação ocorre antes do evento ser entregue à futura API ou camada browser.
- Teste cobre a rejeição de um evento que viola o contrato.
- `cargo fmt`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próximo passo: definir uma interface de consulta de histórico independente do `Repository`, para permitir uso direto pela futura camada HTTP/browser.

## Checkpoint 2026-11-18 — histórico particionado por hora

- Novos eventos são gravados em `.tko/history/<source>/<task>/events/YYYY-MM-DD-HH.jsonl`.
- O timestamp RFC 3339 do próprio evento determina o arquivo horário, sempre normalizado para UTC.
- O leitor combina os arquivos horários em ordem lexicográfica e continua aceitando o `events.jsonl` legado.
- As migrações de `run.json`, `track.jsonl`, `history.csv` e logs KV passaram a detectar eventos existentes também no diretório particionado, mantendo a idempotência.
- O relatório da CLI passa a apontar para o diretório de eventos quando ele existe.
- Nenhum identificador de máquina é persistido no evento ou no caminho versionado.
- Testes de repositório e CLI foram ajustados para validar o novo layout; suíte completa, formatação e Clippy aprovados.
- Próximo passo: criar uma interface de consulta de histórico independente do `Repository`, para permitir uso direto pela futura camada HTTP/browser.

## Checkpoint 2026-11-18 — serviço de consulta desacoplado

- Adicionado o trait `HistorySource`, que define apenas a leitura de eventos por referência.
- Adicionado `HistoryQuery<S>`, serviço genérico para listar eventos, filtrar por tipo e obter o evento mais recente.
- `Repository` implementa `HistorySource`, mas a camada de consulta não depende da estrutura interna do repositório.
- Teste usa uma fonte em memória para demonstrar que a consulta pode ser usada sem filesystem ou Git.
- `cargo fmt`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próximo passo: definir os casos de uso de leitura que a API/browser precisa expor, começando por listagem, resumo da última execução e filtragem temporal.

## Checkpoint 2026-11-18 — paridade inicial da CLI de terminal

- Comparada a árvore de comandos Python com a CLI Rust atual.
- Adicionado `tko repo list`, que lista elementos de todas as fontes usando referências `SOURCE@ELEMENT`.
- A operação reutiliza `SourceService`; não há lógica de descoberta duplicada na CLI.
- O teste de integração valida a listagem de elementos de uma fonte local.
- `--downloaded` agora filtra elementos materializados localmente no diretório da fonte.
- `--all` já é natural no modelo plano Rust, que não aplica filtros de visibilidade.
- `--quest` agora extrai headings `##`/`###` dos índices Markdown, reconhece `key=`, chaves legadas `@key` e gera chaves derivadas do título.
- A camada web permanece fora deste marco.
- `cargo fmt`, `cargo test --locked --offline` e `cargo clippy --locked --offline --all-targets -- -D warnings` aprovados.
- Próximo passo: implementar os comandos de inspeção de tarefa (`task show`/`task check`) para validar atividades antigas diretamente pelo terminal.

## Checkpoint 2026-11-18 — inspeção estrutural de tarefas

- Adicionado `tko task show PATH`, com saída textual ou JSON contendo caminho, arquivos, linguagens e quantidade de casos detectados.
- Adicionado `tko task check PATH...`, que valida a existência da atividade, diretórios de linguagem em `src/` e a descoberta dos casos.
- As opções `--graph-only`, largura e altura são reconhecidas; o grafo permanece pendente porque o modelo completo de tarefas ainda não foi convertido.
- O comportamento não simula execução: a execução real continua nos comandos `run`/`source run`.
- Teste de integração cobre `show` e `check` em formato JSON.
- `cargo fmt`, testes da CLI/serviço e Clippy aprovados.
- Próximo passo: integrar a execução real por linguagem ao `task check`, usando o executor injetável e o `SolverBuilder` já existentes.

## Checkpoint 2026-11-17 — parser declarativo com Clap

- A CLI Rust passou a usar `clap` 4.6 com `derive`, enums de comandos e subcomandos tipados.
- Os nomes atuais foram preservados: `run`, `init`, `open`, `source list/add/remove/elements/cases/select/download/run` e comandos de compatibilidade.
- Argumentos opcionais, flags globais (`--json`), ajuda e validação de tipos agora são responsabilidade do parser declarativo.
- O dispatcher apenas traduz cada variante para os serviços já existentes; a lógica de aplicação não depende de Clap.
- A suíte completa, testes da CLI e Clippy foram aprovados.
- O parser manual anterior permanece isolado como referência transitória e deverá ser removido após uma rodada adicional de validação dos comandos públicos.

## Checkpoint 2026-11-17 — remoção do parser manual

- O `match` posicional antigo foi removido de `src/bin/tko.rs`.
- A CLI possui agora uma única implementação de parsing, baseada em `clap` derive.
- A árvore declarativa e o dispatcher permanecem separados dos serviços de aplicação.
- Suíte completa, testes da CLI, formatação e Clippy aprovados após a remoção.

## Checkpoint 2026-11-17 — `source set`

- Adicionado `tko source set LABEL [--uri URI] [--authoring]`.
- O comando permite atualizar a URI, selecionar a fonte de autoria ou fazer ambos.
- Uso sem `--uri` e sem `--authoring` retorna `invalid_input`.
- Teste de integração cobre atualização da URI e confirmação da fonte de autoria via `source list`.
- Suíte Rust completa, testes da CLI e Clippy aprovados.

## Checkpoint 2026-11-17 — execução remota com runner injetável

- Adicionada `execute_source_with_runner`, cobrindo o fluxo completo de fonte remota/local, carregamento de casos, preparação do solver e relatório.
- `execute_source` continua sendo a fachada de produção usando `SystemRunner`.
- A aplicação pode ser testada sem chamar compiladores ou executores externos.
- Suíte Rust completa e Clippy aprovados.

## Checkpoint 2026-11-17 — atualização forçada do cache Git

- Corrigido o significado de `refresh`: quando verdadeiro, o cache é materializado novamente mesmo que ainda esteja dentro do `max_age`.
- O cliente Git continua injetável via `GitClient`, sem dependência de `git` nos testes.
- Teste com contador confirma que uma segunda resolução com `refresh=true` executa novo clone.
- Suíte Rust completa, testes remotos e Clippy aprovados.

## Checkpoint 2026-11-17 — fluxo terminal de elementos locais

- Teste de integração cobre `source elements`, seleção textual com `source select` e cópia com `source download`.
- O cenário usa uma fonte local UTF-8 e valida o conteúdo materializado no destino solicitado.
- A parte terminal de listar, selecionar e baixar elementos está coberta sem depender de `fzf` ou rede.
- Suíte Rust completa, testes da CLI e Clippy aprovados.

## Checkpoint 2026-11-17 — CLI `run` com erros tipados

- `run_solution` agora retorna `TkoError` diretamente.
- Falhas de criação/preparação do solver, descoberta de casos e execução recebem classificação na fronteira da CLI.
- A saída `--json` pode representar essas falhas sem depender de mensagens textuais.
- Testes da CLI, execução e Clippy aprovados.

## Checkpoint 2026-11-17 — comandos de fontes com erros tipados

- `source list`, `add`, `remove`, `elements`, `select` e `download` agora propagam `TkoError`.
- A descoberta de repositório ausente, fonte inexistente, falha de Git/cache, `fzf` e I/O pode ser consumida pelo formato textual ou JSON da CLI.
- `current_repository` deixou de converter imediatamente o erro para `Box<dyn Error>`.
- Testes da CLI, serviço de fontes e Clippy aprovados.
## Checkpoint 2026-11-18 — texto formatado estruturado

- Adicionado `src/styled_text.rs`, equivalente Rust da combinação Python `RT`/`TextStyle`.
- `StyledText` preserva runs tipados (`TextStyle` + texto), com overlay cumulativo, reset (`[.x]`), pop (`[]`) e escapes (`[[`/`]]`).
- `Renderer` oferece os três modos do projeto original: `Color` (ANSI), `Plain` e `Flat` (markup).
- Os runs são serializáveis, mantendo uma representação adequada para a futura interface web sem gravar ANSI nos logs ou no JSON da CLI.
- Testes cobrem parser, estilos, escapes, erro de markup e as três renderizações.
- A saída atual dos comandos ainda permanece plana; esta etapa cria a fundação sem alterar indiscriminadamente a CLI.
- `cargo test --locked --offline` aprovado; Clippy será validado novamente após este checkpoint.
- Próximo passo: migrar os presenters da CLI para produzir `StyledText` e escolher `Color` apenas no terminal interativo; depois portar a geração local de gráficos para a mesma camada.

## Checkpoint 2026-11-18 — auditoria de saídas contra o Python

- Comparadas as saídas atualmente emitidas por `tko.rs` com os presenters Python de execução, fontes e tarefas.
- Registradas as perdas de símbolos, cores, mensagens completas e layout em `docs/migration/text-output-audit.md`.
- Confirmado que a maior divergência está no fluxo `run`: o Python exibe progresso por caso (`=>`, `✓`, `ω`, `c`, `ϵ`), enquanto o Rust ainda retorna apenas o relatório JSON.
- Definida a separação entre presenter textual colorido e relatório JSON estruturado.
- Próximo passo: implementar o presenter textual de `RunReport`, preservando `--json` sem ANSI.

## Checkpoint 2026-11-18 — primeira separação entre resultado e apresentação

- Adicionado `src/presentation.rs` como camada que converte `RunReport` em `StyledText`.
- O presenter produz símbolos e estilos para sucesso (`✓`/verde), saída incorreta (`ω`/vermelho), erro de execução (`ϵ`/amarelo) e compilação (`c`/vermelho).
- O relatório bruto não é alterado; a apresentação é uma projeção independente e pode ser renderizada como ANSI, plain text ou runs JSON.
- Testes verificam que a apresentação preserva o relatório e que os estilos corretos são associados aos estados.
- `cargo fmt`, testes específicos e Clippy aprovados.
- Próximo passo: conectar o presenter ao adaptador CLI, mantendo `--json` compatível e escolhendo a renderização ANSI somente na saída terminal interativa.

## Checkpoint 2026-11-18 — saída colorida no adaptador terminal

- O comando `run` agora usa o presenter de execução quando não recebe `--json`.
- Em terminal interativo, os `StyledText` são renderizados como ANSI; com `NO_COLOR` ou saída redirecionada, são renderizados como texto puro.
- `--json` continua serializando somente o `RunReport`, sem códigos ANSI.
- `source run` e `source run <element>` usam a mesma decisão de renderização.
- Os símbolos e cores seguem o padrão Python: `✓` verde, `ω` vermelho, `ϵ` amarelo e `c` vermelho.
- Testes da CLI, presenter e Clippy aprovados.
- Próximo passo: adicionar testes de integração que executem a CLI com uma solução mínima e validem separadamente plain text, ANSI e JSON.

## Checkpoint 2026-11-18 — fronteira JSON mantida na borda

- A CLI escolhe o formato de saída, mas os módulos internos continuam trocando `RunReport`, `StyledText` e tipos Rust.
- A decisão entre ANSI e texto plano foi encapsulada no presenter (`render_run_report`); o binário não monta runs manualmente.
- JSON permanece restrito à serialização da CLI, aos formatos de persistência e aos contratos externos.
- A suíte completa e Clippy foram aprovados após a consolidação.
- Próximo passo: revisar os demais comandos textuais (`source`, `task` e `debug history`) e aplicar o mesmo padrão sem introduzir JSON como transporte interno.

## Checkpoint 2026-11-18 — presenter de fontes

- `source list` passou a construir linhas tipadas (`SourceRow`) antes de renderizá-las.
- O presenter recupera o cabeçalho, contexto (`git`, `managed`, `local`), URI, autoria e destaque do arquivo de configuração.
- A renderização segue o mesmo caminho de `run`: ANSI no terminal interativo, texto puro em saída redirecionada e sem JSON interno.
- O formato anterior com marcador `*` para a fonte de autoria continua compatível.
- Testes da CLI, presenter e Clippy aprovados.
- Próximo passo: migrar as mensagens de sucesso/erro de `source add`, `source set` e `source remove` para o mesmo presenter.

## Checkpoint 2026-11-18 — mensagens de operações de fonte

- `source add`, `source set` e `source remove` agora usam mensagens construídas pelo presenter.
- Rótulos de fonte são runs separados e recebem estilo verde em sucesso e vermelho quando não encontrados.
- A lógica de repositório continua retornando apenas resultado/erro; a CLI apenas escolhe a renderização.
- Testes verificam ANSI e texto plano sem alterar as mensagens compatíveis existentes.
- Testes da CLI, presenter e Clippy aprovados.
- Próximo passo: migrar as mensagens de `task show/check` e `debug history migrate`, mantendo seus relatórios estruturados separados da saída textual.

## Checkpoint 2026-11-18 — presenters de tarefas e histórico

- `task show` e `task check` agora delegam suas linhas textuais ao presenter.
- `debug history migrate` e `debug history migrate-legacy` também usam linhas estruturadas para a saída não-JSON.
- Os formatos planos anteriores foram preservados (`task:`, `history migrated:`, `legacy history migrated`, etc.).
- Os relatórios JSON continuam sendo serializados diretamente dos tipos de relatório, sem passar pelo presenter.
- Testes verificam os contratos textuais, a CLI e os modos ANSI/plain; Clippy aprovado.
- Próximo passo: revisar mensagens de `source elements`, `source download` e `source select`, completando a primeira camada de presenters da CLI terminal.

## Checkpoint 2026-11-18 — presenters de seleção e materialização

- `source elements`, `source select` e `source download` agora passam por `StyledText`.
- Elementos são destacados em ciano, seleção em amarelo e caminho materializado em verde no terminal interativo.
- O contrato textual de seleção e download permanece apenas o valor do caminho/elemento, sem prefixos adicionais.
- A resolução, filtragem, `fzf` e cópia de arquivos continuam no serviço de aplicação.
- Testes da CLI, presenters e Clippy aprovados.
- Próximo passo: fazer uma revisão final de todas as saídas diretas (`println!`/`eprintln!`) e migrar as que ainda pertencem à interface terminal.

## Checkpoint 2026-11-18 — revisão das saídas diretas

- Saídas de `init`, `open`, `repo list`, `repo list --quest` e o caminho de histórico agora passam pelo presenter.
- Caminhos de repositório são destacados em verde; referências de elementos em ciano; chaves de quests em amarelo e títulos em ciano.
- O texto plano dos comandos foi preservado para redirecionamento, testes e scripts.
- As saídas restantes diretamente no binário são deliberadas: serialização JSON, ajuda/erros do Clap e erros operacionais da fronteira da CLI.
- Testes da CLI e Clippy aprovados.
- Próximo passo: executar a suíte completa e fazer a comparação final das mensagens terminais Rust contra os presenters Python restantes.

## Checkpoint 2026-11-18 — validação da primeira camada terminal

- Suíte completa Rust aprovada, incluindo todos os testes de compatibilidade, CLI, histórico, execução e presenters.
- Clippy com `-D warnings` aprovado.
- A revisão das saídas diretas confirmou que restam apenas escritores deliberados da fronteira: ANSI/plain via helper, JSON, ajuda do Clap e erros operacionais.
- A comparação com o Python identificou funcionalidades de apresentação ainda fora do escopo convertido: diff detalhado de execução, gráfico de tarefa, progresso incremental por caso e mensagens de clone/download remoto.
- Esses itens não foram mascarados como concluídos; permanecem registrados como próxima camada de conversão.
- Próximo passo: escolher entre completar o presenter de execução (diferenças e progresso incremental) ou iniciar a conversão do gráfico local, mantendo ambos desacoplados do core.

## Checkpoint 2026-11-18 — eventos tipados de execução

- Adicionado `RunObserver`, uma interface de eventos para falha de compilação e conclusão de cada caso.
- Adicionada `execute_solution_with_observer`, permitindo presenters de progresso sem fazer o core escrever no terminal.
- O caminho existente `execute` continua funcionando com um observador nulo e não mudou seu resultado.
- O observer recebe `ReportedCase` diretamente, sem JSON ou conversão textual intermediária.
- Teste comprova o recebimento de eventos tipados em uma falha de compilação injetada.
- Testes do serviço de execução e Clippy aprovados.
- Próximo passo: criar um presenter de progresso incremental sobre `RunObserver` e conectá-lo ao adaptador terminal.

## Checkpoint 2026-11-18 — presenter incremental de execução

- Adicionado `ProgressPresenter`, que consome eventos tipados e produz runs para `✓`, `ω`, `ϵ` e erros de compilação.
- O presenter não escreve no terminal e não conhece JSON; o adaptador continua responsável por escolher ANSI ou texto plano.
- Teste verifica a sequência incremental de eventos e seus estilos.
- Testes de apresentação, execução e Clippy aprovados.
- Próximo passo: conectar `ProgressPresenter` ao comando `run` em modo interativo, mantendo `--json` e saídas redirecionadas sem alteração.

## Checkpoint 2026-11-18 — progresso conectado ao comando run

- O comando `run` usa `execute_with_observer` quando a saída é um terminal interativo.
- O adaptador terminal recebe cada caso concluído, imprime `=> ✓ ω ϵ` progressivamente e fecha com o resumo.
- `NO_COLOR` mantém o fluxo incremental, mas sem ANSI.
- `--json` e execuções redirecionadas continuam usando o relatório final estruturado/textual, sem eventos de apresentação no core.
- O observer de terminal permanece no binário; o serviço de aplicação continua independente de ANSI e I/O.
- Testes de CLI, apresentação, execução e Clippy aprovados.
- Próximo passo: adicionar uma representação estruturada de diferenças de saída para o presenter, começando por casos `WrongOutput`.

## Checkpoint 2026-11-18 — primeira representação de diferenças

- O observer agora pode receber o `Case` original além do `ReportedCase`, sem alterar o JSON público.
- `presentation::output_diff` produz linhas estruturadas `expected` e `received` apenas para `WrongOutput`.
- O progresso interativo do terminal já exibe essas linhas após o símbolo do caso incorreto.
- `ProgressPresenter` também preserva os detalhes para futuros adaptadores TUI/web.
- Testes verificam a separação entre valor esperado, recebido e estilo de apresentação.
- Testes de CLI, execução, presenters e Clippy aprovados.
- Próximo passo: substituir essas duas linhas pelo diff visual equivalente ao Python (modo down/side), mantendo o modelo estruturado.

## Checkpoint 2026-11-18 — diff down/side inicial

- Adicionado `DiffMode::{Down, Side}` ao presenter.
- O modo `Down` organiza expected/received em um quadro vertical; o modo `Side` alinha as linhas lado a lado.
- Cores seguem o padrão do Python: esperado amarelo, recebido vermelho e separadores azuis/neutros.
- O observer continua recebendo dados tipados; a construção do diff permanece totalmente fora do core.
- O terminal interativo usa o modo `Down` padrão; a API já permite selecionar `Side` para futuras flags/TUI/web.
- Testes de CLI, execução, presenters e Clippy aprovados.
- Próximo passo: melhorar o diff com destaque da primeira divergência e suporte a largura disponível, aproximando-o do `DiffBuilder` Python.

## Checkpoint 2026-11-18 — diff com largura e primeira divergência

- O presenter agora calcula a primeira coluna divergente entre expected e received.
- O diff recebe largura configurável e limita linhas para evitar ultrapassar o terminal.
- O modo `Down` exibe a posição da primeira diferença; o modo `Side` aplica o mesmo diagnóstico ao quadro lateral.
- O comando `run` usa a largura indicada por `COLUMNS`, com fallback seguro para 80 colunas.
- Testes de CLI, presenter e Clippy aprovados.
- Próximo passo: melhorar a comparação por linhas/caracteres e aplicar estilos apenas aos trechos divergentes, aproximando o comportamento do `DiffBuilder` Python.

## Checkpoint 2026-11-18 — destaque da primeira divergência

- O presenter agora aplica realce reverso ao caractere na primeira posição divergente.
- Trechos esperados permanecem amarelos; recebidos permanecem vermelhos; o caractere divergente recebe o atributo `reverse`.
- O comportamento foi aplicado aos modos `Down` e `Side`, preservando largura e truncamento.
- Testes verificam a presença do código ANSI de realce e mantêm a saída plain estável.
- Testes de CLI, presenter e Clippy aprovados.
- Próximo passo: implementar comparação por linhas e múltiplas divergências, em vez de apenas a primeira posição.

## Checkpoint 2026-11-18 — múltiplas divergências no diff

- A comparação agora coleta todas as posições divergentes, incluindo caracteres extras ou ausentes no fim do texto.
- Cada caractere divergente recebe realce reverso no trecho esperado ou recebido, em vez de destacar somente a primeira posição.
- O diagnóstico continua informando a primeira coluna divergente para preservar a leitura compacta.
- Os modos `Down` e `Side`, o limite de largura e a saída plain foram preservados.
- Foi adicionado teste cobrindo uma substituição com três caracteres divergentes nos dois lados do diff.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: comparar por linhas e usar uma estratégia de alinhamento (por exemplo, LCS) para aproximar o diff de múltiplas linhas ao comportamento do Python.

## Checkpoint 2026-11-18 — inventário dos testes Python de `run`

- Foram localizados 12 comparações douradas de saída envolvendo `run`: `03_run/fup`, `03_run/lang`, `03_run/poo`, `04_diff` e `08_cio`, além do teste de comando em `03_run/cmd`.
- Há também testes unitários específicos dos builders `DiffBuilderDown` e `DiffBuilderSide`, cobrindo linhas extras/ausentes, saída vazia, largura estreita, erros de execução e molduras laterais.
- Os arquivos `.exp` podem ser usados como oráculo de comportamento, mas não devem ser copiados literalmente: o Rust adotará interface em inglês e os nomes atuais do Clap não são os mesmos do Typer (`-m run`, `-w`, `--all`).
- O portamento deverá separar contrato semântico, texto plain e ANSI; cenários que dependem da TUI ou de captura global ficam fora desta etapa.
- Próximo passo: portar primeiro os testes unitários dos diff builders e, em seguida, adicionar ao subcomando `run` as opções de largura, modo `down/side` e seleção de quantidade de diffs necessárias para executar os cenários dourados.

## Checkpoint 2026-11-18 — opções de diff no comando `run`

- O subcomando `run` agora aceita `-w/--width`, `--all`, `--side` e `--down`.
- `--down` é o modo padrão; `--side` e `--down` são mutuamente exclusivos.
- Sem `--all`, o terminal mostra apenas o primeiro diff de saída incorreta; com `--all`, mostra todos.
- A largura explícita tem prioridade; sem `-w`, o adaptador usa `COLUMNS` e depois 80 colunas.
- A escolha de modo e largura permanece no adaptador terminal; o serviço de execução continua sem conhecimento de Clap ou ANSI.
- Testes verificam a ajuda do comando, a rejeição de modos conflitantes, presenters e Clippy.
- Próximo passo: portar os casos dourados dos builders Python para testar as molduras `Down`/`Side`, linhas extras/ausentes e saída vazia.

## Checkpoint 2026-11-18 — primeiros contratos portados dos diff builders

- Foram portados para Rust cenários equivalentes aos testes Python de saída multiline, linhas extras/ausentes, saída esperada vazia e modo lateral.
- O modo `Down` agora omite a seção `expected` quando a saída esperada está vazia, mantendo a seção `received`.
- O conteúdo multiline e as linhas extras continuam visíveis nos dois modos de apresentação.
- A suíte passou a ter 11 testes de presentation e 14 testes de CLI; Clippy continua aprovado.
- Próximo passo: portar o quadro completo do `DiffBuilder` Python, incluindo a seção de entrada, setas de primeira diferença e molduras dimensionadas exatamente pela largura solicitada.

## Checkpoint 2026-11-18 — diagnóstico visual da primeira diferença

- O diff `Down` agora apresenta a seção `input` quando há entrada no caso.
- O diagnóstico inclui a linha divergente, os valores esperado/recebido e uma seta `↑` na posição inicial da divergência.
- O comportamento de saída esperada vazia continua compatível: a seção `expected` é omitida e não há diagnóstico de primeira diferença.
- Foram ampliados os testes do presenter para validar o conteúdo multiline e o diagnóstico detalhado.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: substituir o quadro simplificado por linhas individuais alinhadas e molduras com largura exata, incluindo a representação de espaços e quebras de linha (`·` e `↲`).

## Checkpoint 2026-11-18 — marcação visível de espaços e quebras

- O diagnóstico de primeira diferença agora representa espaços como `·` e quebras de linha como `↲`, seguindo o `DiffBuilder` Python.
- O conteúdo normal de `expected` e `received` não é alterado; a marcação é aplicada somente às linhas diagnósticas.
- Foi adicionado teste específico para diferenciar `a b` de `a c` sem perder a visualização da quebra final.
- A suíte ficou com 12 testes de presentation e 14 de CLI; Clippy aprovado.
- Próximo passo: alinhar as linhas individuais de `Down` e `Side` e fazer as molduras respeitarem exatamente `--width`.

## Checkpoint 2026-11-18 — alinhamento lateral por largura

- O modo `Side` agora preenche cada metade até a largura calculada antes de inserir o separador central.
- Linhas de conteúdo lateral mantêm largura exata para `--width`, inclusive quando expected e received têm tamanhos diferentes.
- Foi adicionado teste com largura 24 e linhas de comprimentos distintos.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: aplicar o mesmo cálculo de largura às molduras e às linhas do modo `Down`, além de separar cada linha multiline em sua própria célula.

## Checkpoint 2026-11-18 — linhas multiline independentes no modo `Down`

- Conteúdos com múltiplas linhas agora são divididos em células individuais no modo `Down`.
- O cálculo da posição divergente é mantido por deslocamento global, permitindo realçar o caractere correto em cada linha.
- Entradas, expected e received passam pelo mesmo tratamento de divisão e truncamento.
- Os testes existentes de conteúdo multiline continuam aprovados, junto com a validação de largura lateral.
- Próximo passo: dimensionar também cabeçalhos, separadores e rodapés pela largura solicitada, fechando a compatibilidade estrutural das molduras.

## Checkpoint 2026-11-18 — molduras dimensionadas por `--width`

- Cabeçalhos, separadores e rodapés dos modos `Down` e `Side` agora são construídos com a largura efetiva solicitada.
- As linhas de conteúdo do modo `Down` também recebem padding até as bordas da moldura.
- O texto do título permanece centralizado entre caracteres `─`, com truncamento seguro em larguras pequenas.
- O teste de saída plain foi atualizado para validar a moldura completa de 80 colunas.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: comparar os snapshots Rust com os `.exp` Python e ajustar diferenças semânticas restantes, especialmente a seção de entrada no modo `Side` e a seleção de diffs de execução.

## Checkpoint 2026-11-18 — seção de entrada no modo `Side`

- O modo `Side` agora apresenta a entrada antes do quadro `expected | received`, em duas colunas iguais (`input | input`).
- As linhas da entrada usam o mesmo cálculo de largura e padding das linhas de saída.
- Foi adicionado teste garantindo a ordem da seção de entrada e a presença de todas as linhas fornecidas.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: executar uma comparação automatizada entre os snapshots Python e Rust, normalizando apenas idioma e códigos ANSI.

## Checkpoint 2026-11-18 — comparador de snapshots de `run`

- Adicionado `tools/compare_run_snapshots.py` para comparar capturas Python e Rust por caminho relativo.
- O comparador remove ANSI e traduz apenas rótulos conhecidos (`INSERIDO`, `ESPERADO`, `RECEBIDO`, `DESIGUAL` etc.).
- Geometria das molduras, espaços internos, símbolos e conteúdo continuam significativos; somente espaços finais podem ser ignorados explicitamente.
- Arquivos `.exp` e `.rec` são pareados pelo mesmo nome lógico e divergências geram unified diff.
- O comparador foi validado contra um conjunto de snapshots Python idêntico.
- Próximo passo: gerar as primeiras capturas Rust dos cenários `03_run/fup` e `04_diff`, então executar a comparação real e corrigir as divergências encontradas.

## Checkpoint 2026-11-18 — preparação da captura Rust

- Foi criado um fixture mínimo em `tests/fixtures/run_snapshot` para exercitar a captura terminal sem depender de compilador externo.
- O comparador Python foi validado novamente após o suporte a pares `.exp`/`.rec`.
- A captura real não pôde ser concluída neste ambiente: subprocessos iniciados pelo binário Rust recebem `command not found` ou erro de sistema de arquivos somente leitura, inclusive em diretório temporário gravável.
- Isso não altera a implementação do comparador nem indica falha do executor no código; a execução precisa ser repetida no ambiente local do projeto, onde os comandos de linguagem estão disponíveis.
- Próximo passo: executar a captura no notebook, gerar os `.rec` Rust de `04_diff` e `03_run/fup` e então corrigir as diferenças reais reveladas pelo comparador.

## Checkpoint 2026-11-18 — correção do diretório de trabalho do solver

- A causa do `command not found` foi identificada: `Path::parent()` retornava um caminho vazio para soluções informadas como `solver.py`.
- `SolverBuilder` agora normaliza esse caso para `.` tanto na execução de linguagens configuradas quanto nas soluções sem extensão conhecida.
- O fixture mínimo foi executado com sucesso e produziu uma captura terminal real em [`run-snapshot-rust-down.txt`](evidence/run-snapshot-rust-down.txt).
- Foi adicionado teste de regressão da CLI para solução sem componente de diretório.
- Testes de CLI, solver, presenters e Clippy aprovados.
- Próximo passo: usar o mesmo fluxo para capturar os cenários reais `04_diff` e `03_run/fup` e alimentá-los no comparador de snapshots.

## Checkpoint 2026-11-18 — primeira captura real e ordem dos diffs

- O fixture real `03_run/fup` foi executado pelo Rust em pseudo-terminal, com 7 casos e resultado `2 / 7 passed (28%)`.
- A captura mostrou que o diff Rust já reproduz a ordem estrutural mais adequada: progresso, resumo e depois o quadro do primeiro erro.
- O observer foi alterado para acumular diffs durante a execução e imprimi-los ao final; `--all` continua emitindo todos os casos incorretos.
- O snapshot capturado está em [`run-snapshot-rust-down.txt`](evidence/run-snapshot-rust-down.txt).
- O cenário `04_diff` ainda não foi comparado porque seu arquivo de casos usa uma invocação/ordem de argumentos diferente da CLI Rust atual e precisa de adaptação de carregamento.
- Próximo passo: adaptar o carregamento do comando `run` para aceitar a ordem Python (`cases.tio solver.py`) ou criar o adaptador explícito de argumentos antes da comparação desse cenário.

## Checkpoint 2026-11-18 — compatibilidade de ordem e casos vazios

- `run` agora reconhece a ordem Python (`cases.tio solver.py`) e normaliza internamente para `(solution, target)`.
- Arquivos de casos explícitos são carregados por `parse_source`, preservando casos cujo input é vazio; diretórios continuam usando `discover`.
- O cenário real `04_diff` passou a executar um caso: `0 / 1 passed (0%)`, com saída esperada `1` e recebida `12`.
- Foram adicionados testes para ordem legada e casos vazios em arquivos explícitos.
- Testes de CLI, solver, presenters e Clippy aprovados.
- Próximo passo: gerar os snapshots `.rec` de `04_diff` e `03_run/fup` e executar o comparador contra os `.exp` Python, classificando diferenças de conteúdo, ordem e geometria.

## Checkpoint 2026-11-18 — comparação real dos snapshots

- Adicionado `tools/capture_run_snapshot.py`, que usa pseudo-terminal diretamente e grava somente a saída da CLI, sem metadados do comando `script`.
- Os cenários `03_run/fup` e `04_diff` foram executados e comparados contra seus snapshots Python.
- A execução Rust confirmou os mesmos resultados essenciais: `2 / 7 passed (28%)` no FUP e `0 / 1 passed (0%)` no diff simples.
- As divergências atuais são de apresentação: faltam o cabeçalho antigo e as linhas detalhadas por caso; os quadros de diff já carregam expected, received, input e primeira divergência.
- O comparador preservou essas diferenças em unified diff, sem classificá-las como equivalentes artificialmente.
- Próximo passo: criar o presenter de resumo por caso (índice, símbolo, origem e nome) e conectá-lo ao fluxo interativo antes do resumo percentual.

## Checkpoint 2026-11-18 — resumo detalhado por caso

- Adicionado `presentation::case_detail`, com índice, símbolo, status em inglês, origem e nome opcional.
- O fluxo interativo do `run` agora imprime os detalhes depois da sequência incremental e antes do resumo percentual.
- A camada continua independente do JSON e do executor; apenas o adaptador terminal decide quando renderizar as linhas.
- Teste verifica o contrato plain e a composição dos campos do resumo.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: recapturar `03_run/fup` e `04_diff` e comparar novamente para medir a redução das divergências de apresentação.

## Checkpoint 2026-11-18 — cabeçalho da execução terminal

- Adicionado cabeçalho `Testing code against test cases`, gerado pelo presenter e dimensionado pela largura do terminal.
- O texto é fixo em inglês, conforme a decisão de remover a resolução de idioma em tempo de execução.
- Teste verifica a largura exata e a presença do título.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: adicionar a moldura de identificação do caso antes de cada diff, aproximando o quadro `DiffBuilder` Python sem acoplar o core à apresentação.

## Checkpoint 2026-11-18 — moldura de identificação do caso

- Adicionada uma moldura de largura fixa antes de cada diff, contendo símbolo, índice, status, origem e nome do caso.
- A moldura é gerada no presenter, respeita `--width` e permanece independente dos modelos JSON e do executor.
- Os testes cobrem a largura do quadro e a composição da identificação do caso.
- Testes de CLI, presenters e Clippy aprovados.
- Próximo passo: recapturar os cenários Python `03_run/fup` e `04_diff` para medir as diferenças restantes de apresentação.

## Checkpoint 2026-11-18 — recaptura após moldura de caso

- Os snapshots reais de `03_run/fup` e `04_diff` foram gerados novamente após a inclusão do cabeçalho e da moldura de caso.
- Os resultados funcionais permanecem equivalentes: `2 / 7 passed (28%)` no FUP e `0 / 1 passed (0%)` no caso de diferença simples.
- O comparador confirmou que as diferenças restantes são de apresentação: idioma das mensagens, linha de resumo com códigos e geometria específica do quadro Python.
- A saída Rust já preserva expected, received, input quando disponível e primeira divergência, sem depender de JSON entre as camadas.
- Próximo passo: implementar o layout de resumo compatível e selecionar, por modo `--side`/`--down`, a composição visual equivalente ao Python.

## Checkpoint 2026-11-18 — resumo compacto da execução

- Adicionado `presentation::run_summary`, reunindo solução, arquivo de testes, quantidade, sequência de símbolos e percentual em uma única linha.
- O adaptador terminal deixou de imprimir o progresso incremental redundante; os eventos continuam disponíveis para presenters e interfaces futuras.
- A captura terminal agora começa com cabeçalho, resumo compacto, detalhes dos casos e diff, sem duplicar a sequência de status.
- Foram adicionados testes para o contrato do resumo; CLI, presenters e Clippy aprovados.
- Próximo passo: refinar a geometria dos quadros `--side` e `--down` e alinhar os campos de input/expected/received ao layout legado.

## Checkpoint 2026-11-18 — conectores de seção nos quadros de diff

- As seções `input` e `expected` do modo `--down` agora usam conectores laterais `├…┤`, evitando a abertura de uma nova moldura no meio do quadro.
- O modo `--side` mantém as colunas `expected | received` com largura calculada a partir de `--width`.
- O ajuste foi mantido exclusivamente no presenter; o relatório de execução continua sem strings ou geometria de terminal.
- Testes de CLI, apresentação e Clippy aprovados.
- Próximo passo: executar uma comparação visual final dos dois modos e então avançar para a próxima funcionalidade terminal ainda não migrada.

## Checkpoint 2026-11-18 — validação final dos modos de diff

- Foram capturados novamente os cenários reais `03_run/fup --down` e `04_diff --side` com largura 80.
- Ambos exibem cabeçalho, resumo compacto, detalhes dos casos e moldura de diferença com largura estável.
- O modo `Side` separa expected/received na mesma linha; o modo `Down` mantém as seções empilhadas.
- A suíte completa passou, incluindo os oráculos de compatibilidade Python, e o Clippy não encontrou warnings.
- Próximo passo: iniciar a conversão da geração local de gráficos para uma camada de dados Rust e presenter terminal, sem acoplar o core ao ANSI.

## Checkpoint 2026-11-18 — primeiro núcleo de gráficos terminal

- Inventariado o contrato Python de `TerminalChart`: séries numéricas, eixos rotulados, ticks, linhas, marcadores, escala e largura fixa.
- Adicionado `chart::TerminalChart`, independente de ANSI e reutilizando `StyledText`/`TextStyle` para colorização posterior.
- Implementados rasterização de linhas, marcadores sobrepostos, eixos X/Y e prevenção de expansão de painéis estreitos.
- Três testes Rust cobrem os contratos principais do widget Python; CLI, apresentação e Clippy continuam aprovados.
- Próximo passo: conectar o gráfico a dados reais de tarefas/execuções e adicionar o comando terminal que o apresenta.

## Checkpoint 2026-11-18 — gráfico conectado ao terminal

- `task show --graph-only` deixou de retornar erro e agora apresenta o gráfico no terminal.
- A primeira métrica conectada é determinística e derivada dos casos reais: número de linhas esperadas por caso.
- `--json --graph-only` retorna o mesmo conjunto de pontos como dados estruturados, sem ANSI.
- O gráfico não imprime os detalhes da tarefa, preservando o contrato específico de `--graph-only`.
- Teste de integração do comando e Clippy aprovados.
- Próximo passo: conectar os eventos de auditoria ao identificador da tarefa para substituir essa métrica inicial pelo gráfico histórico completo do Python.

## Checkpoint 2026-11-18 — projeção dos eventos históricos

- Adicionada `chart::execution_history_points`, que extrai `report.percent` dos eventos `execution` e os transforma em pontos numéricos.
- Eventos sem relatório percentual e eventos de outros tipos são ignorados sem falha.
- A projeção continua independente da escolha do terminal e pode alimentar gráficos, JSON ou a futura interface web.
- Quatro testes de gráfico e de histórico passaram; CLI e Clippy continuam aprovados.
- Próximo passo: adicionar uma opção explícita de referência `source@task` ao comando gráfico e carregar os eventos pelo `Repository`.

## Checkpoint 2026-11-18 — gráfico histórico por referência explícita

- `task show --graph-only --reference source@task` agora carrega os eventos JSONL pelo `Repository`.
- A saída terminal plota a evolução percentual das execuções; `--json` retorna `reference`, `metric` e pontos estruturados.
- O modo sem `--reference` continua usando a métrica local de linhas esperadas por caso.
- A associação entre diretório local e histórico não é presumida: a referência precisa ser explícita.
- Testes de gráfico, CLI, apresentação e Clippy aprovados.
- Próximo passo: adicionar um teste de integração que crie um repositório, grave eventos JSONL e valide a saída histórica do comando.

## Checkpoint 2026-11-18 — integração completa do gráfico histórico

- O teste de integração cria um repositório temporário, grava dois eventos JSONL de execução e chama a CLI com `--reference`.
- A saída JSON confirma os percentuais `25` e `75`; a saída terminal confirma o cabeçalho e o eixo de 0 a 100%.
- A suíte completa foi executada sem falhas: 19 testes de CLI e todos os contratos de parser, histórico, executor, gráfico e compatibilidade Python.
- Próximo passo: melhorar a seleção da referência a partir do contexto do repositório, mantendo `--reference` como forma explícita e determinística.

## Checkpoint 2026-11-18 — inferência de referências locais

- `task show --graph-only` tenta inferir automaticamente `source@relative/path` quando a tarefa está dentro de uma fonte local configurada.
- Fontes Git/remotas, URIs inexistentes e caminhos fora das fontes não são inferidos; nesses casos, `--reference` continua obrigatório para o gráfico histórico.
- O fallback de métrica local permanece disponível quando nenhum histórico pode ser associado.
- Testes de CLI, gráfico e Clippy aprovados.
- Próximo passo: adicionar um caso de integração com fonte local configurada e validar a inferência sem `--reference`.

## Checkpoint 2026-11-18 — inferência validada com fonte local

- O teste de integração configura `labs` como fonte local `tasks`, cria `tasks/intro` e grava histórico em `labs@intro`.
- A chamada sem `--reference` inferiu corretamente a referência e exibiu o gráfico histórico de 100%.
- O comportamento de fontes remotas e caminhos não correspondentes permanece explícito e seguro.
- Teste de integração e Clippy aprovados.
- Próximo passo: revisar o formato visual do gráfico histórico e adicionar uma segunda série, como tempo acumulado ou quantidade de linhas.

## Checkpoint 2026-11-18 — segunda série do gráfico histórico

- O gráfico histórico agora exibe progresso percentual e tempo decorrido normalizado, usando duas séries coloridas.
- O tempo é calculado diretamente pelos timestamps RFC 3339 dos eventos JSONL; uma única execução permanece válida com tempo zero.
- O JSON expõe a série adicional em `elapsed_percent`, preservando a série principal `points`.
- Testes de gráfico, CLI, apresentação e Clippy aprovados.
- Próximo passo: revisar a legenda e os rótulos do gráfico para tornar as duas séries identificáveis no terminal sem depender apenas da cor.

## Checkpoint 2026-11-18 — legenda textual do gráfico histórico

- Adicionada legenda explícita: `■ Progress` e `■ Elapsed time`.
- A legenda usa cores quando disponíveis, mas continua totalmente legível com `NO_COLOR`.
- O teste de integração da CLI verifica a presença dos dois nomes na saída terminal.
- Testes de CLI, apresentação e Clippy aprovados.
- Próximo passo: revisar os rótulos dos eixos e o comportamento do gráfico para históricos vazios ou com um único evento.

## Checkpoint 2026-11-18 — bordas do gráfico histórico

- Histórico vazio agora exibe `No execution history found`, sem desenhar uma moldura sem dados.
- Histórico com uma única execução mantém tamanho fixo, eixos e marcador renderizados.
- Foram adicionados testes específicos para mensagem vazia e dimensão do gráfico unitário.
- Testes de CLI, gráfico, apresentação e Clippy aprovados.
- Próximo passo: validar rótulos numéricos de eixo em larguras muito pequenas e impedir sobreposição de labels.

## Checkpoint 2026-11-18 — rótulos em painéis estreitos

- O gráfico foi validado com larguras mínimas de 5 e 6 colunas.
- Todos os rótulos e linhas permanecem dentro da largura solicitada; labels X que colidiriam são omitidos.
- Foram adicionados testes para eixo mínimo, painel estreito e prevenção de sobreposição.
- Sete testes de gráfico, 20 de CLI e 19 de apresentação passaram; Clippy aprovado.
- Próximo passo: executar a suíte completa e consolidar o contrato do gráfico antes de migrar a próxima funcionalidade terminal.

## Checkpoint 2026-11-18 — contrato do gráfico consolidado

- A suíte completa foi executada com sucesso, incluindo parsers, histórico, executor, repositório, CLI, gráficos e oráculos de compatibilidade Python.
- O contrato do widget Rust cobre séries, marcadores, eixos, largura mínima, labels conflitantes, histórico vazio e execução única.
- A camada de apresentação mantém legenda, modo sem cor e saída JSON separados do núcleo numérico.
- Clippy terminou sem warnings.
- Próximo passo: iniciar a próxima funcionalidade terminal pendente, priorizando operações de repositório remoto e materialização de elementos.

## Checkpoint 2026-11-18 — atalho `task down`

- Adicionado `task down source@element [destination]`, reutilizando `SourceService::materialize`.
- A validação de referência e caminhos permanece centralizada no serviço; a CLI não duplica cópia nem resolução remota.
- O fluxo foi integrado ao teste existente de listagem, seleção e download local.
- Teste de integração e Clippy aprovados.
- Próximo passo: cobrir `task down` com fonte Git/cache e formalizar o comportamento de erro para referência inexistente.

## Checkpoint 2026-11-18 — erros e cache do `task down`

- A CLI agora possui testes para referência sem `@` e elemento inexistente, ambos com código de saída `1` e mensagem verificável.
- Os testes existentes de `GitCache` confirmam clone inicial, reutilização do cache e novo clone com `refresh`.
- O fluxo remoto permanece testável por `GitClient` injetável, sem depender de rede nos testes.
- 22 testes de CLI e 3 de remoto passaram; Clippy aprovado.
- Próximo passo: adicionar um teste de materialização de elemento remoto usando o cliente Git falso e fechar o contrato de cópia remota.

## Checkpoint 2026-11-18 — resolução remota de elementos

- `SourceResolver::resolve_element` agora centraliza a resolução segura de elementos locais e remotos.
- O serviço de fontes reutiliza essa porta, eliminando a duplicação da validação de caminhos.
- O teste remoto comprova resolução de `tasks/one.md` via cliente Git falso e rejeição de `..`.
- Testes de CLI, remoto e Clippy aprovados.
- Próximo passo: testar a materialização efetiva do arquivo remoto em um destino local, incluindo criação de diretórios.

## Checkpoint 2026-11-18 — materialização remota efetiva

- `SourceResolver::materialize_element` agora combina resolução segura, criação dos diretórios de destino e cópia UTF-8 do elemento.
- O teste remoto usa `FakeGit`, não depende de rede, força a atualização do cache e valida um destino aninhado (`downloads/session/tasks/one.md`).
- A cópia mantém o contrato de caminho validado e retorna o destino efetivamente criado para as camadas de apresentação ou integração.
- 22 testes de CLI e 4 testes remotos passaram; Clippy terminou sem warnings.
- Próximo passo: integrar essa operação diretamente ao fluxo remoto de `task down` e cobrir a combinação `--refresh` com destino explícito na CLI.

## Checkpoint 2026-11-18 — `task down` integrado ao resolver

- `SourceService::materialize` agora usa o `SourceResolver` tanto para resolver quanto para copiar o elemento, unificando fontes locais e Git.
- A cópia não repete a resolução nem o clone quando o cache já está disponível; diretórios intermediários continuam sendo criados automaticamente.
- O teste de CLI cobre `task down source@element destino --refresh`; os testes remotos cobrem o materializador com cliente Git falso.
- 22 testes de CLI e 4 testes remotos passaram; Clippy terminou sem warnings.
- Próximo passo: adicionar uma fixture de configuração com fonte Git ao teste de integração e validar o fluxo completo `task down --refresh` sem rede externa.

## Checkpoint 2026-11-18 — serviço de fontes injetável

- `SourceService` agora aceita um `SourceResolver` injetado, mantendo `SourceService::new` como caminho padrão com `SystemGit`.
- Foi adicionada uma fixture de configuração com fonte Git e `FakeGit`; o serviço materializa `remote@tasks/one.md` sem rede externa.
- A separação permite testar o fluxo de domínio completo (`configuração → cache → resolução → cópia`) sem transformar a CLI em dependência de infraestrutura.
- 22 testes de CLI, 4 remotos e 3 do serviço de fontes passaram; Clippy terminou sem warnings.
- Próximo passo: exercitar a CLI com um cliente Git substituível no nível de processo, ou manter essa fronteira no serviço e avançar para os demais comandos remotos (`source run` e `repo list --refresh`).

## Checkpoint 2026-11-18 — consumo remoto em listagem e execução

- `repo list --refresh` foi incluído no contrato de integração, garantindo que a listagem encaminhe a atualização do cache ao serviço.
- `execute_source` e `execute_source_with_runner` agora aceitam `SourceService` genérico, permitindo executar fontes remotas com resolver Git injetado em testes.
- O teste de execução de fonte usa runner injetável com `refresh=true`; os testes de materialização continuam cobrindo uma fonte Git configurada sem rede.
- 22 testes de CLI, 4 remotos, 6 de execução e 3 do serviço de fontes passaram; Clippy terminou sem warnings.
- Próximo passo: criar um teste remoto específico de `source run` com elemento Git falso, verificando também o histórico JSONL gerado.

## Checkpoint 2026-11-18 — execução remota com histórico

- Adicionado teste de `source run` sobre elemento Git falso, com `refresh=true` e runner de compilação injetado.
- O teste comprova que o elemento remoto é carregado, a execução é processada e o histórico JSONL é salvo com referência `remote@element.tio`, tipo `execution` e timestamp RFC3339.
- `execute_source` permanece genérico sobre o cliente Git, sem introduzir JSON ou subprocessos no núcleo de domínio.
- 22 testes de CLI, 4 remotos, 7 de execução e 3 do serviço de fontes passaram; Clippy terminou sem warnings.
- Próximo passo: comparar o conteúdo do histórico remoto com o histórico local e consolidar a política de atualização do cache quando `--refresh` é usado em operações sequenciais.

## Checkpoint 2026-11-18 — política de refresh sequencial

- O cache Git foi validado em operações sequenciais: cada chamada com `refresh=true` força exatamente um novo clone.
- O cache sem `refresh` continua reutilizando o clone fresco; a política evita tanto dados obsoletos quanto clones duplicados dentro de uma mesma operação.
- O histórico remoto mantém o mesmo contrato estrutural do histórico local: referência, tipo `execution`, relatório e timestamp RFC3339.
- 22 testes de CLI, 5 remotos, 7 de execução e 3 do serviço de fontes passaram; Clippy terminou sem warnings.
- Próximo passo: executar a suíte completa e revisar os comandos remotos restantes antes de iniciar a próxima funcionalidade terminal.

## Checkpoint 2026-11-18 — falha de clone sem cache parcial

- `GitCache` agora remove o diretório de destino quando o cliente Git falha durante o clone.
- O teste usa um cliente que cria arquivos parciais e retorna erro; nenhuma pasta incompleta permanece disponível para uma tentativa futura.
- A política de `refresh` sequencial permanece inalterada: uma chamada, um clone; falha, limpeza e erro tipado para a camada superior.
- Próximo passo: revisar a matriz de comandos remotos e selecionar o próximo grupo terminal fora da camada de fontes/cache.

## Checkpoint 2026-11-18 — inspeção da configuração do repositório

- Adicionado `tko config show`, que lê a configuração do repositório atual e exibe o TOML persistido.
- `--json config show` serializa o mesmo objeto tipado para consumidores externos; JSON não é usado como transporte interno.
- O comando funciona após `init` e preserva a configuração UTF-8 já validada pelo `Repository`.
- Teste CLI cobre as saídas plain e JSON; Clippy permanece limpo.
- Próximo passo: mapear as operações mutáveis da configuração no Python e decidir quais pertencem ao perfil do repositório e quais são preferências globais.

## Checkpoint 2026-11-18 — separação entre configuração local e global

- A análise do Python confirmou que `config set` altera preferências globais (`diff_mode`, `images`, `editor` e `timeout`) em `settings.toml`, não o `repository.toml`.
- `config reset settings` e `config reset languages` também são globais; `config reset cache` atua no cache compartilhado do usuário.
- Fontes, autoria e URI pertencem ao perfil do repositório e já são tratados por `source add/set/remove`.
- Decisão: não misturar preferências globais no caso de uso de configuração do repositório; o `config show` recém-adicionado permanece explicitamente local.
- Próximo passo: criar um módulo de preferências globais UTF-8, com diretório injetável nos testes, antes de expor `config set/reset` na CLI.

## Checkpoint 2026-11-18 — armazenamento de preferências globais

- Criado `src/preferences.rs`, separado da configuração do repositório.
- `PreferencesStore` lê e grava `settings.toml` em diretório injetável, com defaults explícitos para diff, timeout, editor e imagens.
- A gravação é UTF-8 e atômica; `reset` recria os valores padrão sem depender do diretório pessoal real.
- Três testes cobrem defaults, roundtrip TOML e reset; a CLI ainda não expõe alteração global.
- Próximo passo: conectar `PreferencesStore` ao adaptador de execução e implementar `config set/reset` com opções validadas.

## Checkpoint 2026-11-18 — configuração global na CLI

- Adicionados `config set` e `config reset settings`.
- `config set` valida `--side/--down`, timeout positivo e imagens como `0|1`; editor, timeout e modo são persistidos no `settings.toml` global.
- `--json config set` retorna as preferências tipadas; a saída textual informa apenas o arquivo alterado.
- `TKO_CONFIG_DIR` permite testes isolados; em uso normal são respeitados `XDG_CONFIG_HOME` e `~/.config/tko`.
- 24 testes de CLI e 3 de preferências passaram; Clippy terminou sem warnings.
- Próximo passo: aplicar as preferências carregadas ao comando `run` e cobrir `config reset languages/cache` somente após modelar seus diretórios globais.

## Checkpoint 2026-11-18 — preferências aplicadas à execução

- O comando `run` agora carrega as preferências globais antes de executar.
- O timeout salvo é usado quando `--timeout` não é informado.
- O modo global `side/down` é usado quando nenhuma opção explícita foi passada; flags da CLI têm prioridade.
- Falhas de leitura das preferências não bloqueiam a execução: o adaptador usa os defaults tipados.
- 24 testes de CLI e 3 de preferências passaram; Clippy terminou sem warnings.
- Próximo passo: adicionar teste de precedência entre preferências globais e flags explícitas, depois modelar `config reset languages/cache`.

## Checkpoint 2026-11-18 — precedência das opções de execução

- A resolução de opções do `run` foi isolada em `effective_run_options`.
- Teste confirma que o timeout explícito substitui o global e que `--side/--down` substitui o modo persistido.
- Sem flags, o comando usa as preferências globais; o restante do fluxo permanece inalterado.
- Teste unitário do binário, 24 testes de CLI e 3 de preferências passaram; Clippy terminou sem warnings.
- Próximo passo: modelar os diretórios globais de linguagens e cache para implementar os alvos correspondentes de `config reset`.

## Checkpoint 2026-11-19 — resets globais delimitados

- `PreferencesStore` agora modela os caminhos globais de `programming-languages.toml` e `cache/`.
- `config reset languages` remove somente o arquivo global de linguagens; `config reset cache` remove somente o cache global.
- O teste confirma que artefatos não relacionados no mesmo diretório permanecem intactos.
- 4 testes de preferências passaram; os resets ainda não alteram configurações específicas de cada repositório.
- Próximo passo: decidir como o `run` deve consultar a configuração global de linguagens antes da configuração local, preservando a precedência documentada.

## Checkpoint 2026-11-19 — precedência da configuração de linguagens

- `LanguagesSettings::load_with_fallback` aplica defaults, arquivo global e arquivo local nessa ordem.
- Entradas locais substituem somente a linguagem correspondente; configurações globais das demais linguagens continuam disponíveis.
- O comando `run` passou a consultar essa composição antes de preparar o `SolverBuilder`.
- Teste cobre override seletivo de Python, preservação de TypeScript global e defaults de Go.
- Próximo passo: aplicar a mesma composição ao fluxo `source run` e documentar a precedência no contrato de configuração.

## Checkpoint 2026-11-19 — precedência aplicada ao `source run`

- O fluxo `source run` agora recebe `LanguagesSettings` já composta por defaults, arquivo global e arquivo local.
- A API anterior continua disponível e mantém o carregamento local para consumidores que não fornecem configuração explícita.
- O núcleo de execução permanece independente da localização do diretório global; o adaptador CLI resolve essa política antes da execução.
- Testes de execução, CLI e configuração passaram; Clippy terminou sem warnings.
- Próximo passo: adicionar um teste específico de `source run` com configuração global e override local, verificando o comando selecionado pelo `SolverBuilder`.

## Checkpoint 2026-11-19 — composição verificada pelo `SolverBuilder`

- O teste de `source run` usa `RecordingRunner` para verificar os comandos efetivamente enviados ao executor.
- O arquivo local substitui apenas `build_cmd` (`local-build`), enquanto `run_cmd` continua vindo da configuração global (`global-run`).
- A composição passou a ser por campo dentro da linguagem, não por substituição integral da entrada; isso evita perder valores globais não repetidos localmente.
- 3 testes de configuração e 8 testes de execução passaram; Clippy terminou sem warnings.
- Próximo passo: executar a suíte completa e revisar a documentação do contrato de precedência antes de avançar para `collect`/`build`.

## Checkpoint 2026-11-19 — checklist consolidado de integração

- Registrado [terminal-integration-checklist.md](terminal-integration-checklist.md) com o estado da arquitetura, configuração, comandos terminais, histórico, auditoria, build, collect, Git e distribuição.
- A sequência de trabalho ficou explícita e separa funcionalidades concluídas, parciais, pendentes e fora do escopo atual.
- O próximo marco operacional é executar a suíte completa e adicionar o teste específico de precedência global/local no `source run`.

## Checkpoint 2026-11-19 — suíte completa e configuração encerradas

- A suíte completa Rust passou, incluindo parsers, compatibilidade Python, CLI, configuração, execução, histórico, gráficos, fontes remotas e apresentação.
- `cargo clippy --locked --offline --all-targets -- -D warnings` terminou sem warnings.
- O teste específico de `source run` com configuração global/local foi adicionado e validou `build_cmd` local com `run_cmd` global.
- O checklist marcou essa etapa como concluída; `build`, `collect`, auditoria terminal e sincronização Git continuam pendentes.
- Próximo passo: iniciar o levantamento dos comandos Python de `build` e definir o primeiro caso de uso Rust de construção de índice.

## Checkpoint 2026-11-19 — contrato inicial de `build`

- Levantado o grupo Python `build` e separadas suas três responsabilidades: `task`, `index` e `download`.
- Registrado [build-contract.md](build-contract.md) com parâmetros, efeitos no disco, validações de segurança e ordem de implementação.
- Confirmado que `build index` é o primeiro caso de uso adequado: descoberta de tarefas, múltiplas fontes, escrita UTF-8 e alinhamento opcional.
- O checklist marcou o levantamento como em andamento; nenhuma implementação foi mascarada como concluída.
- Próximo passo: criar os modelos tipados de entrada de índice e tarefa materializada e portar os testes Python de `build index`.

## Checkpoint 2026-11-19 — núcleo inicial de `build index`

- Criado `src/index.rs` com `IndexEntry`, descoberta recursiva de tarefas por `README.md` e leitura de títulos Markdown.
- A descoberta é determinística e ignora `.git` e `.tko`; a renderização mantém UTF-8 e links relativos para `README.md`.
- Dois testes cobrem ordenação, títulos, seções de fonte e links do índice.
- O checklist marca a criação do núcleo de `build index` como em andamento; a CLI ainda não foi conectada.
- Próximo passo: alinhar o formato renderizado aos snapshots Python e adicionar suporte a múltiplas fontes no caso de uso de índice.

## Checkpoint 2026-11-19 — descoberta agregada de múltiplas fontes

- Adicionada `discover_sources`, que compõe várias raízes locais em um único conjunto de `IndexEntry`.
- A ordenação é estável por nome da fonte e caminho relativo, permitindo testes determinísticos e futura escrita de índice sem depender da ordem do sistema de arquivos.
- O núcleo continua sem efeitos de escrita e ainda não está conectado ao comando Clap; isso será feito depois da comparação com o formato Python.
- A suíte completa continua passando após a mudança.
- Próximo passo: comparar o texto renderizado com os snapshots Python e definir precisamente o comportamento de `--no-align` antes de conectar `build index` à CLI.

## Checkpoint 2026-11-19 — contrato visual do índice comparado ao Python

- Confirmado nos testes e no `IndexerMd`/`Renderer` Python que uma tarefa nova é materializada como `- [ ] \`eval=diff ...\` [Título](fonte/caminho/README.md)`; a chave `@caminho` é uma convenção de seleção, não parte da linha gerada.
- Confirmado que `--no-align` apenas remove espaços de preenchimento dos campos; não remove campos, título ou link.
- Registrada essa diferença em `build-contract.md`; o renderer Rust atual ainda é deliberadamente um núcleo de descoberta e precisa evoluir para um modelo de linha que preserve entradas existentes.
- Próximo passo: implementar o modelo/parser de linhas Markdown e o renderer alinhado, cobrindo os casos Python de múltiplas fontes, `--no-align` e remoção confirmada de alvos locais inválidos.

## Checkpoint 2026-11-19 — renderer tipado de linhas de tarefa

- Adicionado `IndexTask`, separado de `IndexEntry`, para representar marcador, campos, título e link sem serialização intermediária em JSON.
- Adicionadas `aligned_fields_width` e `IndexTask::render`, reproduzindo o alinhamento opcional dos campos usado pelo renderer Python.
- O teste cobre linha alinhada, linha compacta com `--no-align` e marcador concluído `[x]`.
- Testes do índice e Clippy passaram; o parser de linhas existentes e a escrita do arquivo ainda não foram conectados.
- Próximo passo: implementar o parser Markdown mínimo que preserve cabeçalho, quests e tarefas existentes, permitindo a integração segura do `build index`.

## Checkpoint 2026-11-21 — sincronização em memória do índice

- `IndexDocument::remove_missing_local_tasks` remove somente tarefas com link local cujo `README.md` não existe; links HTTP/HTTPS são preservados.
- `IndexDocument::merge_discovered` evita duplicatas por link, cria seções por fonte e insere novas tarefas com `eval=diff`.
- As operações não escrevem no disco e não solicitam confirmação, mantendo a decisão destrutiva na camada CLI.
- Teste cobre remoção seletiva, preservação de link remoto e inserção de nova fonte.
- Próximo passo: criar o serviço de aplicação que leia o índice, valide `--from`, aplique `--yes/--no-align` e escreva apenas após todas as validações.

## Checkpoint 2026-11-21 — `build index` conectado ao Clap

- Adicionado o grupo `build` com o subcomando `index`.
- A CLI aceita `INDEX`, múltiplos `--from`, `--yes/-y` e `--no-align`.
- `--json` retorna o relatório tipado; o modo terminal retorna resumo textual em inglês.
- Testes de CLI cobrem inserção de fonte, relatório JSON e remoção de entrada inválida com `--yes`.
- Próximo passo: portar `--save`/`--load` e o fluxo interativo de confirmação do Python, ou registrar formalmente essas opções como pendentes antes de avançar para `build download`.

## Checkpoint 2026-11-21 — sincronização de títulos em `build index`

- Implementados `--save` e `--load`, mutuamente exclusivos no Clap.
- `--load` copia o primeiro título Markdown local para a linha do índice; `--save` atualiza o primeiro título do README, respeitando front matter simples.
- Links remotos são ignorados nessa sincronização.
- O relatório agora separa `added`, `removed`, `title_changes` e `changed`.
- Próximo passo: portar o fluxo interativo sem `--yes` ou avançar para `build download`, mantendo essa confirmação fora do núcleo.

## Checkpoint 2026-12-18 — confirmação segura de entradas inválidas

- A CLI agora conta entradas locais quebradas antes da execução.
- Em terminal interativo, sem `--yes`, solicita confirmação explícita; em execução não interativa preserva as entradas.
- O núcleo continua sem entrada/saída interativa e pode ser usado por testes, web ou automações.
- Próximo passo: iniciar `build download`, incluindo comentários de origem e materialização segura de atividades remotas.

## Checkpoint 2026-11-19 — parser Markdown mínimo do índice

- Adicionados `IndexDocument` e `IndexLine` para distinguir tarefas reconhecidas de linhas Markdown preservadas literalmente.
- O parser reconhece marcador `[ ]`/`[x]`, campos entre crases, título e link; linhas desconhecidas não são descartadas nem convertidas.
- `to_text` mantém UTF-8, ordem e newline final, permitindo uma futura atualização sem reformatar o conteúdo que o Rust ainda não entende.
- Teste cobre cabeçalho, seção, tarefa e texto livre com round-trip exato.
- Próximo passo: usar o documento parseado para detectar/remover entradas locais inválidas com `--yes` e inserir tarefas descobertas por fonte.

## Checkpoint 2026-11-21 — serviço de aplicação de `build index`

- Adicionado `application::index::build_index`, que valida fontes, lê UTF-8, aplica remoção opcional, descobre tarefas e grava somente quando o conteúdo muda.
- A gravação usa arquivo temporário e rename; não há escrita parcial do índice em caso de erro de validação.
- O serviço retorna relatório tipado com `added`, `removed` e `changed`, sem imprimir nem depender do Clap.
- Teste cobre escrita após merge e rejeição de fonte inexistente.
- Próximo passo: conectar esse serviço ao subcomando Clap `build index`, traduzindo caminhos relativos, `--yes`, `--no-align` e mensagens de relatório.

## Checkpoint — `build download`

- Implementado o comando `build download INDEX [PATH...] [--replace]` com resolução GitHub pelo cache existente.
- A materialização copia arquivos da atividade, preserva a origem no índice e rejeita travessia e destinos duplicados.
- A substituição usa uma cópia temporária e backup durante a troca. Links simbólicos no destino são rejeitados.
- Testes com Git simulado cobrem cópia, reexecução, substituição e caminhos inválidos.
- Próximo passo: ampliar compatibilidade de comentários legados e testar falhas durante a materialização em lote, antes de `build task`.
## Checkpoint — compatibilidade de `build download`

- Aceita comentários de origem `source:` e `source=` e normaliza a saída.
- Cada download concluído é registrado no índice antes do próximo, preservando o progresso em caso de falha posterior.
- Testes de download, suíte completa e Clippy passaram.
- Próximo passo: revisar a consistência dos caminhos e a recuperação de falhas de escrita antes de migrar `build task`.

## Checkpoint — XP e resultados no catálogo compartilhado

- O catálogo lê `args` e `expr` do front matter e avalia fórmulas numéricas com operadores aritméticos. Tarefas sem avaliação não recebem XP.
- O serviço carrega o resultado da última execução para tarefas automáticas e da última autoavaliação para tarefas manuais. O indicador de feedback vem da autoavaliação.
- O tempo é reconstruído a partir dos eventos da tarefa, desconsiderando intervalos de 30 minutos ou mais.
- Testes cobrem fórmulas, erros, histórico JSONL e eventos legados. O leitor de front matter cobre listas simples e expressões em uma linha.
- Próximo passo: comparar índices reais com o Python, incluindo filtros por linguagem e diferenças de tempo entre tarefas.

## Checkpoint — comparação de índices reais

- Cópias temporárias dos índices FUP, POO e ED foram executadas com as duas CLIs sem cor, sem histórico local e com todos os itens visíveis.
- As saídas de `repo list --all` e `repo list --all --quest` coincidiram integralmente nos três índices, com 213, 56 e 92 linhas de tarefas, respectivamente.
- Corrigidos o reconhecimento de `args :` no front matter e de títulos com colchetes.
- O filtro de quests respeita `profile.language` e `preferences.lang`, incluindo marcadores legados. `--downloaded` procura arquivos da linguagem selecionada.
- O tempo deixa de acumular intervalos entre tarefas da mesma fonte. A reconstrução entre fontes e a paridade de históricos reais ainda precisam de validação.
- Próximo passo: comparar saídas coloridas e históricos reais anonimizados, incluindo múltiplas fontes.

## Checkpoint — cores ANSI de `repo list`

- Capturadas as saídas Python e Rust em pseudoterminal com cores habilitadas.
- FUP, POO e ED tiveram igualdade byte a byte, incluindo escapes ANSI, para `repo list --all` e `repo list --all --quest`.
- Os índices foram copiados para diretórios temporários sem histórico local. A comparação não cobre ainda estados de progresso coloridos.
- Próximo passo: validar ANSI com progresso, tempo e tarefas externas materializadas.

## Checkpoint — progresso colorido e migração de logs

- Comparação em pseudoterminal com histórico sintético migrado confirmou os mesmos textos, percentuais, tempos, cores e escapes ANSI para tarefas automáticas e manuais, com feedback e fixação.
- Corrigida a migração de logs legados que descartava eventos posteriores da mesma tarefa. A reexecução continua evitando duplicações.
- Símbolos de materialização externa têm teste de regressão. A comparação completa de fontes Git externas permanece pendente.
- Suíte Rust e Clippy passaram.
- Próximo passo: validar fontes Git externas e históricos de múltiplas fontes contra o Python.

## Checkpoint — workspace, tarefas e sessão

- `WorkspaceService` agrega catálogos das fontes e resolve referências semânticas. `repo list` consome o serviço.
- `TaskService` resolve pastas, materializa tarefas externas com arquivos associados e executa casos com runner e observador injetáveis, registrando o resultado na referência da tarefa.
- `SessionState` controla seleção, abertura, retorno e último relatório. Descarta seleção inválida após recarregar o catálogo e rejeita resultados de outra tarefa.
- Testes cobrem múltiplas fontes, download com Git simulado, execução observável e persistência. Suíte e Clippy passaram.
- A sessão ainda é síncrona e em memória. A auditoria contínua e a integração com o servidor web permanecem pendentes.
- Próximo passo: integrar os comandos de tarefa ao serviço e validar o fluxo completo de seleção, execução e retorno.

## Checkpoint — integração de task down

- O comando usa TaskService para referências reconhecidas sem destino explícito, incluindo materialização de pastas externas.
- Destinos explícitos e referências fora do catálogo preservam o fluxo anterior.
- Suíte completa e Clippy passaram.
- Próximo passo: conectar consulta e execução por tarefa ao fluxo de sessão, preservando a CLI existente.

## Checkpoint — execução pela sessão

- A sessão consulta a tarefa ativa e executa pelo TaskService com observador injetável.
- O relatório fica associado à tarefa ativa e é limpo ao voltar ao catálogo.
- Testes cobrem execução, persistência e rejeição de execução sem tarefa ativa.
- Suíte completa e Clippy passaram.
- Próximo passo: expor o fluxo de sessão por um adaptador HTTP local para o futuro navegador.

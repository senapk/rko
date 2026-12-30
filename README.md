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
- [Matriz de comandos, opções e efeitos da CLI](docs/migration/cli-matrix.md)
- [Estado da CLI](docs/migration/cli-status.md)
- [Compatibilidade com repositórios antigos](docs/migration/legacy-repository-compatibility.md)
- [Contrato inicial de repositório local](tests/compat/repository-contract.md)

Código, documentação, ferramentas, fixtures e evidências deste projeto ficam neste diretório. O clone Python é a referência; não é destino da implementação.

## Instalação e atualização

Use o mesmo comando para instalar ou atualizar o `rko` no Linux e no macOS.

```bash
curl -fsSL https://github.com/senapk/rko/releases/latest/download/install.sh | bash
```

O instalador verifica o checksum e coloca o binário em `~/.local/bin/rko`. Use `RKO_INSTALL_DIR` para alterar o destino ou troque `bash` por `bash -s -- v0.1.14` para selecionar uma versão específica. A pasta de instalação precisa estar no `PATH` para chamar `rko` diretamente.

Em uma execução interativa, o RKO verifica a release no máximo uma vez por dia. Se houver uma versão nova, oferece a atualização antes de executar o comando. `Enter` continua sem atualizar; `s` ignora aquela versão. Use `rko --offline ...` para pular a consulta de versão e evitar atualização de caches remotos.

No Windows, use o instalador PowerShell depois que uma release incluir os binários `rko.exe`:

```powershell
irm https://github.com/senapk/rko/releases/latest/download/install.ps1 | iex
```

O script verifica o checksum e instala ou atualiza o executável em `%LOCALAPPDATA%\rko\bin`. Use `RKO_INSTALL_DIR` para alterar o destino. Adicione a pasta de instalação ao `PATH` para chamar `rko` diretamente.

O workflow de release publica o instalador e os binários quando uma tag como `v0.1.14`, correspondente à versão do Cargo, é enviada ao GitHub. Em um checkout local, também é possível compilar e instalar com `cargo install --path . --locked --bin rko`.

Para atualizar ou remover uma instalação feita pelos instaladores Bash ou PowerShell, use `rko app update` ou `rko app uninstall`. O comando de remoção pede confirmação; `rko app uninstall --yes` pula a pergunta. Os dois comandos exigem uma instalação gerenciada. Instalações feitas com Cargo devem ser atualizadas com `cargo install --path . --locked --bin rko` dentro do clone do projeto e removidas com `cargo uninstall tko`.

## TUI de navegação

Execute `rko tui` dentro de um repositório TKO.

| Atalho | Ação |
| --- | --- |
| `G` | Abrir Graph |
| `L` | Abrir Log |
| `P` | Abrir Preview |
| `S` | Mostrar ou ocultar as estatísticas |
| `T` | Abrir o timeline da atividade selecionada |
| `x` | Fechar a aba visível |
| `Ctrl+P` | Abrir a paleta de comandos |
| `l` | Trocar a linguagem de programação do repositório |
| `[` / `]` | Recolher ou expandir todas as quests |
| `Tab` / `Shift+Tab` | Percorrer o foco nos dois sentidos |
| `↑` / `↓` | Navegar na árvore ou rolar a aba em foco |
| `/` | Buscar na árvore |
| `q` | Sair |

Ao voltar o foco para a árvore, a última aba continua visível. Fechar todas as abas expande a árvore. Na aba Graph, clique nos controles para alternar entre diário e matriz ou entre execução e tempo. Os modos são preservados ao trocar de aba.

## Executar o primeiro fluxo Rust

```sh
cargo run --locked --offline --bin rko -- debug parse-tio tests/compat/fixtures/tio/basic.tio
cargo test --locked --offline
```

A CLI Rust cobre workspace local, TUI/Web, execução, fontes, tarefas, auditoria, perfil, Git, coleta, build, testes e ferramentas. Os comandos `debug` servem para diagnóstico e comparação de compatibilidade. Veja a [matriz completa da CLI](docs/migration/cli-matrix.md) e o [checklist de paridade](docs/migration/terminal-integration-checklist.md) para opções, efeitos e diferenças ainda abertas. O binário executa sem Python; a comparação com a referência usa ferramentas de compatibilidade e fixtures.

### Ativação de tarefas na TUI

Na árvore, `Enter` expande ou recolhe uma quest. Em uma tarefa externa ainda ausente, baixa a atividade e continua a abertura. Para tarefas avaliáveis sem solução no idioma configurado, cria `src/<idioma>/draft.<ext>` sem sobrescrever arquivos. Com uma solução disponível, abre o Tester e executa os casos. No Tester, use as setas para selecionar um caso, `r` para repetir e `Esc` para voltar.

## Auditoria de arquivos

O Tester registra a solução local no histórico da atividade. Configure a captura contínua com `rko repo audit on|off|status`; o watcher funciona enquanto a TUI ou a Web está aberta. A captura pontual é uma ferramenta de diagnóstico:

```bash
rko debug audit capture labs@motoca src/py/draft.py
```

Execução, watcher e captura de diagnóstico acrescentam seus eventos ao mesmo `events.jsonl`, com tipos distintos. Os conteúdos ficam em `files/` no histórico da atividade e versões consecutivas idênticas são reaproveitadas.

Para extrair todas as versões de um arquivo JSONL, use `rko tool unpack`. Sem `--output`, o comando cria uma pasta temporária e imprime o caminho. Com a opção, ele cria a pasta indicada.

```bash
rko tool unpack .tko/history/labs/motoca/files/src/py/draft.py.jsonl --output versoes-motoca
```

## Perfil vinculado

Vincule o workspace ao perfil publicado pelo professor. O RKO mantém `labs` como fonte local do aluno, aplica as fontes Git, linguagem e configuração de auditoria publicadas e preserva as preferências e o estado locais:

```bash
rko init ./workspace --profile https://github.com/curso/tarefas
rko repo profile link https://github.com/curso/tarefas
rko repo profile status
rko repo profile update
rko repo profile unlink
```

O perfil é verificado ao carregar a configuração quando o intervalo venceu (60 minutos por padrão). Se uma atualização automática falhar, o RKO continua com o último perfil válido.

Veja o [guia do professor para criar um repositório de turma no GitHub](docs/guia-professor-github.md), adicionar atividades locais e remotas e publicar o perfil para os alunos.

Use `rko tool timeline` para navegar pelas versões no terminal. No `rko tui`, selecione uma atividade e pressione `T` ou escolha **View: Timeline** na paleta; o timeline mostra somente os arquivos daquela atividade. Digite para filtrar, use as setas para avançar entre versões e PgUp ou PgDn para rolar o preview. A versão anterior aparece à esquerda e a nova à direita. `1` seleciona o modo Diff, com 10 linhas de contexto; `2` seleciona Completo, com o arquivo inteiro. Passe um arquivo JSONL ou uma pasta para limitar a busca. A ação **View: Statistics** e o atalho `S` alternam a exibição conjunta do tempo em azul e dos contadores `V000 A000` na tasktree.

## Git para alunos

`rko git sync` conduz a sincronização do repositório: mostra as alterações, pergunta se deve salvá-las em um commit, recebe atualizações do curso, combina mudanças quando necessário e envia os commits. Se houver conflito, lista os arquivos e explica como continuar.

`rko git reset-to-remote <pastas...>` restaura uma ou mais cópias a partir do remoto. Essa ação apaga alterações locais e arquivos não rastreados. `--threads` define quantas pastas são processadas ao mesmo tempo.

O mapa de estados do fluxo e os critérios usados para retomar merges estão em [git-sync-state-machine.md](docs/migration/git-sync-state-machine.md).

## HTML de atividades

O RKO gera o HTML da atividade a partir do Markdown. Blocos de código com a linguagem `mermaid`, incluindo diagramas de classes, são renderizados como SVG dentro do HTML, sem runtime externo do Mermaid no navegador. Para gerar um arquivo manualmente:

```bash
rko tool html labs/motoca/README.md public/motoca.html
rko tool html labs/motoca/README.md public/motoca-autocontido.html --mode self-contained
```

O modo padrão, `indexed`, mantém imagens e links locais como arquivos e ajusta os caminhos relativos à pasta do HTML. `self-contained` embute os arquivos locais no HTML. A renderização de fórmulas ainda carrega o MathJax por CDN.

## Rebase de links Markdown

`rko tool rebase` ajusta links de Markdown para um novo local. Aceita um arquivo local, uma fonte configurada como `@alias` ou URL HTTPS GitHub nos formatos `blob` e `raw`:

```bash
rko tool rebase labs/README.md --output public/README.md
rko tool rebase @algoritmos --output public/algoritmos.md
rko tool rebase https://github.com/curso/atividades/blob/main/README.md --output public/README.md
```

Para URLs remotas, imagens apontam para o conteúdo raw do GitHub, links de pastas para a visualização `tree`, e links de atividades viram caminhos locais com comentário `source` para permitir `rko build download`.

## Catálogo no navegador

`rko web [pasta]` inicia um servidor em `http://127.0.0.1:8765/`. Abra esse endereço no navegador para buscar tarefas, expandir quests e consultar progresso, autoavaliação e tempo. Use `--port` para escolher outra porta e `Ctrl+C` para encerrar o servidor.

No catálogo web, use **Linguagem** para trocar o idioma dos rascunhos e das soluções. A seleção é compartilhada com a TUI.

No servidor local, **Baixar** traz uma atividade externa para o repositório. **Autoavaliar** abre o formulário ao lado da tarefa quando seus arquivos estão disponíveis.

Para exportar uma captura do catálogo em HTML, use `rko web [pasta] --output rko-web.html`.

Em uma atividade de código disponível, **Executar** abre o Tester no navegador. Em **Testes**, selecione um caso para consultar o diff ou fixe o caso para executar só ele. Em **Execução livre**, escreva no campo de entrada ou digite diretamente no painel de saída. O servidor usa um pseudoterminal no Linux, no macOS e no Windows com ConPTY, e mantém uma execução ativa por vez.

# Checklist de paridade e funcionalidades pendentes do RKO

Atualizado em 2026-12-25. Este documento acompanha o estado atual do código Rust e lista o trabalho que falta para aproximar os fluxos do TKO Python. Itens marcados como intencionais não são backlog.

Legenda: `[x]` concluído · `[-]` em andamento/parcial · `[ ]` pendente · `[外]` fora do escopo atual.

## 1. Núcleo e contratos

- [x] Separar domínio, execução e apresentação.
- [x] Modelar casos, relatórios, erros tipados e códigos de saída.
- [x] Injetar `CommandRunner` no executor e no `SolverBuilder`.
- [x] Injetar `GitClient` no cache e no `SourceResolver`.
- [x] Manter JSON somente na fronteira externa.
- [x] Fixar UTF-8 como codificação padrão.
- [x] Fixar histórico JSONL com timestamp RFC3339.
- [ ] Extrair os casos de uso que ainda estão em `src/bin/rko.rs`.
- [ ] Consolidar um contexto único de execução/configuração.
- [ ] Revisar todos os erros para mensagem plain, JSON e código de saída.

## 2. Configuração

- [x] Ler/gravar `repository.toml` em UTF-8.
- [x] Separar `settings.toml` global do repositório.
- [x] Implementar `config show`.
- [x] Implementar `config set`.
- [x] Implementar `config reset settings`.
- [x] Implementar `config reset languages`.
- [x] Implementar `config reset cache`.
- [x] Aplicar precedência defaults → global → local → CLI.
- [x] Aplicar precedência ao `run` e ao `repo source run`.
- [ ] Definir migração de configurações YAML legadas.
- [ ] Definir geração de arquivo-modelo de linguagens após reset.

## 3. Repositórios, fontes e cache

- [x] `init`, `tui` e descoberta da raiz.
- [x] `repo source list/add/set/remove`.
- [x] `repo source elements/cases/select`.
- [x] `repo source download` e `task down`.
- [x] Fontes locais e GitHub.
- [x] Cache, `--refresh` e limpeza após clone parcial.
- [x] Materialização em destinos explícitos e aninhados.
- [x] `repo list`, incluindo `--downloaded`, `--quest` e `--refresh`.
- [ ] Validar locks e concorrência do cache.
- [ ] Definir recuperação para cache corrompido ou interrupção de processo.

## 4. Execução e apresentação

- [x] `run` com compilação, execução, timeout e avaliação.
- [x] `repo source run` local e remoto.
- [x] Opções `-w/--width`, `--all`, `--side` e `--down`.
- [x] Executor observável por eventos tipados.
- [x] Apresentação plain, ANSI e JSON.
- [x] Diferenças `down` e `side` iniciais.
- [x] Gráfico local e histórico de execução.
- [x] Preferências globais de timeout e modo de diff.
- [x] `run --index`, `--language`, `--filter`, `--eval`, `--compact` e `--none`, com alvos explícitos múltiplos e autodescoberta por linguagem.
- [ ] Comparar snapshots Rust/Python reais de `run`.
- [x] Comparar a apresentação dos diff builders com fixtures Python: cores, larguras estreitas, linhas ausentes/extras e erro de execução.
- [x] Adicionar teste específico da composição global/local no `repo source run`.

## 5. Histórico e auditoria

- [x] Histórico JSONL particionado e leitura tipada.
- [x] Migração de CSV, logs KV, `track.jsonl` e `run.json`.
- [x] Registro de execução remota.
- [x] Captura pontual de diagnóstico por `debug audit capture` e captura da solução em execuções do Tester.
- [x] Histórico por arquivo com full gzip/Base64, diffs JSONL e snapshots completos periódicos.
- [x] `tool timeline` e `tool unpack` para histórico JSONL, incluindo versões legadas full/diff.
- [x] Contagem de versões de execução e auditoria por arquivo.
- [x] Iniciar watcher persistente na TUI/Web quando a auditoria contínua está habilitada (`repo audit on|off|status`, intervalo configurável).
- [x] Aplicar fontes, linguagem e configurações de auditoria publicadas no perfil vinculado.
- [x] Ler históricos antigos de patch `.json` do Python em `tool unpack` e `tool timeline`.
- [x] Validar capturas concorrentes de processos distintos: uma versão por conteúdo, JSONL e checkpoint coerentes, histórico corrompido preservado; cobrir recuperação de checkpoint inválido, append sem checkpoint e linha JSONL incompleta.
- [x] Importar `.tko/track/<source>/<task>/track.csv` legado, deduplicar contra histórico existente e preservar o CSV de origem; ver [validação em cópia real](legacy-repository-compatibility.md).

## 6. Tarefas e índices

- [x] `task show`.
- [x] `task check`.
- [x] `task down`.
- [x] `build index` e `build download`.
- [x] Gráfico de tarefa com referência explícita ou inferida.
- [x] Implementar `build task` com `--check`, `--brief`, `--moodle` e `--erase`, incluindo precedência de `starter/<lang>` sobre filtro de `src/<lang>`.
- [x] Validar `build task` com a atividade real Motoca: ler `#TEST_CASE` do README e gerar `tests.vpl` byte a byte igual ao Python; diretório ausente em `links` produz seção vazia.
- [x] Validar em tarefa temporária a precedência de `starter/<lang>`, o filtro de `src/<lang>` e arquivos de linguagem criados por `local.sh` antes do `mdpp`.
- [ ] Fechar diferenças de seleção de tarefas em relação ao `task_selector` Python.
- [ ] Comparar sincronização de índices com casos reais do `index sync`/`index pull` Python.
- [x] Implementar a visualização da atividade na Web, renderizando README Markdown e assets ao abrir a tarefa.
- [x] Abrir o `README.md` da atividade junto aos arquivos Markdown de `src/<linguagem>/` ao usar View files no Tester da TUI e Web, além dos arquivos de código relevantes.
- [ ] Cobrir edição e rebase de links relativos dos assets da atividade.

## 7. Build e ferramentas

- [x] `build index` sincroniza índice Markdown com fontes locais.
- [x] `build download` materializa atividades do índice.
- [x] `tool timeline` substitui a navegação de histórico feita pelo `fzf`.
- [x] Implementar `tests list` reutilizando descoberta e deduplicação do loader.
- [x] Implementar `tests convert` para TOML, TIO, VPL/cases e pares de arquivos, com padrões, ordenação, numeração e remoção de rótulos.
- [x] Implementar `tests update-outputs` com prévia, timeout, preservação do TOML e gravação somente após todas as execuções passarem.
- [x] Portar `tool mdpp`, `diff`, `rebase` local e remoto (`@alias`, GitHub blob/raw URL) e `filter`; renomear `older` para `newest`.
- [x] Comparar a apresentação de `diff` com fixtures dos builders Python, incluindo cores, larguras estreitas, linhas ausentes/extras e erro de execução.
- [x] Portar `tool html` para gerar HTML de Markdown nos modos indexado e autocontido.
- [x] Comparar `build index` com o Python: títulos, alinhamento padrão, `--no-align`, `--yes` para links inválidos e inserção de título depois do front matter.
- [x] Completar paridade de `build index` para remoção de duplicatas, metadados de quests e avisos sobre avaliação/testes.

## 8. Collect e relatórios

- [x] Portar `collect repo` para resumo, histórico, log e estrutura do catálogo em JSON.
- [x] Implementar `collect tasks PATH... --csv ARQUIVO` com uma linha por aluno/tarefa e colunas TSV para planilhas.
- [x] Informar repositórios ausentes ou inválidos no relatório de exportação sem interromper os demais alunos.
- [x] Gerar o gráfico diário em `collect repo --daily`, com largura e altura configuráveis.
- [x] Implementar `collect skills` com XP obtido/disponível por `tag` e `xpgoal`; a implementação Python equivalente não grava o CSV informado.
- [x] Reproduzir agrupamento de sessões com corte de 30 minutos e coletar dados de feedback (`rate`, `study`, `boss`, `self`) do evento mais recente.
- [x] Renderizar resumo tabular no terminal e testar escaping de tab, aspas e quebra de linha no TSV.

## 9. Perfis vinculados

- [x] Implementar `repo profile link`, `status`, `update` e `unlink`.
- [x] Atualizar configuração local a partir do perfil publicado preservando tabelas locais de preferências e estado.
- [x] Aplicar campos de auditoria publicados pelo professor.
- [x] Testar perfil inválido e preservação da última configuração válida em falha de atualização.
- [ ] Ampliar cobertura de falhas reais de clone/pull e vínculos em branches diferentes.

## 10. Git de sincronização dos alunos

- Grafo de estados: [git-sync-state-machine.md](git-sync-state-machine.md).
- [x] Implementar fluxo guiado `git sync` com validação, commit opcional, fetch, fast-forward/merge, push e retomada de merge pendente.
- [x] Orientar resolução manual `ours/theirs` quando houver conflitos.
- [x] Manter logs de sincronização em configuração global, fora do repositório do aluno.
- [x] Implementar `git reset-to-remote` para várias pastas com limite de workers.
- [x] Documentar o grafo de estados de sincronização e verificar arquivos ainda conflitantes ao retomar.
- [x] Testar merge com vários conflitos, marcadores ainda staged, retomada após resolução e recuperação de commit local depois de falha de fetch em remoto Git local.

## 11. Execução e CLI

- [ ] Comparar o contrato de `run` com Python para `--index`, `--language`, `--filter`, `--eval`, `--compact` e `--none`.
- [x] Alinhar autodescoberta e ordenação de alvos de `run` com o resolvedor Python; cobrir precedência de pastas, arquivos privados, escopo de diretório e ordem dos formatos.
- [x] Gerar matriz final de comandos/opções/saída/erro/efeitos ([referência da CLI](cli-matrix.md)).
- [ ] Testar todos os comandos em terminal redirecionado e interativo.
- [x] Fornecer instaladores Bash e PowerShell que instalam ou substituem o binário existente.
- [x] Adicionar `rko app uninstall` e `rko app update` para binários dos instaladores Bash/PowerShell; preservar configuração, cache e arquivos dos repositórios, e orientar atualizações/remoções do Cargo para os comandos do Cargo.
- [x] Testar uma cópia real de repositório antigo sem alterar a origem.
- [x] Documentar compatibilidade, limitações observadas e rollback ([relatório](legacy-repository-compatibility.md)).

## 12. Web

- [x] Servidor local com catálogo, feedback, download/delete, Tester e execução livre.
- [x] Timeline de arquivos no navegador.
- [x] Abrir a atividade renderizada em HTML a partir do Markdown e assets locais.
- [ ] Adicionar testes HTTP para visualizar atividades e os fluxos restantes do catálogo.

## 13. Diferenças intencionais

- [外] Interface Textual Python: substituída pelas interfaces Ratatui e Web do RKO.
- [外] `fzf`: removido; timeline e seleção têm implementação Rust própria.
- [外] `Delta`: não é dependência do RKO; as comparações usam implementação própria e Git diff.
- [外] Tradução de interface Python: o RKO mantém inglês fixo conforme a decisão `0006`.
- [外] Notificações de auditoria Python: não fazem parte das interfaces Rust atuais.

## Próxima sequência executável

1. Comparar efeitos e saídas das opções `run --index`, `--language`, `--filter`, `--eval`, `--compact` e `--none` com o Python.
2. Validar a CLI em modo interativo e com entrada/saída redirecionada.

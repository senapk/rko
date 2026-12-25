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
- [x] Aplicar precedência ao `run` e ao `source run`.
- [ ] Definir migração de configurações YAML legadas.
- [ ] Definir geração de arquivo-modelo de linguagens após reset.

## 3. Repositórios, fontes e cache

- [x] `init`, `tui` e descoberta da raiz.
- [x] `source list/add/set/remove`.
- [x] `source elements/cases/select`.
- [x] `source download` e `task down`.
- [x] Fontes locais e GitHub.
- [x] Cache, `--refresh` e limpeza após clone parcial.
- [x] Materialização em destinos explícitos e aninhados.
- [x] `repo list`, incluindo `--downloaded`, `--quest` e `--refresh`.
- [ ] Validar locks e concorrência do cache.
- [ ] Definir recuperação para cache corrompido ou interrupção de processo.

## 4. Execução e apresentação

- [x] `run` com compilação, execução, timeout e avaliação.
- [x] `source run` local e remoto.
- [x] Opções `-w/--width`, `--all`, `--side` e `--down`.
- [x] Executor observável por eventos tipados.
- [x] Apresentação plain, ANSI e JSON.
- [x] Diferenças `down` e `side` iniciais.
- [x] Gráfico local e histórico de execução.
- [x] Preferências globais de timeout e modo de diff.
- [ ] Comparar snapshots Rust/Python reais de `run`.
- [ ] Completar equivalência visual dos diff builders.
- [x] Adicionar teste específico da composição global/local no `source run`.

## 5. Histórico e auditoria

- [x] Histórico JSONL particionado e leitura tipada.
- [x] Migração de CSV, logs KV, `track.jsonl` e `run.json`.
- [x] Registro de execução remota.
- [x] Captura pontual de diagnóstico por `debug audit capture` e captura da solução em execuções do Tester.
- [x] Histórico por arquivo com full gzip/Base64, diffs JSONL e snapshots completos periódicos.
- [x] `tool timeline` e `tool unpack` para histórico JSONL, incluindo versões legadas full/diff.
- [x] Contagem de versões de execução e auditoria por arquivo.
- [x] Iniciar watcher persistente na TUI/Web quando a auditoria contínua está habilitada (`repo audit on|off|status`, intervalo configurável).
- [ ] Aplicar configurações e filtros publicados no perfil vinculado.
- [ ] Ler históricos antigos de patch `.json` do Python.
- [ ] Cobrir falhas de retenção, conflito entre processos e recuperação após interrupção.

## 6. Tarefas e índices

- [x] `task show`.
- [x] `task check`.
- [x] `task down`.
- [x] `build index` e `build download`.
- [x] Gráfico de tarefa com referência explícita ou inferida.
- [ ] Implementar `task build` com `--check`, `--brief`, `--moodle` e `--erase`.
- [ ] Fechar diferenças de seleção e resolução de tarefas em relação ao `task_selector` Python.
- [ ] Comparar sincronização de índices com casos reais do `index sync`/`index pull` Python.
- [x] Implementar a visualização da atividade na Web, renderizando README Markdown e assets ao abrir a tarefa.
- [ ] Restaurar instruções extras por linguagem no fluxo de abrir arquivos: abrir o `README.md` da atividade junto aos arquivos Markdown em `src/<linguagem>/` (por exemplo, `src/py/*.md`), sem misturá-los à descrição comum da atividade. No Python antigo, `Opener.add_task_folder_to_open` faz isso via `DraftsFinderCached.load_source_files([".md"])`.
- [ ] Cobrir edição e rebase de links relativos dos assets da atividade.

## 7. Build e ferramentas

- [x] `build index` sincroniza índice Markdown com fontes locais.
- [x] `build download` materializa atividades do índice.
- [x] `tool timeline` substitui a navegação de histórico feita pelo `fzf`.
- [x] Implementar `tests list` reutilizando descoberta e deduplicação do loader.
- [x] Implementar `tests convert` para TOML, TIO, VPL/cases e pares de arquivos, com padrões, ordenação, numeração e remoção de rótulos.
- [x] Implementar `tests update-outputs` com prévia, timeout, preservação do TOML e gravação somente após todas as execuções passarem.
- [ ] Portar `tool mdpp`, `older`, `diff`, `rebase` e `filter`.
- [ ] Portar `tool html` para gerar HTML de uma atividade Markdown e seus assets, com saídas indexada e autocontida.
- [ ] Comparar as opções de `build index` com o Python, incluindo títulos, alinhamento e remoção de entradas inválidas.

## 8. Collect e relatórios

- [ ] Mapear os fluxos Python de coleta de tarefas, habilidades, jogos, resumos, histórico, logs e gráficos diários.
- [ ] Definir modelos e filtros dos relatórios no núcleo Rust.
- [ ] Implementar coleta de vários repositórios por aluno/tarefa.
- [ ] Implementar exportação JSON e CSV.
- [ ] Definir tratamento para repositórios ausentes, incompletos ou com histórico legado inválido.
- [ ] Criar saída terminal e formatos para integração com planilhas.

## 9. Perfis vinculados

- [ ] Implementar `repo profile link`, `status`, `update` e `unlink`.
- [ ] Atualizar configuração local a partir do perfil publicado sem substituir preferências locais indevidas.
- [ ] Aplicar campos de auditoria publicados pelo professor.
- [ ] Testar falhas de rede, perfil inválido e preservação da última configuração válida.

## 10. Git de sincronização dos alunos

- Grafo de estados: [git-sync-state-machine.md](git-sync-state-machine.md).
- [x] Implementar fluxo guiado `git sync` com validação, commit opcional, fetch, fast-forward/merge, push e retomada de merge pendente.
- [x] Orientar resolução manual `ours/theirs` quando houver conflitos.
- [x] Manter logs de sincronização em configuração global, fora do repositório do aluno.
- [x] Implementar `git reset-to-remote` para várias pastas com limite de workers.
- [x] Documentar o grafo de estados de sincronização e verificar arquivos ainda conflitantes ao retomar.
- [ ] Ampliar a cobertura automatizada para conflitos, recuperação e falhas de rede.

## 11. Execução e CLI

- [ ] Comparar o contrato de `run` com Python para `--index`, `--language`, `--filter`, `--eval`, `--compact` e `--none`.
- [ ] Fechar diferenças de seleção de alvos e autodescoberta entre `run` e o fluxo Python.
- [ ] Gerar matriz final de comandos/opções/saída/erro/efeitos.
- [ ] Testar todos os comandos em terminal redirecionado e interativo.
- [x] Fornecer instaladores Bash e PowerShell que instalam ou substituem o binário existente.
- [ ] Adicionar remoção gerenciada do RKO, equivalente ao `tko uninstall`.
- [ ] Testar cópias reais de repositórios antigos.
- [ ] Documentar compatibilidade, limitações e rollback.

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

1. Aplicar filtros e configurações publicados de auditoria ao perfil vinculado.
2. Restaurar a abertura conjunta do README da atividade e dos READMEs/instruções em `src/<linguagem>/`, seguindo o comportamento do `Opener` Python.
3. Implementar `task build` e fechar os contratos de `build index`.
4. Implementar perfis vinculados.
5. Portar `collect` e relatórios docentes.
6. Completar a cobertura de conflitos e recuperação do Git, validar em repositórios reais.
7. Completar as ferramentas CLI restantes e a remoção gerenciada do instalador.

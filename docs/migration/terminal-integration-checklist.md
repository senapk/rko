# Checklist de integração arquitetural e terminal

Legenda: `[x]` concluído · `[-]` em andamento/parcial · `[ ]` pendente · `[外]` fora do escopo atual.

## 1. Núcleo e contratos

- [x] Separar domínio, execução e apresentação.
- [x] Modelar casos, relatórios, erros tipados e códigos de saída.
- [x] Injetar `CommandRunner` no executor e no `SolverBuilder`.
- [x] Injetar `GitClient` no cache e no `SourceResolver`.
- [x] Manter JSON somente na fronteira externa.
- [x] Fixar UTF-8 como codificação padrão.
- [x] Fixar histórico JSONL com timestamp RFC3339.
- [ ] Extrair os casos de uso que ainda estão em `src/bin/tko.rs`.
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

- [x] `init`, `open` e descoberta da raiz.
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
- [x] Auditoria de rastreamento no núcleo.
- [ ] Conectar auditoria ao identificador semântico da tarefa.
- [ ] Criar comandos terminais de consulta e preview da auditoria.
- [ ] Integrar seleção de arquivos auditados com `fzf`.
- [ ] Validar retenção, conflitos e recuperação de auditoria.

## 6. Tarefas e índices

- [x] `task show`.
- [x] `task check`.
- [x] `task down`.
- [x] Gráfico de tarefa com referência explícita ou inferida.
- [ ] Seleção semântica por chave de tarefa.
- [ ] Abertura/edição de tarefa pelo terminal.
- [ ] Download completo de tarefa e assets.
- [ ] Construção e validação de índices.
- [ ] Equivalência dos comandos de testes de tarefa do Python.

## 7. Build e ferramentas

- [-] Mapear o comando `build` e separar `task`, `index` e `download`.
- [-] Criar modelos e descoberta inicial de `build index` (descoberta e múltiplas fontes concluídas; modelo de linha Markdown pendente).
- [ ] Migrar comando `build`.
- [ ] Separar build de solução e build de índice/material didático.
- [ ] Migrar conversão entre formatos.
- [ ] Migrar diff de arquivos.
- [ ] Migrar rebase de links.
- [ ] Registrar ferramentas externas ausentes sem mascarar falhas.

## 8. Collect e relatórios

- [ ] Mapear os 11 módulos Python de `collect`.
- [ ] Definir modelos de relatório no núcleo.
- [ ] Implementar coleta por repositório/aluno/tarefa.
- [ ] Implementar exportação JSON e CSV.
- [ ] Definir comportamento para repositórios incompletos.
- [ ] Criar presenters plain/ANSI dos relatórios.

## 9. Git de sincronização dos alunos

- [ ] Abstrair operações Git de aluno.
- [ ] Implementar commit/pull/merge/push.
- [ ] Implementar resolução `ours/theirs`.
- [ ] Manter logs locais fora do commit.
- [ ] Implementar reset para remoto.
- [ ] Cobrir conflitos e recuperação após interrupção.

## 10. CLI e distribuição

- [ ] Gerar matriz final comando/opções/saída/erro/efeitos.
- [ ] Fixar ajuda, versão e nomes públicos.
- [ ] Testar todos os comandos em terminal redirecionado e interativo.
- [ ] Validar instalação e atualização do binário.
- [ ] Testar cópias reais de repositórios antigos.
- [ ] Documentar compatibilidade, limitações e rollback.

## 11. Fora do escopo atual

- [外] TUI Textual original.
- [外] Widgets e navegação orientada a eventos da TUI.
- [外] GUI convertida diretamente para Rust.
- [ ] Camada web/browser futura, somente após estabilizar os casos de uso.

## Próxima sequência executável

1. Executar a suíte completa após as mudanças de configuração.
2. Adicionar o teste global/local específico de `source run`.
3. Extrair os casos de uso restantes da CLI.
4. Migrar tarefas, índices e `build`.
5. Migrar `collect`.
6. Completar auditoria terminal.
7. Implementar Git de sincronização dos alunos.
8. Gerar matriz final e validar repositórios antigos.

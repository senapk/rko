# Estado da CLI

Este é um resumo do estado atual da interface de linha de comando Rust. A sintaxe completa, os efeitos dos comandos e os limites conhecidos estão em [Matriz da CLI](cli-matrix.md).

| Área | Comandos Rust | Estado atual |
|---|---|---|
| Workspace | `init`, `tui`, `web`, `app update`, `app uninstall` | Implementados. TUI e Web carregam o repositório; `app update/uninstall` administram instalações reconhecidas pelos instaladores do RKO. |
| Repositórios e perfil | `repo list`, `repo audit`, `repo profile` | Implementados. Listagem de fontes/atividades, captura contínua e vínculo/atualização de perfil. |
| Fontes | `repo source list/add/set/remove/elements/cases/select/download/run` | Implementados para fontes locais e remotas configuradas; `select` oferece busca por consulta ou modo interativo. |
| Tarefas | `task show/down/check` | Implementados. O escopo de validação e seleção ainda tem diferenças a comparar com o `task_selector` Python. |
| Execução | `run`, `repo source run` | Implementados com timeout, seleção de linguagem/caso e opções de apresentação. A comparação final de resolução de alvos com Python continua pendente. |
| Build e testes | `build task/download/index`, `tests list/convert/update-outputs` | Implementados; há validações diferenciais já registradas no checklist. |
| Auditoria e coleta | `tool timeline/unpack`, `collect repo/tasks/skills`, `debug audit/history` | Implementados. `debug` concentra diagnósticos e migração legada. |
| Git | `git sync`, `git reset-to-remote` | Implementados. `sync` guia o fluxo; o reset remove mudanças locais e arquivos não rastreados. |
| Configuração | `config show/set/reset` | Implementados para preferências globais do RKO. |
| Ferramentas | `tool mdpp/newest/diff/rebase/filter/html` | Implementadas para os casos cobertos pelo contrato atual. |

As diferenças conhecidas e os próximos passos de paridade estão no [checklist de integração](terminal-integration-checklist.md). A presença de um comando na tabela não afirma que todas as combinações de entrada do Python foram reproduzidas.

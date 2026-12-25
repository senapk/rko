# Estado da CLI não interativa

Referência pública Python consultada em `src/tko/cli` e `cli_main.py`.
Os nomes Rust são os expostos por `rko --help`. A presença do comando não garante paridade de argumentos ou efeitos.

| Python | Rust | Estado |
|---|---|---|
| run | run | Parcial. Executa solução e casos com side/down/all/width; faltam index, language, filter, eval, compact, none e resolução flexível de alvos. |
| repo init | init | Parcial. Inicializa configuração básica; falta o subcomando repo init e opções de perfil/linguagem. |
| repo list | repo list | Implementado com all, downloaded e quest; validar fontes remotas e histórico real. |
| repo source | source | Parcial. CRUD disponível em nível raiz; seleção e download são extensões Rust. |
| repo profile / audit | — | Pendentes. |
| repo migrate | debug history migrate / migrate-legacy | Parcial. Migra histórico; falta migração completa de identidades e configuração. |
| task show / check / down | task show / check / down | Parcial. Consulta, verificação e download disponíveis; opções e semântica ainda divergem. |
| task build | — | Pendente. |
| build index / download | build index / download | Parcial. Fluxos básicos implementados. |
| build task | — | Pendente. |
| config set / list / reset | config set / show / reset | Parcial. Opções globais limitadas; faltam completion e audit. |
| tests list / convert / update-outputs | discover / parse-* | Parcial. Parsers disponíveis; comandos públicos e atualização de saídas pendentes. |
| collect tasks / skills / repo | — | Pendente. |
| git sync / reset-to-remote | — | Pendente. |
| tool mdpp / older / diff / rebase / filter / html | — | Pendente. |
| audit init / timeline / unpack | — | Pendente na CLI. |
| open | open | Apenas resolução de raiz no Rust; interface visual ainda não implementada. |

A suíte Rust passou com `cargo test --locked --offline`. O comando `init` cria um repositório básico. Os comandos de compatibilidade `parse-*` e `compat-*` são ferramentas internas.

## Ordem sugerida

1. Ajustar `repo init` e completar a resolução de alvos e opções de `run`.
2. Completar tarefas e fontes, incluindo download e seleção semântica.
3. Implementar coleta, auditoria e sincronização Git.
4. Completar ferramentas, migração e testes diferenciais de CLI.

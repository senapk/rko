# Decisão 0005 — Escopo da conversão: terminal primeiro

## Decisão

A migração Rust não portará a interface Textual do TKO Python. A primeira substituição deve cobrir as operações diretas de terminal e as interações opcionais com `fzf`.

## Incluído

- `tko run` e execução de soluções;
- inicialização e criação de repositórios;
- carregamento de repositório atual e remoto;
- listagem de tarefas, fontes e elementos disponíveis;
- download/materialização de tarefas e arquivos;
- configuração, fontes, tarefas e comandos de manutenção;
- seleção textual simples e integração com `fzf` quando disponível.

## Fora do escopo atual

- migração da GUI Textual;
- revisão interativa de repositórios pela interface Python;
- gráficos, painéis, navegação visual e componentes de terminal ricos.

Esses fluxos poderão ser substituídos posteriormente por uma interface browser, reutilizando os casos de uso Rust sem acoplar domínio e aplicação à apresentação.

## Direção para a interface do aluno

A interação visual do aluno será feita no navegador. `tko open [pasta]` deverá localizar o repositório, iniciar o servidor local e abrir a página correspondente. Os comandos diretos de terminal permanecem disponíveis e testáveis. Uma TUI em Ratatui fica fora do escopo atual. A implementação web será feita após estabilizar os casos de uso da CLI.

## Consequência arquitetural

Casos de uso, serviços de repositório, execução e seleção devem ser independentes da UI. A CLI terminal e o futuro backend browser consumirão as mesmas APIs.

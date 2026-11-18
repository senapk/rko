# Matriz de conversão da CLI terminal

| Grupo | Operações prioritárias | Dependências principais |
|---|---|---|
| Execução | `run` | loader, SolverBuilder, executor, relatório |
| Repositório | criar/inicializar, abrir/carregar, localizar raiz | paths, configuração; Git entra depois |
| Fontes | listar, adicionar, remover, selecionar | configuração persistente, URI remota |
| Tarefas | listar, filtrar, mostrar | índice de fontes, estado local |
| Download | baixar/materializar tarefas e arquivos | resolvedor remoto, filesystem, Git/HTTP |
| Configuração | ler, alterar, resetar | TOML UTF-8, diretório de usuário |
| Seleção | filtro textual e `fzf` opcional | entrada/saída terminal, nenhuma UI rica |

Textual e os fluxos visuais ficam explicitamente fora desta conversão. Cada grupo deve ser implementado como caso de uso independente da CLI, para permitir posterior consumo por um servidor browser.

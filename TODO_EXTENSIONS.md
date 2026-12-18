# Ideias para evoluir o TKO

Extensões propostas além da migração do comportamento Python. A ordem é indicativa. Itens ainda precisam de validação antes da implementação.

## Prioridade 1 — Turmas e avaliação por prazo

- [ ] Definir um perfil de turma simples com catálogos, atividades, abertura, prazo, fuso horário e política de auditoria.
- [ ] Permitir um catálogo padrão, catálogos próprios e combinação de fontes com identificadores estáveis.
- [ ] Consultar o histórico de atualizações da branch pela API de atividades do GitHub, com paginação.
- [ ] Selecionar a revisão pelo horário `pushed_at` e SHA `after`, respeitando o prazo de cada atividade.
- [ ] Avaliar apenas a pasta da atividade em diretório temporário e preservar o workspace do aluno.
- [ ] Registrar SHA, horário do push, prazo, testes e resultado para reprodução da avaliação.
- [ ] Definir tratamento de ausência de push, force push, exclusão de branch e histórico indisponível.
- [ ] Validar a retenção da API e planejar preservação das revisões pelo professor.
- [ ] Testar duas atividades com prazos diferentes no mesmo repositório semestral.

## Prioridade 2 — Administração pelo professor

- [ ] Integrar ou documentar o script `gh` de criação de repositórios privados por aluno a partir de template.
- [ ] Adicionar modo de simulação e operações idempotentes ao provisionamento.
- [ ] Configurar proteção da branch contra force push e exclusão quando o plano GitHub permitir.
- [ ] Verificar permissões efetivas e avisar sobre regras herdadas ou ausência de proteção.
- [ ] Criar relatório de provisionamento e falhas por aluno.
- [ ] Avaliar suporte a prorrogações individuais com registro explícito da política aplicada.

## Prioridade 3 — Experiência e análise

- [ ] Exibir atividades disponíveis e seus prazos na CLI.
- [ ] Definir publicação dos materiais na abertura quando houver necessidade de sigilo antecipado.
- [ ] Criar relatório de avaliação em lote por turma, com resultados e revisões selecionadas.
- [ ] Permitir análise opcional da evolução local registrada pela auditoria, inclusive após o prazo.
- [ ] Projetar a interface web do aluno como cliente dos serviços de domínio e aplicação.
- [ ] Fazer `tko open [pasta]` iniciar o servidor local e abrir o navegador no repositório selecionado.
- [ ] Implementar a tela Play como entrada de `tko open`, com navegação e download de atividades.
- [ ] Implementar painel lateral com abas para preview, gráficos e logs do projeto e das atividades.
- [ ] Implementar a tela Tester ao entrar em uma atividade, com todos os casos de teste e seus estados de aprovação ou falha.
- [ ] Mostrar no Tester entrada, saída esperada, saída obtida e diferenças destacadas, com visualização lado a lado ou vertical.
- [ ] Reutilizar os relatórios e o comparador da execução CLI no Tester.
- [ ] Definir ciclo de vida do servidor local, encerramento e comportamento quando a porta estiver ocupada.
- [ ] Vincular o servidor ao loopback por padrão e proteger operações locais contra requisições de outras origens.
- [ ] Testar os casos de uso diretamente e a integração HTTP separadamente.

## Interface do aluno

A interface principal de interação do aluno será o navegador, aberta por `tko open`. Os comandos diretos de terminal continuam disponíveis para automação, testes e uso opcional. Não está prevista uma TUI em Ratatui nesta etapa. O Rust atual de `open` apenas localiza e imprime a pasta do repositório; a abertura web permanece pendente.

O fluxo toma como referência o Python. `open` abre Play, onde o aluno navega pelas atividades e consulta as abas laterais. Ao entrar em uma atividade, Tester apresenta os casos e os resultados da execução. A navegação web deve reutilizar os casos de uso da CLI.

## Limites

A auditoria continua registrando o trabalho local integralmente. A seleção da entrega usa o histórico remoto do GitHub. O aluno pode continuar editando após o prazo. Consultas e permissões dependem da disponibilidade do GitHub.

O contexto da proposta está em [SEMESTER_REPOSITORY_AND_DEADLINES.md](SEMESTER_REPOSITORY_AND_DEADLINES.md). O checklist da conversão Python permanece em [terminal-integration-checklist.md](docs/migration/terminal-integration-checklist.md).

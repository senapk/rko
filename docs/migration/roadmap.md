# Guia de marcos da migração

Atualizado em 2026-11-17. Este documento define a sequência e os critérios de avanço. `progress.md` registra o estado real e as evidências; `plan.md` registra referência e princípios. Não estimar avanço pelo número de arquivos traduzidos.

## Checkpoint atual

- Referência: TKO 12.6.0, commit `66b1b77827146e0ab2091c75cad87b9f0061594d`.
- Cópia executável e gravável: `reference/tko-python`; comandos em `reference/README.md`.
- Inventário estático: 286 módulos e 1.058 dependências internas.
- Leitura manual: os 10 arquivos de loader foram revisados.
- CLI Python local executa; cinco testes de carregamento passaram.
- Linha de base classificada: 888 testes passaram; uma falha por esbuild indisponível e um timeout no encerramento asyncio da UI. Detalhes em baseline.md.
- M3 TIO concluído: modelo, parser e CLI mínima Rust; 31 cenários equivalentes à referência e 183 sondas adicionais aprovadas. M4 já validou VPL/cases, TOML com inclusões, CIO e Markdown; os contratos ficam em `tests/compat`.

**Próxima ação:** continuar M5 pela CLI terminal e iniciar os serviços de repositório/fontes. A GUI Textual está fora do escopo desta conversão; a futura interação visual será browser. M4 validou 31 TIO, 34 VPL, 46 TOML, 10 CIO, 6 Markdown, UTF-8 estrito, diretórios e descoberta. M1–M4 concluídos; limitações da linha de base estão em baseline.md.

## Sequência de marcos

| Marco | Resultado verificável | Depende de | Situação |
|---|---|---|---|
| M0 — Referência e ambiente | Python local executável, origem fixada e evidências acessíveis | — | Concluído |
| M1 — Linha de base e mapa útil | Testes classificados, comando limitado por tempo e fronteira inicial revisada | M0 | Concluído com limitações |
| M2 — Contratos e comparação | Fixtures TIO com saídas Python e comparação reproduzível | M1 para TIO | Concluído para TIO |
| M3 — Primeira entrega Rust | Carregar TIO por CLI e produzir casos equivalentes | M2 | Concluído para TIO |
| M4 — Carregamento completo | Demais formatos, inclusões e descoberta equivalentes | M3 | Concluído para o contrato atual |
| M5 — Execução de soluções | Compilar/executar, controlar timeout e avaliar saída | M4 e configuração mínima | Em andamento: executor de subprocessos validado |
| M6 — Estado e integrações | Configuração, fontes, tarefas, repositórios e histórico | M5; ordem interna após revisão | Em andamento: configuração, cache e resolução iniciais |
| M7 — Demais fluxos CLI | Matriz de comandos coberta, incluindo ferramentas e coleta | M6; fluxos independentes podem antecipar | Pendente |
| M8 — Interface browser futura | Consumir casos de uso sem acoplamento à CLI terminal | Casos de uso correspondentes de M5–M7 | Fora da conversão atual; especificação futura |
| M9 — Substituição e distribuição | Instalação, atualização e cenários reais aprovados | M7 e M8 ou exclusões explícitas | Pendente |

Os marcos são entregas técnicas, não aprovações formais. Prosseguir quando os critérios estiverem atendidos. Um teste legado sem relação com o fluxo atual pode permanecer bloqueado com causa e impacto registrados; isso não impede automaticamente todo o projeto.

## M1 — Linha de base e mapa útil

1. Investigar o teste interrompido isoladamente e distinguir espera intencional, subprocesso, dependência ambiental e defeito.
2. Executar a suíte na cópia gravável, com limite de tempo e registro do teste em execução.
3. Classificar resultados: passou, falha funcional, restrição ambiental, timeout ou não executado. Registrar comandos, ambiente e códigos de saída.
4. Revisar dependências e efeitos externos do próximo subsistema. Ampliar o mapa progressivamente; não exigir leitura integral dos 286 módulos antes de começar.

**Saída:** relatório da linha de base, limitações explícitas e fronteiras do loader revisadas. A suíte inteira só pode ser descrita como aprovada se uma execução completa sustentar isso.

## M2 — Contratos e comparação diferencial

1. Criar fixtures TIO atuais e legadas: nomes, percentuais, espaços, vazio versus newline e entradas inválidas.
2. Capturar o resultado do Python local em formato estável: nome, entrada, saída esperada, peso, origem e diagnósticos relevantes.
3. Criar comparação com Rust que mostre diferenças de conteúdo e termine com código diferente de zero em divergência.
4. Fixar idioma e condições de ambiente necessárias. Registrar toda normalização; não eliminar espaços ou quebras que façam parte do contrato.

**Saída:** fixtures versionáveis e captura Python reproduzível. A comparação com Rust fica efetivamente validada em M3; não marcar equivalência antes disso.

## M3 — Primeira entrega vertical em Rust

1. Criar um crate com biblioteca de domínio e CLI mínima para ler TIO e exportar os casos em formato comparável.
2. Modelar dados de casos sem dependência de executor, console ou tradução.
3. Implementar o parser TIO a partir das fixtures e preservar comportamentos observados.
4. Comparar Python e Rust em todos os cenários TIO contratados.

**Saída:** fluxo arquivo TIO → casos → saída utilizável pela CLI, testes diferenciais aprovados, `cargo fmt --check`, `cargo test` e `cargo clippy --all-targets -- -D warnings` aprovados. A CLI mínima de validação pode ser temporária; seu formato não deve ser confundido com a CLI pública definitiva.

## M4 — Completar carregamento e descoberta

Migrar em incrementos: VPL/cases → TOML → CIO/Markdown → diretórios e descoberta. Rever essa ordem se os contratos indicarem dependências diferentes.

Cobrir load relativo e absoluto, ciclos, arquivos ausentes, ordenação, codificação, padrões de pares, formatos combinados e deduplicação por entrada. Preservar a diferença entre texto vazio e quebra de linha.

**Saída:** cada formato possui fixtures Python × Rust; descoberta preserva ordem, exclusões e índices. Diagnósticos e erros têm contrato explícito. Implementações puras ficam separadas da leitura e resolução de caminhos.

## M5 — Executar e avaliar soluções

1. Revisar os contratos de execução e a configuração mínima necessária para resolver compilador/comando.
2. Entregar um fluxo com Python como linguagem de solução: casos → subprocesso → resultado.
3. Cobrir stdin, stdout, stderr, código de saída, timeout, cancelamento, diretório de trabalho e limpeza dos processos.
4. Acrescentar compilação e linguagens progressivamente, com ferramentas disponíveis e ausentes registradas.
5. Migrar comparação de saída, pontuação e relatório sem depender da interface interativa.

**Saída:** cenários reais de sucesso, resposta incorreta, erro e timeout equivalentes; nenhuma linguagem declarada suportada sem evidência. Resultados estruturados alimentam a apresentação.

## M6 — Configuração, repositórios e histórico

Subdividir após revisar os subsistemas: configuração e caminhos → fontes/tarefas → Git e cache → histórico/auditoria. Expandir a configuração mínima introduzida em M5.

Testar leitura e gravação com dados existentes, migrações de formato, resolução de fontes, falhas de Git, locks, cache e preservação de histórico. Usar repositórios e diretórios descartáveis nos testes; rede real somente nos cenários que a exigem.

**Saída:** fluxos e formatos persistentes contratados, testes de integração aprovados e estratégia de recuperação documentada antes de alterar dados de usuários.

## M7 — Cobertura dos fluxos CLI

Criar uma matriz explícita dos comandos encontrados no Python. Para cada comando: argumentos/opções, comportamento padrão, saídas, erros, código de retorno, efeitos no disco e estado de migração.

Migrar grupos pequenos: execução e testes; configuração e fontes; tarefas e repositórios; build e ferramentas de documentos; coleta, revisão e auditoria. Essa lista é uma organização inicial, não uma afirmação de cobertura completa.

**Saída:** todo comando possui evidência de equivalência, diferença intencional documentada ou exclusão explícita. Revisar também scripts, recursos e pontos de entrada que não aparecem como comando principal.

## M8 — Interface interativa

Revisar o comportamento da interface antes de escolher a biblioteca Rust. Contratar navegação, filtros, foco, prévia, execução, edição, cancelamento e ações persistentes. Reutilizar os casos de uso já testados.

**Saída:** roteiros de interação reproduzíveis e validação em terminal real; efeitos das ações equivalentes à CLI. Registrar diferenças de apresentação toleradas e requisitos de acessibilidade e terminal observados no original.

## M9 — Substituição e distribuição

1. Validar fluxos completos em cópias de projetos representativos.
2. Confirmar instalação, caminhos, recursos, ajuda, versão e plataformas efetivamente suportadas.
3. Revisar a matriz de comandos e lacunas do inventário; retirar dependências de execução do Python quando a substituição completa estiver pronta.
4. Documentar atualização, compatibilidade de dados, limitações e retorno à versão anterior.

**Saída:** checklist de substituição com evidências; qualquer redução de escopo deve estar explícita. Publicação é uma ação separada da preparação técnica.

## Ciclo de trabalho por entrega

1. Selecionar um comportamento pequeno e seu marco.
2. Ler implementação Python, testes e dependências desse comportamento.
3. Registrar contrato e casos de borda antes da implementação.
4. Capturar referência Python; implementar Rust; comparar resultados.
5. Rodar os testes pertinentes e verificações do código alterado.
6. Atualizar progress.md com evidência e próxima ação. Registrar decisão em docs/decisions se houver mudança de contrato ou arquitetura relevante.

Estados de comportamento: **mapeado → contratado → implementado → validado**. Usar “bloqueado” com motivo concreto quando necessário. Um marco fecha quando todos os comportamentos de seu escopo estão validados ou explicitamente retirados do escopo.

## Checkpoint ao encerrar uma sessão

Atualizar progress.md com:

- Marco e comportamento em andamento.
- O que mudou e quais arquivos são a fonte da informação.
- Comandos de validação, resultados e caminhos das evidências.
- Diferenças conhecidas e limitações ambientais.
- Bloqueios concretos e hipótese ainda não confirmada.
- Próxima ação executável, sem depender da memória da conversa.

Modelo para copiar:

```markdown
### Checkpoint AAAA-MM-DD

- Marco / comportamento:
- Estado:
- Alterações:
- Validação / evidências:
- Diferenças / bloqueios:
- Próxima ação:
```

## Retomada de uma sessão

Ler README.md → este guia → progress.md → contrato e decisão do comportamento atual. Confirmar que a referência e as ferramentas continuam acessíveis. Executar a próxima ação registrada e atualizar o checkpoint quando houver avanço. Não regenerar o inventário por rotina: regenerar quando a referência mudar, preservando as revisões manuais em documentos separados.

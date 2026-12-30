# Paridade entre TKO Python e RKO Rust

A comparação usa o RKO 0.1.7 na revisão `85a7457`, posterior à tag de release, e o checkout de trabalho do TKO Python 12.6.3 em `~/dropbox/gits/tools/tko`, na revisão `e664925` com alterações locais. A análise usa o checkout de trabalho do Python. Os testes rodam em uma cópia temporária dele.

## Funcionalidades

| Área | O que já existe no Rust | Diferença em relação ao Python |
| --- | --- | --- |
| Catálogo e atividades | Lista tarefas e quests, lê progresso e tempo legados, baixa atividades, escolhe linguagem e cria rascunhos. | A sintaxe e as opções de fontes, inicialização e seleção de tarefas ainda divergem. A CLI Rust organiza fontes em `rko source`; o Python usa `tko repo source`. |
| TUI do aluno | Árvore navegável, autoavaliação, abas Preview/Graph/Log, gráficos por execução e tempo, e estado da interface persistente. | O Python cobre o fluxo de revisão de turma e integra o monitor de arquivos e auditoria à abertura do repositório. |
| Tester | Executa soluções e casos, mostra diff colorido, permite fixar caso, ajustar timeout, abrir arquivos e rodar livremente. O Rust cobre o diff com fixtures do Python. | A CLI Python aceita mais modos e formas de escolher alvos. No Windows, o Rust validou timeout com subprocessos e entrada/saída via ConPTY no navegador. O `Ctrl+C` que preserva o Tester na TUI continua específico de Unix. |
| Histórico e gráficos | Lê registros legados, grava eventos atuais, migra logs e exporta pontos do gráfico em JSON. | O Python inclui auditoria de arquivos, timeline, extração de versões e coleta de relatórios de tarefas, habilidades e repositórios. A migração de histórico do Rust cobre um escopo menor que a migração de identidades do Python. |
| Autoria e ferramentas | Sincroniza índices, baixa atividades de um índice e carrega formatos TIO, TOML, VPL e Markdown. | Faltam equivalentes públicos para `build task`, `tests update-outputs`, sincronização Git e a maior parte dos comandos `tool`. |
| Distribuição | Instaladores Bash e PowerShell, além de `rko uninstall` para remover instalações gerenciadas. A release 0.1.7 publicada oferece Linux e macOS; a CI Windows valida o binário nativo. | O Python tem `tko update`, `tko uninstall` e aviso de atualização no `open`. A distribuição nativa do RKO para Windows depende de uma nova release. |
| Navegador | `rko web` oferece catálogo, download, autoavaliação, Tester e execução livre. Também exporta HTML. | O Python comparado não oferece um servidor local equivalente de catálogo e Tester. O comando Python `tool html` serve para converter Markdown. |

## Verificações com um repositório existente

- Em uma cópia do repositório da Analu, apontei a fonte `poo` para a cópia local de `poo/README.md` para eliminar a dependência de rede. Os dois comandos `repo list` produziram as mesmas 31 entradas na mesma ordem. Excluindo a estrela exibida pelo Python, só uma linha divergiu nos campos da listagem. `lapiseira` mostrou 02h21 no Python e 02h22 no Rust. Para `motoca`, ambos mostraram XP 18, tempo 03h22 e progresso de 100%.
- `rko task show --graph-only poo/labs/motoca` exibiu o gráfico de linhas esperadas dos casos. Com `--reference poo@labs/motoca`, o Rust carregou o histórico e retornou 100%, 202,3 minutos e 31 versões. O Python mostrou o histórico mesmo sem a referência explícita. Ainda há uma diferença na inferência da tarefa ao passar seu caminho.
- A exportação `rko web --output` gerou o catálogo HTML. A verificação foi de geração do arquivo, sem interação no navegador.

## Áreas testadas no Rust

| Código medido no Linux | Linhas cobertas |
| --- | ---: |
| Todo o código Rust instrumentado | 58,8% (6.390 de 10.869) |
| Executor | 77,8% (151 de 194) |
| Serviços de aplicação | 68,0% (863 de 1.270) |
| Repositório | 66,5% (554 de 833) |
| TUI | 25,2% (707 de 2.809) |
| Web | 0,0% (0 de 843) |

A suíte Linux Rust passou com 190 testes. A medição usa o LLVM com instrumentação de linha, somente para código do projeto compilado no Linux. O LLVM sinalizou três funções com dados de perfil divergentes. O percentual global deve ser lido como aproximado. O teste ConPTY é específico do Windows, e a validação manual da exportação HTML ocorreu fora da medição. A [execução Windows no GitHub Actions](https://github.com/senapk/rko/actions/runs/51050456807) passa pela CLI nativa, pelo timeout de subprocessos e pelo envio e recebimento de dados via ConPTY.

O pytest coletou 899 testes no checkout Python. A execução completa parou no teste da tela de revisão de turma. Uma segunda execução, excluindo esse cenário, chegou a 829 sucessos e uma falha antes de atingir o limite de 200 segundos em outro teste Textual. A falha reproduzida isoladamente está em `test_command_tree_has_only_canonical_names`. O teste ainda espera a lista de subcomandos de auditoria sem `notifications`, já registrado no checkout atual.

A execução com `pytest --ignore=tests/ui_textual --cov=tko` terminou com **835 testes aprovados e uma falha**. O Coverage.py mediu **73,2%** das linhas executáveis do pacote (13.496 de 18.445). Nesse mesmo recorte, `run/` ficou em 90,4%, `repository/` em 85,7%, `cli/` em 70,3% e `collect/` em 47,3%. O valor global de 73,2% inclui o código Textual no denominador, mas exclui os testes dedicados da TUI. A medição Rust inclui os testes de TUI que rodam no Linux. Os dois números usam ferramentas distintas e não constituem uma medida de paridade funcional.

Após adicionar quatro testes de integração HTTP em `tests/web.rs`, a suíte Rust passou com **194 testes** no Linux. Os quatro testes web cobriram **81,4% das linhas de `src/web/`** (686 de 843), medidas com perfil contínuo do LLVM para registrar a execução do servidor auxiliar mesmo após o encerramento do processo.

## Próximas lacunas a fechar

1. Ampliar os testes HTTP do fluxo web para cobrir um download bem-sucedido e a abertura de arquivos no editor.
2. Usar as mesmas fixtures para comparar listagem e gráfico de histórico nas duas CLIs, incluindo o caminho de uma atividade baixada de fonte remota.
3. Cobrir os fluxos de teclado da TUI com testes de integração. O Python já exercita formulários, navegação e persistência por meio de testes do aplicativo Textual.
4. Para uma substituição completa do TKO, definir primeiro o escopo de coleta, revisão docente, auditoria e autoria. São diferenças de funcionalidade, além da diferença de cobertura.

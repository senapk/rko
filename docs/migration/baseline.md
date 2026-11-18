# Linha de base Python — M1

Data: 2026-11-17. Referência: TKO 12.6.0, commit de origem `66b1b77827146e0ab2091c75cad87b9f0061594d`. Execuções na cópia local gravável, sem alterar código funcional da referência.

## Resultado

| Grupo | Coletados | Aprovados | Falhas | Timeout sem conclusão |
|---|---:|---:|---:|---:|
| Fora de tests/ui_textual | 828 | 827 | 1 | 0 |
| tests/ui_textual, por arquivo | 62 | 61 | 0 | 1 |
| Total | 890 | 888 | 1 | 1 |

Os resultados são de execuções separadas: o grupo não UI concluiu em 16,46 s, e cada arquivo UI teve processo isolado com limite de 12 s. Não houve execução única da suíte inteira concluída. Nenhum teste funcional aprovado foi contado duas vezes. O teste UI interrompido não recebe classificação de sucesso ou falha funcional.

Ambiente: Linux, Python 3.12.13, pytest 9.0.2, plugin cov 7.1.0. PATH priorizou o .venv local; npm_config_offline=true impediu espera de resolução npm. Não se fixou HOME nem se alterou configuração pessoal. Dois avisos de coleta sobre o objeto Typer tests_app foram emitidos no grupo não UI, sem impedir a execução dos testes coletados.

## 1. Espera na compilação TypeScript

Teste: `tests/06_failures/test_failures.py::Test::test_all`.

- Usa a CLI com cases.tio e draft.ts, em três variantes de saída.
- Compilação configurada: npx esbuild. O comando de compilação usa Runner.subprocess_run sem timeout explícito.
- Execução isolada com dump após 10 s mostrou subprocess.run → communicate aguardando na preparação do compilador. O limite externo de 25 s interrompeu o teste; o SystemExit 130 do log é efeito dessa interrupção.
- npx --offline esbuild --version retornou ENOTCACHED, comprovando que o pacote não estava disponível no cache.
- Com npm offline, o teste encerra, mas falha por diferença de snapshot: em vez do relatório de execução esperado, recebe erro de compilação e mensagem ENOTCACHED.

**Classificação:** dependência ambiental ausente. Não há evidência de regressão funcional da solução testada. A ausência de limite explícito na compilação é uma característica técnica observada, a ser tratada no contrato de execução de M5. Não alterar agora o fallback do Python nem simular instalação de esbuild para obter um resultado artificialmente aprovado.

Evidências: failures-isolated.txt, esbuild-offline.txt e python-nonui.txt, em evidence/.

## 2. Teste UI não encerra

Teste: `tests/ui_textual/test_class_overview_ui.py::test_class_table_opens_selected_student`.

- Reproduzido em processo próprio com limite de 15 s, além de nova execução por arquivo com limite de 12 s.
- O dump após 5 s mostra o thread principal dentro de asyncio.runners.close, aguardando o loop durante o encerramento de asyncio.run(exercise()).
- Esse diagnóstico localiza a espera no encerramento, mas não identifica a tarefa responsável nem comprova a causa. O pytest não registrou conclusão do teste.
- Os outros 13 arquivos da pasta UI concluíram: 61 testes aprovados.

**Classificação:** timeout reproduzido no ambiente; causa pendente. Não chamar esse teste de aprovado nem atribuir automaticamente o problema ao sandbox. Investigar tarefa de background/cancelamento quando o fluxo de interface correspondente for contratado, ou antes se bloquear outras entregas.

Evidências: ui-class-isolated.txt, ui-files/test_class_overview_ui.txt e ui-files/status.tsv.

## Reprodução

Da raiz do projeto:

```sh
bash tools/check_python_baseline.sh
python tools/analyze_dependencies.py
pyright tools/analyze_dependencies.py
```

O runner repetível grava em evidence/baseline-repeat, executa não UI com limite de 90 s e UI por arquivo com limite de 30 s. Esses limites mais folgados são os padrões para novas execuções; os resultados desta primeira linha de base usaram os limites indicados acima. A repetição retorna código global diferente de zero se qualquer grupo falhar ou exceder o tempo. Cada grupo preserva log, JUnit quando emitido e código de saída (124 para timeout; 137 quando o encerramento exigir SIGKILL).

A análise estática gerou dois componentes cíclicos com 12 módulos e 15 arestas saindo do loader. O script passou no pyright sem erros e foi verificado com grafos acíclico, cíclico e vazio.

## Decisão de avanço

M1 concluído com limitações registradas. A referência para TIO está executável e os cinco testes de carregamento já passaram. Nenhuma das duas limitações depende de parsing TIO; M2 pode avançar. A conclusão de M1 significa diagnóstico e classificação da linha de base, não aprovação integral do Python.

Não há decisão de compatibilidade pendente para iniciar M2. Preservar inicialmente o comportamento observado; qualquer correção semântica será registrada e discutida antes de mudar o contrato.

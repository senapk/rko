# Contrato inicial do relatório de execução

O comando temporário `tko run SOLUÇÃO TESTES [TIMEOUT_S]` prepara uma solução, descobre os casos no alvo indicado e produz JSON.

Campos agregados:

- `total`: quantidade total de casos;
- `passed`: casos com saída correta;
- `percent`: percentual inteiro de aprovação;
- `untested`: casos não executados por erro abortante ou falha de compilação;
- `compile_error`: diagnóstico de compilação, quando houver;
- `cases`: resultados executados, com nome, origem, status, saída recebida e dados do subprocesso.

O relatório ainda é uma API temporária de validação. Persistência, histórico, apresentação textual e códigos de saída da CLI pública serão contratados em etapas posteriores.

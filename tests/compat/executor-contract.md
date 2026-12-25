# Contrato inicial de execução de soluções

Esta primeira entrega cobre apenas a fronteira de subprocesso, ainda sem compilação de linguagens, `SolverBuilder` ou avaliação de casos.

- entrada é enviada por `stdin` em UTF-8;
- `stdout`, `stderr` e código de saída são capturados separadamente;
- o diretório de trabalho pode ser especificado;
- `NO_COLOR=1` e `FORCE_COLOR=0` são definidos no ambiente;
- timeout opcional encerra o processo, retorna código 1 e registra `timed_out`;
- comando inexistente retorna erro `NotFound` com mensagem em português;
- a API distingue comando direto (vetor de argumentos) de comando textual via shell;
- saída não UTF-8 é rejeitada, mantendo a política UTF-8 do projeto.

A CLI temporária expõe `tko debug run-command TIMEOUT_MS COMANDO [ARGUMENTOS...]`, lendo a entrada de `stdin` e emitindo JSON. O executor de casos será construído sobre essa fronteira na próxima iteração.

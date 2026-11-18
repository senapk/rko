# Contrato inicial do SolverBuilder

O `SolverBuilder` recebe uma lista de arquivos e uma configuração de linguagens. A extensão do primeiro arquivo seleciona a entrada correspondente em `LanguagesSettings`.

- `{files}` expande para todos os arquivos, relativos à pasta do primeiro arquivo;
- `{output}` aponta para `.build/a.out` (`a.out.exe` no Windows);
- `{cache}` aponta para `.build`;
- `{main}` é o stem do primeiro arquivo;
- `{entry}` aponta para `.build/main.js`;
- o cache `.build` é recriado antes da preparação;
- `build_cmd` vazio significa que não há compilação;
- falha no build é registrada como erro de compilação e impede o executável;
- sucesso no build produz o `run_cmd` expandido e sua pasta de trabalho;
- extensões sem configuração preservam o fallback de executar os arquivos diretamente.

Esta entrega cobre a preparação e não ainda a orquestração de vários casos, pontuação, histórico ou interface.

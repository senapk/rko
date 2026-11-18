# Compatibilidade do carregamento

M2 concluído para TIO: [contrato](tio-contract.md), 31 fixtures, oráculo Python e comparador executável em tools/tio_compat.py. M3 reproduziu os 31 cenários no Rust, com 183 sondas adicionais equivalentes. VPL/cases, TOML com inclusões, CIO, Markdown, diretórios e descoberta também foram validados: [VPL](vpl-contract.md), [TOML](toml-contract.md), [CIO/Markdown](cio-markdown-contract.md) e [loader](loader-contract.md).

| Comportamento | Cenários necessários |
|---|---|
| TIO | Marcadores atuais e legados, vazio versus newline, rótulo, percentual válido/inválido, ausência de casos |
| TOML | Campos ausentes, tipos convertidos, vazio, newline, sintaxe inválida, load relativo/absoluto, ciclos e arquivo ausente |
| VPL | Aspas, case/input/output, peso, newline, exportação |
| CIO | Cercas Markdown, linhas $, casos contínuos, $end, cabeçalho sem corpo |
| Diretório | Ordenação, padrão, par incompleto, arquivo vazio, decodificação |
| Markdown | Ordem TIO → CIO → TOML, múltiplas cercas, TOML inválido |
| Descoberta | Pastas ignoradas, entradas repetidas com saídas diferentes, entrada vazia, índice, alvo ausente |

Preservar inicialmente os resultados observados. Uma correção intencional exige decisão documentada e ajuste explícito do contrato.

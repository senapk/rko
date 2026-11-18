# Auditoria de mensagens e formatação terminal

## Escopo

Comparação inicial entre as saídas que a CLI Rust já produz e os presenters
do projeto Python. O objetivo é recuperar o conteúdo e o estilo do terminal
sem contaminar JSON, logs ou dados persistidos com ANSI.

## Divergências encontradas

| Fluxo | Python original | Rust atual | Situação |
|---|---|---|---|
| `run` sem casos | `fail: No test cases found.` | relatório JSON | falta presenter textual |
| `run` sem código/testes | `fail: No source files or tests found.` | erro/relatório estrutural | falta mensagem formatada |
| execução por casos | `=> resume [✓ ω ϵ] ...` | relatório JSON | maior perda de interação |
| resultado correto | `✓`, estilo verde | `CaseStatus::Success` em JSON | símbolo/estilo ausentes |
| saída incorreta | `ω`, estilo vermelho | `WrongOutput` em JSON | símbolo/estilo ausentes |
| erro de execução | `ϵ`, estilo amarelo | `ExecutionError` em JSON | símbolo/estilo ausentes |
| erro de compilação | `c`, estilo vermelho | `compile_error` em JSON | presenter ausente |
| `source list` | cabeçalho, contexto, URI e autoria | linhas tabulares internas | layout e cores divergentes |
| `source add/set/remove` | mensagens completas de sucesso/falha | mensagens curtas (`source added`, etc.) | texto divergente |
| `task show` | título, estado, avaliação, score, arquivos e gráfico | resumo estrutural | conversão ainda parcial |

## Contrato de saída

- `StyledText` será usado nos presenters, não nos serviços de domínio.
- Terminal interativo: `RenderMode::Color`.
- Redirecionamento, testes e logs: `RenderMode::Plain`.
- Diagnóstico de desenvolvimento: `RenderMode::Flat`.
- `--json` continua estritamente estruturado e sem sequências ANSI.

## Ordem de recuperação

1. Criar símbolos e estilos de execução (`=>`, `✓`, `ω`, `c`, `ϵ`).
2. Criar um presenter textual para `RunReport`, mantendo `output_report` como JSON.
3. Migrar mensagens de `source list/add/set/remove` para constantes em inglês e
   `StyledText`.
4. Completar `task show` com o formato textual original; o gráfico fica para a
   etapa posterior de `TerminalChart`.
5. Adicionar testes que comparem `plain_text()` com as mensagens Python e que
   verifiquem os códigos ANSI somente no modo colorido.

Este documento registra o diagnóstico; a próxima alteração de código deve
começar pelo presenter textual de execução, pois é o fluxo que perdeu mais
informação visual e operacional.

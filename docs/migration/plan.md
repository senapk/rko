# Plano de migração

A sequência detalhada, os critérios de conclusão e o protocolo de retomada estão em [roadmap.md](roadmap.md). O estado real está em [progress.md](progress.md).

## Referência

- Data inicial: 2026-11-17.
- Python: `/home/tiger/dropbox/gits/tools/tko`.
- Versão declarada: 12.6.0.
- Commit: `66b1b77827146e0ab2091c75cad87b9f0061594d`.
- Árvore de trabalho limpa na inspeção com `git -c core.fsmonitor=false status --porcelain`.
- Destino: `/home/tiger/Documents/ChatGPT/tko-rust-notebook`.
- Toolchain disponível na inspeção: rustc 1.99.1.

## Critério de compatibilidade

Comparar argumentos, stdout/stderr, código de saída, arquivos produzidos, formatos, ordem dos resultados e efeitos persistentes. Registrar divergências antes de corrigir comportamentos do original. Normalizar somente valores explicitamente variáveis, como diretórios temporários.

## Etapas

1. Inventário estático completo, leitura por subsistema e diagnóstico da suíte Python.
2. Contratos e fixtures do carregamento de testes, com saída Python serializada.
3. Crate Rust inicial: dados de casos independentes de execução, primeiro parser e comparação diferencial.
4. Demais formatos e descoberta de casos; depois execução de soluções e relatórios.
5. Configuração, repositórios e histórico, com testes de integração em diretórios isolados.
6. Comandos CLI e interface interativa, por fluxos completos.

A ordem após o carregamento é provisória e deve seguir as dependências e os contratos encontrados.

## Estrutura pretendida

Começar com um crate. Separar domínio puro, coordenação, integrações e apresentação por módulos. Introduzir traits somente onde existirem necessidades concretas de substituição. Não escolher crates externos antes de definir o contrato correspondente.

## Registro de cada entrega

Estado: mapeado → contratado → implementado → validado. A conclusão exige cenário reproduzível, resultado dos testes, correspondência com a referência Python e diferenças conhecidas. O CSV registra rastreabilidade de arquivos; o progresso é medido por comportamentos entregues.

## Reprodução do levantamento

```sh
python tools/map_python.py /home/tiger/dropbox/gits/tools/tko
```

O gerador usa apenas a biblioteca padrão e não importa o projeto original. O inventário é automático; campos de revisão e destinos Rust ainda estão pendentes. Análises manuais ficam nos documentos separados para evitar perda na regeneração.

## Ambiente de referência local

Desde 2026-11-17, executar testes em `reference/tko-python`, cópia gravável do clone. Ver reference/README.md para comandos e origem do ambiente. O caminho externo acima continua sendo a fonte de proveniência; não é o diretório de execução dos testes daqui em diante.

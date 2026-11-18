# 0001 — Migrar por comportamentos verificáveis

Data: 2026-11-17. Estado: adotado como direção inicial.

O Python é a referência de compatibilidade. A implementação Rust será organizada por responsabilidades, sem exigir correspondência um para um entre arquivos. Começaremos com um crate e testes diferenciais dos parsers. Integrações de disco, processos e apresentação serão separadas das transformações puras quando o contrato permitir.

Consequência: mapear um arquivo não significa concluir sua migração. Correções de comportamento serão decisões explícitas. A estrutura definitiva será revista com evidências das próximas entregas.

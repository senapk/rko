# 0004 — Arquivos do Rust usam UTF-8 estrito

Data: 2026-11-17. Estado: adotado.

O `Decoder` Python acumulava quatro políticas: fallback Latin-1, normalização de finais de linha, normalização Unicode NFC e newline final automático. A migração não precisa reproduzir essas políticas se o projeto Rust controlar a criação e o consumo dos seus próprios arquivos.

O leitor Rust passa a aceitar somente UTF-8 e preserva os bytes decodificados: não converte CRLF, não normaliza NFC e não acrescenta newline. Uma sequência inválida gera erro de dados. Regras de newline pertencem ao formato que as define, como os parsers TIO, VPL ou TOML, e não a uma camada genérica de leitura.

Essa decisão reduz a infraestrutura e evita que o leitor esconda arquivos legados ou altere conteúdo antes do parser. O custo é explícito: arquivos antigos Latin-1 e diferenças de normalização Unicode precisam ser convertidos na migração dos dados. Os dois cenários que exercitavam essas características foram retirados do corpus TOML equivalente e permanecem como referência histórica.

Quando houver importação de projetos externos, ela deve ter uma etapa própria de conversão, com diagnóstico e opção explícita. Não reintroduzir fallback silencioso em `file_io`.

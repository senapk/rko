# 0002 — Primeiro fluxo TIO em Rust

Data: 2026-11-17. Estado: adotado no M3.

## Contexto

O contrato TIO preserva grade como inteiro, incluindo valores negativos, dígitos Unicode, underscores e números maiores que 64 bits. O Unit Python combina dados do caso com estado de execução e apresentação. A primeira entrega precisa comparar somente os dados de parsing.

## Decisão

- Um crate, com Case em src/case.rs e parser puro em src/parser/tio.rs. Case não depende de console, executor ou serialização.
- grade usa Option<num_bigint::BigInt>; conversão para número JSON ocorre no adaptador CLI, com arbitrary_precision de serde_json. Não converter para float ou limitar silenciosamente a i64.
- Preservar as expressões regulares atual e legada, com compilação única via LazyLock. O fallback continua global. Regex em Rust não significa equivalência automática; validar com oráculo e sondas diferenciais.
- Dígitos decimais usam tabela gerada de Unicode 15.0.0 pelo Python 3.12 da referência. O Rust não precisa executar Python em runtime.
- Conversão de percentual respeita a sintaxe decimal contratada e o limite padrão de 4.300 dígitos do Python usado como referência. Não reproduz configuração dinâmica de sys.set_int_max_str_digits; tal configuração não faz parte do contrato atual.
- CLI temporária de validação: `debug parse-tio` e `debug compat-tio`. Dados entram e saem como UTF-8/JSON; o leitor não realiza as normalizações de Decoder, planejadas no M4.
- Não introduzir traits nem crates internos sem necessidade concreta.

## Dependências

num-bigint representa inteiros amplos; regex implementa os padrões; serde e serde_json ficam na fronteira CLI. Cargo.lock fixa as versões resolvidas. Compilação e testes foram feitos offline com o cache disponível, sem downloads.

## Consequências e limites

O domínio tem dependência explícita do tipo BigInt, que pode ser encapsulado se regras de avaliação futuras justificarem. A CLI atual não preserva o contrato completo da CLI Python e não é uma substituta publicada. Unicode e limite decimal são fixados à referência; uma mudança de Python exige revisar esse contrato. A validação foi realizada no Linux disponível, sem afirmação de portabilidade testada para outras plataformas.

# 0003 — Separar parsing TOML, inclusões e apresentação

Data: 2026-11-17. Estado: adotado na entrega TOML do M4.

O parser Python mistura interpretação, acesso ao disco, conversão de valores e mensagens traduzidas. A migração separa documentos/valores, coordenação recursiva com leitor injetado, decodificação de arquivos e apresentação CLI. Avisos e erros permanecem estruturados até a fronteira de apresentação.

TOML aceita labels não textuais no Python. Não restringir o domínio incidentalmente por reutilizar Case.name: String. A fronteira TOML retorna Unit com Value tipado e exportação compatível. A integração futura com Loader deve preservar essa informação ou registrar decisão explícita de mudança.

A biblioteca TOML disponível limita inteiros a i64; tomllib aceita valores maiores. Preservar os inteiros amplos com adaptação lexical fora de strings/comentários, seguida de recuperação em valores tipados. Datas e coleções devem usar a representação Python observada, não o formato de exibição da biblioteca Rust. Testes de corpus verificam essas diferenças concretas.

A CLI temporária fixa português e retorna relatórios JSON. Isso não estabelece o contrato da CLI pública definitiva. Não foram corrigidos silenciosamente comportamentos da referência, como ignorar sintaxe inválida ou gerar exportação sem escaping completo.

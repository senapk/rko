# Contrato TIO — M2

Referência: TKO 12.6.0, commit `66b1b77827146e0ab2091c75cad87b9f0061594d`. API contratada: `TioParser.parse_tio(text, source)`. Corpus: 31 documentos e 31 casos retornados, com cenários sem casos e outros com múltiplos casos.

## Escopo

O contrato começa em uma string UTF-8 já decodificada e uma origem lógica. Não inclui Decoder, descoberta, deduplicação, pontuação calculada, execução de solução nem renderização. `parse_tio2` não é chamado por Loader e não faz parte desta entrega. Na próxima entrega, a CLI mínima Rust deve ler bytes UTF-8 preservando CR/LF para comparar este contrato; a leitura compatível com Decoder será contratada em M4.

Cada documento é um arquivo real em fixtures/tio; manifest.json define ID, ordem, arquivo e finalidade. Ler com read_bytes().decode('utf-8'), sem normalizar Unicode ou finais de linha. O arquivo crlf-direct.tio contém CRLF reais; empty-document.tio tem zero bytes.

## Comportamento observado

| Aspecto | Resultado da referência |
|---|---|
| Marcadores atuais | Palavras INSERT/EXPECT/FINISH sensíveis a maiúsculas; comprimentos variáveis de >, = e <; indentação por espaços aceita |
| Tabs nos marcadores | Tab inicial não é aceito como indentação atual |
| Nome | Espaços iniciais após INSERT são consumidos; espaços internos e finais são preservados |
| Dados | Entrada e saída preservadas; vazio é diferente de newline; não há inclusão automática de newline |
| Percentual | Último token separado por espaço literal, terminado em %, convertido com int do Python |
| Valores percentuais | Aceita negativo, sinal positivo, acima de 100, underscore, dígitos Unicode e inteiro maior que 64 bits |
| Percentual inválido | Preserva nome inteiro e grade=null; não produz diagnóstico |
| Espaço após percentual | Impede reconhecimento; o nome permanece com percentual e espaço |
| Dois espaços antes do percentual | Um espaço permanece no nome após remover o token de percentual |
| Tab antes do percentual | Não separa nome de percentual |
| Fallback legado | Só é executado se não houver nenhum match atual no documento inteiro |
| Documento misto | Havendo caso atual válido, os casos legados são ignorados, independentemente da ordem |
| Texto fora de cercas | Parser não exige Markdown nem restringe busca ao conteúdo das cercas |
| Casos repetidos | São preservados e mantêm ordem; deduplicação não pertence ao parser |
| CRLF direto | O cenário atual com CRLF não retorna casos; Loader/Decoder possuem outra fronteira |
| Documento inválido/incompleto | Os cenários contratados retornam lista vazia, sem erro |
| Marcadores nos dados | Primeiro EXPECT compatível inicia a saída; primeiro FINISH compatível a encerra; não há escape contratado |

Todos os cenários atuais produziram stdout/stderr vazios e error=null. Não concluir que qualquer entrada possível é livre de exceções: o corpus cobre os cenários enumerados, não prova equivalência para todo texto.

O inteiro amplo no corpus impede uma conversão silenciosa de grade para inteiro de 64 bits. A implementação Rust deve preservar o valor observado ou registrar uma mudança de escopo explicitamente antes de restringi-lo. Não é necessário escolher agora o tipo interno do restante da aplicação.

## Protocolo da comparação

Arquivo JSON com schema_version=1 e scenarios na ordem do manifesto. Cada cenário contém:

- id: ID do manifesto.
- cases: lista ordenada de objetos com name, input, expected, grade (inteiro ou null) e source.
- stdout e stderr: texto capturado da API.
- error: null ou objeto com type e message em caso de exceção capturada.

source é sempre `fixtures/tio/<arquivo>`, fornecido à API sem relação com o caminho absoluto de execução. Essa é a única normalização de origem. Não usar índices ou estado de execução de Unit: esses campos não pertencem aos dados de parsing.

O comparador ignora ordem das chaves JSON e formatação externa do JSON; preserva ordem dos arrays, tipos, texto, Unicode, espaços e quebras de linha. Divergência imprime diff com strings JSON escapadas e retorna 1; equivalência retorna 0. Inteiros grandes devem ser lidos sem conversão para float.

O JSON de proveniência fica separado da comparação: registra versão Python, commit de origem declarado e SHA-256 do parser, Unit, manifesto e de cada fixture. O commit identifica a origem da cópia, enquanto os hashes identificam os arquivos efetivamente executados. O resultado Rust não deve copiar metadados de runtime Python para simular equivalência.

## Comandos

Da raiz do projeto, com o ambiente de referência:

```sh
# Capturar novamente sem sobrescrever o oráculo revisado.
reference/tko-python/.venv/bin/python tools/tio_compat.py capture --output /tmp/tio.actual.json
reference/tko-python/.venv/bin/python tools/tio_compat.py compare tests/compat/tio.expected.json /tmp/tio.actual.json

# Ferramenta de comparação e captura: teste positivo e divergências intencionais.
reference/tko-python/.venv/bin/python -m pytest -q -p no:cacheprovider tests/compat/test_tio_harness.py
pyright --project tests/compat/pyrightconfig.json
```

Na migração, produzir o mesmo envelope em um arquivo com Rust e passá-lo como segundo argumento de compare. O comparador não exige importar Python para comparar dois JSON; somente capture necessita das dependências da referência.

Para atualizar deliberadamente o oráculo, revisar mudanças do corpus e do parser, capturar com --output tests/compat/tio.expected.json, examinar o diff e registrar a decisão. Não atualizar o oráculo só para fazer uma implementação divergente passar.

## Validação do M2

- Captura de referência reproduzida e comparada ao oráculo.
- Proveniência reproduzida no ambiente Python 3.12 local.
- 10 testes aprovados: reprodução do corpus, ordem de chaves e oito divergências intencionais (newline, CRLF, espaço, Unicode, ordem dos casos, null versus zero, inteiro versus booleano e erro).
- Verificação estrita de tipos aprovada no capturador e nos testes.
- Nenhuma implementação Rust executada. Equivalência Python × Rust só poderá ser declarada no M3.

## Validação posterior — M3

Parser Rust e CLI mínima implementados, com 31 cenários/31 casos iguais ao oráculo e 183 sondas adicionais equivalentes. Seis testes Rust aprovados. Comandos e evidências em docs/migration/m3-tio.md. O resultado não amplia automaticamente o escopo para Decoder, descoberta ou CLI pública.

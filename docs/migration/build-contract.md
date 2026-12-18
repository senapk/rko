# Contrato inicial do grupo `build`

## Fronteira identificada no Python

O grupo Python `build` não é apenas compilação de soluções. Ele reúne três operações distintas:

| Comando Python | Responsabilidade | Destino Rust proposto |
|---|---|---|
| `build task` | Construir/serializar artefatos de uma tarefa | `application::task_build` |
| `build index` | Sincronizar um índice Markdown com diretórios locais | `application::index_build` |
| `build download` | Materializar atividades externas e reescrever links locais | `application::index_download` |

## `build index`

Parâmetros observados:

- índice Markdown obrigatório;
- uma ou mais fontes com `--from`;
- `--save` para copiar títulos do índice para os READMEs;
- `--load` para carregar títulos dos READMEs para o índice;
- `--yes/-y` para confirmar alterações destrutivas;
- `--no-align` para preservar colunas sem alinhamento.

Comportamentos contratados pelos testes Python:

- fontes inexistentes são rejeitadas;
- múltiplas fontes podem ser combinadas;
- tarefas são descobertas em diretórios locais;
- o índice recebe seções por fonte;
- links relativos apontam para `README.md` das tarefas;
- `--no-align` remove o alinhamento, mas preserva os metadados.

### Formato de uma tarefa descoberta

O Python não imprime a chave `@caminho` na linha materializada. Para uma tarefa
nova, ele gera uma linha no formato:

```text
- [ ] `eval=diff ...` [Título](fonte/caminho/README.md)
```

O preenchimento de colunas ocorre apenas no modo alinhado: a largura máxima dos
campos (`eval=...`, tags etc.) é calculada sobre o índice inteiro. Com
`--no-align`, os espaços de preenchimento são removidos, mas os campos e o link
permanecem iguais. A implementação Rust atual já resolve a descoberta e os
links, mas ainda precisa incorporar esse modelo de linha e preservar o conteúdo
existente do índice antes de ser exposta pela CLI.

## `build download`

- recebe um índice Markdown;
- pode receber caminhos específicos de atividades;
- interpreta links GitHub e comentários `source=...`;
- materializa a atividade em um destino local seguro;
- rejeita destino duplicado, symlink ou fora da raiz do índice;
- não sobrescreve diretório existente sem `--replace`;
- com `--replace`, remove a cópia local e baixa novamente;
- reescreve o link remoto para link local e preserva o comentário de origem.

## `build task`

Esse subcomando depende do modelo de tarefa e do `Wdir` Python. Antes da implementação, é necessário definir quais artefatos serão gerados no Rust e separar:

- leitura de fontes;
- manipulação de casos;
- escrita de arquivos;
- geração de índice;
- compilação de solução.

Ele não deve ser implementado como alias de `run`.

## Próxima implementação

1. Criar modelos tipados para uma entrada de índice e uma tarefa materializada.
2. Implementar `build index` apenas com descoberta e escrita UTF-8.
3. Portar os testes de múltiplas fontes e `--no-align`.
4. Implementar `build download` reutilizando `SourceResolver` e `GitCache`.
5. Portar `--replace` e validações de segurança.
6. Só então definir o contrato de `build task`.

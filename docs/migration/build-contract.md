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
- `--no-align` remove o preenchimento das colunas, mas preserva os metadados.

### Formato de uma tarefa descoberta

O Python não imprime a chave `@caminho` na linha materializada. Para uma tarefa
nova, ele gera uma linha no formato:

```text
- [ ] `eval=diff ...` [Título](fonte/caminho/README.md)
```

O preenchimento de colunas ocorre apenas no modo alinhado: a largura máxima dos
campos (`eval=...`, tags etc.) é calculada sobre o índice inteiro. Com
`--no-align`, os espaços de preenchimento são removidos e as linhas reconhecidas
são reescritas no formato canônico, sem a chave legada `@caminho` para tarefas
locais. Linhas Markdown que não representam tarefas continuam preservadas.

Rust e Python foram comparados com tarefas antigas, tarefas novas, remoção de
links locais inválidos, títulos e `--no-align`; as saídas de índice coincidiram.
O alinhamento padrão e a inclusão de títulos após YAML front matter também
foram comparados. O Rust remove duplicatas locais, mantém entradas remotas,
normaliza os campos de quest (incluindo a remoção de `xpgoal`) e reporta os
avisos de incompatibilidade entre avaliação e testes. Os avisos são calculados
antes da deduplicação, seguindo a ordem do Python.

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

O RKO implementa `build task` como pipeline de artefatos derivados, separado de
`run`. Para cada alvo, a ordem é:

1. Limpar `.cache` por inteiro; ela contém somente saídas derivadas.
2. Executar `local.sh`, se existir.
3. Montar `.cache/starter` para cada linguagem encontrada em `starter/` ou `src/`.
4. Atualizar o README com `mdpp`.
5. Com `--moodle`, gerar HTML e `tests.vpl`.

A seleção do código inicial é feita separadamente para cada linguagem:

```text
starter/<lang>/ existe  -> copiar sem filtrar para .cache/starter/<lang>/
senão, src/<lang>/      -> filtrar para .cache/starter/<lang>/
```

Assim, `src/<lang>` continua sendo a fonte das respostas, enquanto
`starter/<lang>` guarda um starter fixo escrito pelo professor. Uma linguagem
presente apenas em `starter/` também é incluída. Se `local.sh` preparar ou
alterar qualquer uma dessas pastas, suas mudanças já estarão disponíveis antes
da seleção e do filtro. O `mdpp` roda depois para incorporar as fontes finais
no README.

Opções: `--check` pula alvos cujas fontes não são mais novas que os artefatos;
`--brief` reduz o resumo; `--moodle` adiciona HTML e VPL; `--erase` remove os
artefatos HTML e VPL depois da geração, mantendo os starters.

O comando não compila nem executa as respostas: isso continua sendo função de
`run` e `task check`.

## Paridade ainda pendente

- Comparar os casos completos de `build download` com fixtures do Python.

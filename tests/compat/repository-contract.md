# Contrato inicial de repositório local

- um repositório é identificado por `.tko/repository.toml` ou pelo legado `.tko/repository.yaml`;
- a busca a partir de um diretório sobe até a raiz e retorna o repositório mais próximo;
- a busca recursiva encontra repositórios filhos, ordenados pelo caminho;
- `.git` e `.tko` não são percorridos como subárvores de descoberta;
- a inicialização cria `.tko/` e um `repository.toml` mínimo em UTF-8;
- caminhos derivados de histórico usam o formato `<.tko>/<tipo>/<fonte>/<tarefa>` para rótulos `fonte@tarefa`.

Além disso, a configuração inicial é TOML UTF-8 estrito e contém um perfil padrão com `labs` apontando para `README.md`. Fontes possuem URI, tipo (`local` ou `git`) e indicação de escrita; a fonte de autoria deve ser local e editável. A escrita é feita de forma atômica.

Fontes GitHub em formato `.../blob/<branch>/<arquivo>` podem ser resolvidas por um cache que usa o executável `git`; a fronteira `GitClient` permite testes sem rede.

A CLI oferece `repo source list`, `repo source add`, `repo source remove`, `repo source elements`, `repo source cases` e `repo source download`; esses comandos operam sobre o repositório encontrado no diretório atual ou em um de seus pais. `repo source cases` usa o loader contratado para interpretar o índice da fonte. Elementos são caminhos relativos de arquivos materializados; caminhos absolutos e `..` são rejeitados.

`repo source select` filtra caminhos de forma determinística ou usa `fzf` por um adaptador isolado; a ausência/cancelamento do `fzf` não altera o repositório.

`repo source run RÓTULO SOLUÇÃO` resolve o índice da fonte, carrega os casos e reutiliza o relatório estruturado do executor; não depende da interface interativa.

`repo source run RÓTULO ELEMENTO SOLUÇÃO` limita a execução ao elemento indicado e salva o relatório em `.tko/history/<fonte>/<elemento>/run.json`.

Esta etapa ainda não cobre resolução de GitHub, cache, clone, downloads ou comandos públicos de fonte; eles serão migrados sobre essa base.

# Contrato de carregamento por diretório e descoberta

O carregamento usa leitura UTF-8 estrita, sem `Decoder`, normalização Unicode ou alteração automática de quebras de linha no leitor. O `DirParser` acrescenta uma quebra final aos conteúdos dos arquivos `.in` e `.sol`, como fazia a referência.

- padrão padrão: `@.in @.sol`;
- padrões têm exatamente duas partes e no máximo um `@` em cada parte;
- arquivos são ordenados por nome antes do pareamento;
- somente pares completos geram casos; o rótulo é o texto capturado pelo `@`;
- o caso de diretório recebe nota 100 e origem `pasta/rótulo`;
- fontes reconhecidas: `.toml`, `.tio`, `.vpl`, `.cases` e `.md`;
- descoberta recursiva ignora componentes `.git`, `.tko`, `.cache` e `__pycache__`;
- diretórios que contêm `.in` ou `.sol` também são fontes;
- descoberta elimina casos com entrada vazia ou entrada repetida, preservando a primeira ocorrência.

O despacho de arquivo é exposto pela CLI temporária `debug parse-source`; `debug discover` aplica a deduplicação. A CLI pública ainda será migrada em marco posterior.

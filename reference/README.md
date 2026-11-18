# Referência Python local

Cópia de `/home/tiger/dropbox/gits/tools/tko`, feita em 2026-11-17, commit de referência `66b1b77827146e0ab2091c75cad87b9f0061594d`, versão 12.6.0. Inclui código, testes, documentação e recursos; exclui .git, ambiente virtual e caches da cópia inicial.

Foi criado um ambiente virtual Python 3.12 local, com os pacotes já instalados no ambiente original copiados para ele e o caminho editable ajustado para o src local. Nenhum pacote depende do site-packages do original para ser encontrado. O interpretador base permanece o Python 3.12 instalado no computador. Não é uma reinstalação verificada pelo lockfile. A tentativa inicial de uv sync --offline encontrou cache global somente leitura; não houve download de dependências.

Executar a partir da raiz do projeto Rust:

```sh
reference/tko-python/.venv/bin/python -m pytest reference/tko-python/tests
reference/tko-python/.venv/bin/tko --help
```

Para subprocessos que buscam tko pelo PATH:

```sh
export PATH="$PWD/reference/tko-python/.venv/bin:$PATH"
```

Os testes legados gravam arquivos .rec ao lado das fixtures; esta cópia aceita essas gravações. Não sincronizar esses resultados de volta ao original. Mudanças funcionais para Rust ficam fora deste diretório. Evidências das execuções ficam em docs/migration/evidence.

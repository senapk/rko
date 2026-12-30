# Modelo de auditoria de arquivos do TKO Python

O TKO grava versões dos arquivos alterados durante uma sessão. A configuração efetiva fica no `.tko/repository.toml` do workspace monitorado. Um perfil vinculado pode atualizar essa configuração a partir do repositório do professor. Os instantâneos são gravados no workspace do aluno.

A análise usa o checkout Python 12.6.3 em `~/dropbox/gits/tools/tko`, na revisão `e664925` com as alterações locais. Os trechos abaixo descrevem o comportamento desse checkout.

## Onde configurar

No repositório do aluno ou do professor, os mesmos campos ficam em `[profile.audit]`:

```toml
[profile.audit]
enabled = true
interval_seconds = 30
notifications = false
```

| Campo | Padrão | Efeito |
| --- | --- | --- |
| `enabled` | `true` | Inicia o coletor de versões de arquivos ao abrir o workspace. |
| `interval_seconds` | Ausente, com fallback de 20 segundos no monitor | Define o intervalo de processamento das alterações pendentes. Também limita a frequência de novos registros para o mesmo arquivo. |
| `notifications` | `false` | Controla os avisos de captura na interface. A gravação pode continuar com os avisos desligados. |

`tko repo audit on --interval 30` ativa a auditoria e grava o intervalo. Sem `--interval`, o comando preserva o valor atual. `tko repo audit off` desativa a auditoria persistente e limpa o intervalo configurado. `tko repo audit notifications on` e `off` alteram os avisos. `tko repo audit status` informa a configuração persistida e se já existe um coletor no workspace.

`tko repo audit init --interval 30` executa um coletor avulso em primeiro plano até `Ctrl+C`. O argumento vale para essa execução e o coletor roda mesmo com `enabled = false`. Sem argumento, usa o intervalo do perfil ou o padrão do monitor.

Fontes: [modelo de configuração](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/repository_data.py:46), [comandos persistentes](/home/tiger/dropbox/gits/tools/tko/src/tko/cli/cli_config_audit.py:22), [monitor avulso](/home/tiger/dropbox/gits/tools/tko/src/tko/cli/cli_audit.py:15).

## Relação com o perfil vinculado

1. O professor publica um repositório GitHub com seu `.tko/repository.toml`. O aluno vincula esse repositório com `tko repo profile link URL` ou no fluxo de inicialização.
2. O TKO lê apenas o `[profile]` da origem. Transforma a fonte de autoria do professor em `prof`, mantém `labs` como fonte local do aluno e copia os parâmetros aplicáveis, incluindo `[profile.audit]`. A validação aceita booleanos para `enabled` e `notifications`, e um inteiro positivo para `interval_seconds`.
3. O workspace salva o resultado no próprio `.tko/repository.toml`. A seção `[link]` guarda a URL, a data da última atualização, o intervalo de atualização e a revisão Git ou o hash de conteúdo como identificação. `[preferences]` e `[state]` continuam locais.
4. O TKO verifica a atualização ao carregar o repositório, quando o intervalo do vínculo venceu. O padrão é **60 minutos**. `tko repo profile update` força uma consulta. Se a consulta ou a validação falhar, o último perfil válido continua em uso. `tko repo profile unlink` remove o vínculo e mantém a configuração atual.

Os **60 minutos** são o intervalo de atualização do perfil. Os **20 segundos** são o intervalo padrão de processamento das alterações de arquivos. Uma atualização do perfil ocorre no carregamento, sem um processo separado que consulte o GitHub a cada hora. O monitor recebe a configuração efetiva ao iniciar.

### Precedência na prática

| Configuração publicada pelo professor | Efeito em uma atualização bem-sucedida |
| --- | --- |
| Campos explícitos de auditoria | Sobrescrevem os campos correspondentes no workspace. Assim, um `audit off` local pode ser revertido se o perfil publicado tiver `enabled = true`. |
| Tabela de auditoria parcial | Os booleanos omitidos preservam o valor que o aluno já tinha. Se `interval_seconds` estiver ausente, volta ao padrão de 20 segundos. |
| Tabela de auditoria ausente | O carregador recria os valores padrão: auditoria ligada, intervalo padrão e avisos desligados. |

Confirmei o comportamento dos campos omitidos chamando o carregador de perfis do Python localmente. A atualização distribui **configuração**. O vínculo não envia as versões capturadas ao professor. O perfil do professor pode ser contraposto a uma configuração local até o próximo carregamento que atualize o vínculo.

Fontes: [leitura e validação do vínculo](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/linked_profile.py:42), [regra de mesclagem dos campos](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/repository_data.py:46), [atualização no carregamento](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/repository_config.py:218), [desvinculação](/home/tiger/dropbox/gits/tools/tko/src/tko/cli/cli_profile.py:82).

## Como as versões são gravadas

- `tko open` e a abertura de um aluno pelo fluxo `review` iniciam um monitor com a configuração do workspace. O coletor tenta tomar o lock `.tko/audit-runtime.lock`. Uma segunda abertura interativa pode prosseguir com o coletor existente. Uma segunda chamada a `audit init` falha com a indicação de que já existe um coletor. O arquivo `.tko/audit-runtime.json` registra PID e data de início do coletor ativo.
- O monitor observa eventos de criação e alteração. As alterações do mesmo caminho são agrupadas até o próximo ciclo. O TKO associa cada arquivo à atividade cuja pasta o contém, preferindo a pasta mais específica. O coletor filtra arquivos de mais de 1 MiB, binários com sufixos conhecidos, temporários, imagens e vários artefatos internos. Exclusões de arquivo não geram uma versão.
- O TKO pula conteúdo repetido e versões cujo intervalo mínimo ainda não foi atingido. O watcher não faz uma varredura inicial de todos os arquivos. Seu encerramento para a observação sem uma gravação final explícita dos eventos pendentes.
- O registro de tempo de edição é outro observador no mesmo monitor. Tem intervalo padrão de 300 segundos. Desativar a captura de versões com `repo audit off` não desativa esse observador no fluxo normal de abertura.

Fontes: [coordenação por workspace](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/audit_coordinator.py:16), [ciclo do coletor](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/repository_watcher.py:28), [eventos e filtros](/home/tiger/dropbox/gits/tools/tko/src/tko/logger/file_monitor.py:20), [filtro e gravação](/home/tiger/dropbox/gits/tools/tko/src/tko/logger/audit_tracker.py:42).

## Onde ficam os registros e como consultar

Para a atividade `prof@labs/motoca` e o arquivo `src/py/draft.py`, o layout atual é:

```text
.tko/history/prof/labs/motoca/
├── events.jsonl
└── files/
    └── src/py/draft.py.jsonl
```

O `events.jsonl` recebe eventos `audit` com o horário e a lista de arquivos versionados. Cada arquivo tem seu próprio histórico JSONL. Um registro `full` guarda o texto completo comprimido em gzip e codificado em Base64. Um registro `diff` guarda operações de inserção, exclusão e substituição de linhas. Também existem instantâneos antigos em texto puro e históricos de patches em `.json`.

- `tko tool timeline [CAMINHOS...]` reconstrói as versões e abre a navegação e os diffs com `fzf`.
- `tko tool unpack ARQUIVO.jsonl` ou `tko tool unpack ARQUIVO.json` extrai as versões para arquivos separados em uma pasta temporária.

O RKO interpreta o evento legado `audit` no histórico de atividade. As novas gravações usam um `events.jsonl` por atividade, preservando a leitura dos segmentos por hora já existentes. O Tester e o watcher versionam arquivos locais; `repo audit on|off|status` controla a auditoria contínua e `debug audit capture` faz uma captura pontual para diagnóstico. Os conteúdos ficam em `files/` e o evento registra a origem. `tool unpack` e `tool timeline` leem tanto o JSONL do RKO quanto o histórico antigo de patches `.json` do Python. Para o formato antigo, o último item contém o snapshot completo e os patches anteriores são aplicados em ordem inversa para reconstruir cada versão. A timeline mostra os labels originais. A navegação no Ratatui renderiza a comparação lado a lado sem depender do Delta. As teclas `1` e `2` alternam entre 10 linhas de contexto e o arquivo completo.

Fontes: [localização dos históricos](/home/tiger/dropbox/gits/tools/tko/src/tko/repository/repository_paths.py:93), [formato das versões](/home/tiger/dropbox/gits/tools/tko/src/tko/logger/versions_writer.py:83), [reconstrução para consulta](/home/tiger/dropbox/gits/tools/tko/src/tko/cli/audit_preview.py:22), [leitura de eventos no Rust](../../src/repository.rs).

## Escopo inicial do RKO

O porte inclui a ativação da auditoria, o intervalo de captura, a gravação das versões e as ferramentas de consulta e extração. Os pop-ups e o comando `audit notifications` ficam fora do escopo inicial. O RKO deve aceitar e preservar `notifications` ao editar um perfil usado também pelo Python. O valor desse campo é ignorado pelo coletor Rust.

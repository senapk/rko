# Compatibilidade com repositórios TKO antigos

Verificação feita em 2026-12-30 usando uma cópia temporária de `temp/2026-2-mcd-analu0905`. O diretório de origem não foi alterado. A cópia preservou configuração, atividades, logs, histórico atual e os arquivos legados presentes no repositório.

## Resultado observado

| Operação | Resultado na cópia |
|---|---|
| `rko --json task check poo/labs/animal poo/labs/carro poo/labs/motoca` | As três atividades foram lidas; reportaram respectivamente 4, 10 e 16 casos, linguagem `py`, README, código e assets. |
| `rko --json tool unpack .tko/history/poo/labs/animal/draft.py.json --output DIR` | Reconstruiu 9 snapshots do histórico antigo de patch `.json`. |
| `rko --json tool unpack .tko/history/poo/labs/carro/draft.py.json --output DIR` | Reconstruiu 7 snapshots do histórico antigo de patch `.json`. |
| `rko --json debug history migrate-legacy --dry-run` | Reconheceu a pasta antiga de logs e informou `would_migrate`, sem escrever. |
| `rko --json debug history migrate-legacy` | Terminou sem erro. Os eventos já existentes foram deduplicados; o relatório contou 0 novos eventos. |
| Repetir `debug history migrate-legacy` | Terminou sem erro e continuou idempotente. |
| `rko --json debug history migrate poo@labs/animal --dry-run` | Reconheceu a atividade como `already_migrated`, pois já existe `events.jsonl`. |
| `rko --json debug history migrate poo@labs/<atividade>` para as sete pastas com `track.csv` | Importou os registros ausentes para `events.jsonl`; preservou os pares arquivo/timestamp usados na execução. Uma segunda execução reportou `already_migrated` para todas. Os CSVs permaneceram no lugar. |

Os JSON legados continuaram presentes após a leitura. A comparação recursiva entre a cópia e a origem mostrou que os comandos acima não alteraram os arquivos do repositório. Os diretórios de saída do `tool unpack` foram criados fora da cópia.

## Compatibilidade confirmada

- Leitura de atividades materializadas com README, `src/<lang>`, casos e assets.
- Reconstrução de versões no formato histórico de patches `.json` por `tool unpack`. A timeline desse formato também possui testes de fixture em `tests/audit_versions.rs`.
- Leitura do histórico novo `events.jsonl` junto a arquivos JSONL de versões por arquivo.
- Migração de `run.json`, `track.jsonl` e `track.csv` por atividade, e de `.tko/history.csv` e `.tko/log/*.log` no nível do repositório. A migração preserva os arquivos legados e é repetível.
- Na importação de `track.csv`, o RKO guarda tanto a lista de caminhos em `files` quanto os valores originais `arquivo:timestamp` em `file_stamps`. Esses timestamps identificam a versão exata que estava envolvida em cada execução; a migração não reconstrói os arquivos automaticamente.

## Limitação encontrada

Entradas inválidas em `track.csv` bloqueiam a gravação parcial e reportam o caminho e a linha; os casos estão cobertos em testes de repositório e CLI. A migração mantém os CSVs de origem como cópia recuperável.

## Migração e rollback

1. Faça uma cópia integral do repositório, incluindo `.tko`, antes de migrar dados reais.
2. Rode primeiro `rko --json debug history migrate SOURCE@TASK --dry-run` ou `rko --json debug history migrate-legacy --dry-run` e confira os caminhos do relatório.
3. Rode a migração na cópia. Os comandos atuais mantêm os arquivos legados como fonte de recuperação e acrescentam o histórico novo; não apagam os originais.
4. Se a saída não estiver correta, interrompa o uso daquela cópia e restaure a cópia integral anterior. Não apague eventos novos manualmente: eles podem conter dados legítimos posteriores à migração.
5. Só substitua o workspace de trabalho depois de conferir listagem, tarefas, históricos e versões reconstruídas.

Não existe comando automático de rollback para remover eventos migrados seletivamente. A cópia integral anterior é o ponto de restauração seguro.

## Próxima etapa

Fechar a comparação de seleção de alvos do `run` com Python e validar o comportamento em terminal interativo e redirecionado.

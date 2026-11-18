# Análise das dependências estáticas

Gerado por `python tools/analyze_dependencies.py`. Origem → dependência. Ciclos são componentes fortemente conexos com mais de um módulo; não são necessariamente ciclos de execução.

2 componentes cíclicos; 12 módulos envolvidos.

## Componentes cíclicos

### Componente 1 — 10 módulos

- `tko.cmds.cmd_run`
- `tko.tester`
- `tko.tester.tester`
- `tko.tester.tester_executor`
- `tko.tester.tester_navigator`
- `tko.tester.tester_run_mode_service`
- `tko.tester.tester_top_bar`
- `tko.ui_textual`
- `tko.ui_textual.app`
- `tko.ui_textual.tester_app`

### Componente 2 — 2 módulos

- `tko.i18n`
- `tko.i18n.message`

## Módulos mais importados

| Módulo | Importadores |
|---|---:|
| `tko.i18n` | 64 |
| `tko.util.rt` | 51 |
| `tko.util.console` | 44 |
| `tko.config.settings` | 44 |
| `tko.game.task` | 40 |
| `tko.repository.repository` | 37 |
| `tko.util.decoder` | 23 |
| `tko.run.unit` | 20 |
| `tko.util.git_hub_url` | 14 |
| `tko.game.quest` | 14 |
| `tko.config.run_settings` | 13 |
| `tko.run.wdir` | 12 |
| `tko.util.symbols` | 12 |
| `tko.logger.log_item_base` | 12 |
| `tko.enums.execution_result` | 12 |

## Saídas do loader

| Origem | Dependência |
|---|---|
| `tko.loader.cio_parser` | `tko.run.unit` |
| `tko.loader.dir_parser` | `tko.i18n` |
| `tko.loader.dir_parser` | `tko.run.unit` |
| `tko.loader.dir_parser` | `tko.util.decoder` |
| `tko.loader.dir_parser` | `tko.util.pattern_loader` |
| `tko.loader.loader` | `tko.i18n` |
| `tko.loader.loader` | `tko.run.unit` |
| `tko.loader.loader` | `tko.util.console` |
| `tko.loader.loader` | `tko.util.decoder` |
| `tko.loader.loader` | `tko.util.pattern_loader` |
| `tko.loader.test_discovery` | `tko.run.unit` |
| `tko.loader.tio_parser` | `tko.run.unit` |
| `tko.loader.toml_parser` | `tko.i18n` |
| `tko.loader.toml_parser` | `tko.util.console` |
| `tko.loader.toml_parser` | `tko.util.decoder` |

## Limitações

O mapa inclui imports em ramos condicionais e dentro de funções. Resolução de imports não mede chamadas, inicialização efetiva, frequência nem estado compartilhado. Revisar cada fronteira antes de refatorar.

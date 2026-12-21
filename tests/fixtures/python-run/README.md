# Referência de execução do TKO Python

As entradas e soluções vêm de `tests/03_run/{fup,poo,lang,cmd,overflow}` do TKO Python. O arquivo `expected.json` registra a saída e o estado de cada caso observado com `TioParser.parse_tio` e `UnitRunner.run_unit`. Para erros de execução, o registro compara o estado e o formato do diagnóstico, pois os detalhes do processo podem variar com o sistema.

O teste Rust executa as soluções em diretórios temporários. A configuração TOML do caso `cmd` adapta o mesmo arquivo solver.mk ao mecanismo de configuração do RKO. O caso `overflow/exception.py` é executado diretamente para conferir que o diagnóstico aparece uma única vez no diff do Tester.

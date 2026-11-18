# Decisão 0006 — Interface English-only na migração Rust

## Contexto

O TKO original mantém português e inglês em cada mensagem e resolve a variante em
tempo de execução. Esse mecanismo duplica textos, labels, diagnósticos e cenários de
teste em praticamente todos os comandos e componentes de apresentação.

Na conversão Rust, o público-alvo principal é técnico e os identificadores internos,
formatos de configuração, comandos e conceitos do projeto já usam inglês. A futura
interface browser também poderá adotar uma camada própria de apresentação.

## Decisão

A interface Rust será English-only durante a migração e na primeira versão terminal.

- Textos de CLI, logs, diagnósticos e ajuda serão escritos diretamente em inglês.
- Strings específicas permanecerão como constantes locais ao módulo que as utiliza.
- Não haverá `Msg`, `RT`, `TKO_LANG`, seleção de idioma ou resolução dinâmica nesta fase.
- O domínio, parsers, executor, solver, repositório e histórico não carregarão estado de idioma.
- A futura internacionalização, se necessária, ficará restrita à camada de apresentação e
  poderá usar chaves/catalogação sem alterar o domínio.

## Consequências

- Menor acoplamento e menos código incidental nos casos de uso.
- Testes de CLI têm uma saída textual única e mais estável.
- Labels, diagnósticos e documentação ficam uniformes para o público técnico.
- A compatibilidade textual com mensagens em português do Python deixa de ser objetivo;
  a compatibilidade funcional continua sendo preservada.
- Uma eventual tradução posterior será uma mudança explícita de escopo, não uma
  dependência implícita da arquitetura atual.

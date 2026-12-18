# Repositório semestral e avaliação por prazo

## Objetivo

Manter um único repositório privado por aluno durante o semestre. O professor seleciona atividades de um catálogo próprio ou compartilhado e define os prazos por atividade. O aluno pode continuar estudando e alterando o código após o prazo.

## Fluxo proposto

1. O professor mantém um template e uma lista de usuários GitHub.
2. Um script autenticado com `gh` cria os repositórios privados na organização e concede `Write` aos respectivos alunos.
3. O perfil da turma referencia os catálogos, seleciona atividades e define abertura, prazo e política de auditoria.
4. O aluno baixa e executa as atividades pelo TKO e sincroniza seu repositório com Git.
5. O analisador consulta a atividade do repositório no GitHub, seleciona o último estado da branch definida recebido até o prazo e recupera a pasta da atividade naquele SHA.
6. O analisador executa os testes nessa revisão isolada e registra prazo, SHA, horário do push e resultado.

## Responsabilidades

- **Catálogo** — enunciados, código inicial e testes publicáveis.
- **Perfil da turma** — seleção de atividades, datas, fontes e configuração de auditoria.
- **Workspace do aluno** — soluções e histórico de todo o semestre.
- **Auditoria TKO** — registra continuamente a evolução local, inclusive após os prazos.
- **Analisador** — escolhe a revisão elegível pelo horário do push no GitHub e avalia a atividade.
- **Automação GitHub** — cria repositórios e administra permissões.

## Referência temporal

Consultar `GET /repos/{owner}/{repo}/activity` com `gh api`. A resposta documenta `pushed_at`, `before`, `after`, `ref` e tipo de atividade. Usar o horário do GitHub e o SHA `after` da atualização elegível da branch. As datas dos commits podem ser alteradas localmente. O histórico Git e os snapshots locais servem para outras análises.

Exemplo: prazo às 15h, push às 14h58 e outro às 15h20. A avaliação usa o SHA das 14h58, mesmo que a pasta tenha sido alterada depois.

## Proteção do histórico

Conceder `Write` ao aluno e manter administração com o professor. Quando o plano GitHub permitir, proteger a branch de avaliação contra force push e exclusão, sem exigir pull request para pushes normais. Verificar permissões herdadas e de bypass. A disponibilidade de proteções em repositórios privados depende do plano.

## Checklist de implementação

- [ ] Revisar o script de criação de repositórios fornecido pelo professor.
- [ ] Definir o formato mínimo do perfil da turma e sua relação com os catálogos.
- [ ] Definir abertura, prazo, fuso horário e tratamento de alterações de prazo.
- [ ] Implementar consulta paginada ao histórico de atividade via `gh` ou API.
- [ ] Definir regras para ausência de push, exclusão de branch, merges e force pushes.
- [ ] Recuperar a pasta da atividade pelo SHA sem modificar o workspace do aluno.
- [ ] Executar testes e registrar evidências suficientes para reproduzir a avaliação.
- [ ] Automatizar proteção da branch quando disponível e verificar falhas de configuração.
- [ ] Testar com duas atividades de prazos diferentes no mesmo repositório.

## Limitações e validações

A consulta depende da disponibilidade e retenção dos dados no GitHub. Validar a janela efetiva de consulta antes de depender dela para avaliações tardias. Preservar os SHAs e, quando necessário, uma cópia dos objetos selecionados em armazenamento controlado pelo professor. Não presumir que um SHA antigo continuará acessível após reescrita ou exclusão.

O calendário do TKO orienta a apresentação das atividades. Arquivos já baixados permanecem legíveis e editáveis. Para impedir divulgação antecipada, publicar o material apenas na abertura. Para avaliação, considerar a versão remota elegível conforme a política definida.

## Referências

- [GitHub — List repository activities](https://docs.github.com/en/rest/repos/repos#list-repository-activities)
- [GitHub — Protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
- [GitHub — Repository rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)

# Guia do professor: publicar uma turma no GitHub com RKO

Este guia mostra como criar um repositório de curso que reúne atividades locais, conecta atividades mantidas em outros repositórios e publica um perfil para os alunos. O conteúdo da atividade continua sendo Markdown e arquivos de apoio; o RKO lê o índice e os arquivos diretamente do GitHub.

## 1. Criar o repositório no GitHub

No GitHub, crie um repositório para a turma, por exemplo `poo-2026-2`. Escolha público ou privado conforme a política do curso. Alunos precisam conseguir clonar o repositório e todas as fontes Git configuradas nele.

Clone o repositório e inicialize o RKO na raiz:

```bash
git clone https://github.com/SEU-USUARIO/poo-2026-2.git
cd poo-2026-2
rko init .
```

O RKO cria `.tko/repository.toml` e configura `README.md` como índice de autoria. Esse índice também é o material de entrada da fonte `prof` que os alunos recebem ao vincular o perfil.

## 2. Adicionar atividades mantidas neste repositório

Organize cada atividade em uma pasta com `README.md`. Os arquivos de teste e os recursos usados pela atividade podem ficar junto dela:

```text
poo-2026-2/
├── .tko/
│   └── repository.toml
├── README.md
├── labs/
│   ├── classes/
│   │   ├── motoca/
│   │   │   ├── README.md
│   │   │   ├── cases.toml
│   │   │   ├── assets/
│   │   │   ├── src/
│   │   │   │   └── py/
│   │   │   │       ├── solution.py
│   │   │   │       └── instructions.md
│   │   │   ├── starter/
│   │   │   │   └── py/
│   │   │   │       └── main.py
│   │   │   ├── local.sh
│   │   │   └── .cache/
│   │   │       ├── starter/py/main.py
│   │   │       ├── README.html       # quando build --moodle
│   │   │       └── tests.vpl         # quando build --moodle
│   │   └── conta-bancaria/
│   │       ├── README.md
│   │       ├── cases.toml
│   │       └── src/
│   │           └── java/
│   │               └── Solution.java
│   └── projetos/
│       └── catalogo/
│           ├── README.md
│           └── cases.toml
└── extra/
    └── aquecimento/
        └── README.md
```

O `README.md` de cada tarefa contém o enunciado. Os casos de teste e imagens podem usar os formatos e caminhos reconhecidos pelo RKO. O código da resposta fica em `src/<linguagem>/`; instruções em Markdown nessa pasta são abertas junto com o README quando o aluno usa **View files**. Para gerar ou sincronizar as entradas do índice principal:

```bash
rko build index README.md --from labs --from extra
```

O comando descobre as pastas que contêm `README.md` e inclui links relativos no `README.md` da raiz. Rode novamente depois de adicionar atividades ou mover pastas. Confira o resultado antes de publicar:

```bash
rko repo source list
rko repo list
```

### Respostas, starters e artefatos gerados

Dentro de cada atividade, mantenha separadas as respostas de referência e o código inicial entregue ao aluno:

```text
motoca/
├── README.md                 # enunciado e instruções comuns
├── cases.toml                # casos de teste, quando usados
├── assets/                   # imagens e outros recursos do enunciado
├── src/
│   └── py/
│       ├── solution.py       # resposta de referência completa
│       └── instructions.md   # instruções adicionais para Python
├── starter/                    # fonte opcional do starter fixo
│   └── py/
│       └── main.py           # starter fixo escrito pelo professor
├── local.sh                  # preparação opcional da atividade
└── .cache/                   # saídas geradas pelo build; pode ser recriada
```

O `rko build task` escolhe o starter **independentemente para cada linguagem**:

- Se existir `starter/<linguagem>/`, copia essa pasta sem aplicar o filtro.
- Caso contrário, aplica o filtro aos arquivos de resposta em `src/<linguagem>/` para gerar o starter.
- Uma linguagem presente somente em `starter/` também é incluída.

Assim, o professor pode manter um starter fixo para Python e deixar que outra linguagem gere o starter a partir da resposta filtrada. `src/` continua sendo a fonte das respostas; `.cache/starter/` é apenas a cópia pronta para distribuição. O build limpa `.cache` antes de reconstruí-la. `local.sh`, se existir, roda antes da seleção/cópia/filtro dos starters; o `mdpp` atualiza o README depois dessas etapas.

Para preparar os starters localmente:

```bash
rko build task labs/classes/motoca
```

Para também gerar os artefatos de publicação Moodle:

```bash
rko build task labs/classes/motoca --moodle
```

Os arquivos em `.cache` são derivados e podem ser gerados novamente a partir do README, assets, `starter/`, `src/` e `local.sh`.

Também é possível editar o índice raiz manualmente. Mantenha os links relativos apontando ao `README.md` da tarefa, por exemplo `[Motoca](labs/classes/motoca/README.md)`, e inclua a marcação de modo/pontuação que a atividade requer.

## 3. Conectar um repositório de atividades remoto

Use `rko repo source add` para adicionar uma fonte Git ao perfil do professor. Informe o caminho GitHub do índice, incluindo branch e arquivo. Os aliases `@fup`, `@ed` e `@poo` também apontam para os índices padrão dessas disciplinas. Por exemplo:

```bash
rko repo source add algoritmos https://github.com/DEPARTAMENTO/algoritmos/blob/main/README.md
```

O índice remoto deve listar atividades do próprio repositório. O perfil vinculado do aluno normaliza fontes GitHub que apontam para a raiz ou para uma branch, mas, no repositório do professor, use o formato `blob/BRANCH/README.md` para que a fonte também possa ser lida diretamente pelo RKO.

Fontes locais adicionais podem ser passadas ao `rko build index` para aparecerem no índice principal. O vínculo do aluno preserva a fonte de autoria local `labs` e importa fontes remotas Git; fontes locais extras do professor não são copiadas como fontes separadas.

## 4. Definir o perfil publicado

Edite `.tko/repository.toml`. A configuração inicial já tem a fonte local `labs` apontando para `README.md`. Ajuste a seção `[profile]` com o nome do curso e a linguagem padrão. O RKO usa a linguagem configurada em sua instalação; os códigos comuns são `py`, `java`, `cpp`, `c`, `js`, `ts`, `go`, `rust`, `kt` e `hs`.

Exemplo:

```toml
version = "0.3"

[profile]
name = "Programação Orientada a Objetos — 2026.2"
authoring_source = "labs"
language = "java"

[profile.sources.labs]
uri = "README.md"
writeable = true
type = "local"

[profile.sources.algoritmos]
uri = "https://github.com/DEPARTAMENTO/algoritmos/blob/main/README.md"
writeable = false
type = "git"

[profile.audit]
enabled = true
interval_seconds = 20
```

As fontes declaradas em `[profile.sources]` devem apontar a índices válidos. A fonte indicada em `authoring_source` precisa ser local. `labs` e `prof` são nomes reservados para a conversão do perfil do aluno. O exemplo representa o resultado de configurar as fontes; se você já usou `rko repo source add`, edite a tabela que o comando criou em vez de repetir a mesma tabela. Não coloque preferências de interface ou estado de navegação nesta configuração: esses valores permanecem locais ao aluno.

Se o RKO já criou as tabelas de configuração, preserve as outras opções existentes e edite apenas os campos necessários. A auditoria publicada é aplicada ao workspace do aluno quando o perfil atualiza; ela não envia os arquivos ou o histórico do aluno ao professor.

## 5. Validar e publicar

Antes de enviar ao GitHub, confira as fontes e abra o repositório localmente:

```bash
rko repo source list
rko repo list
rko tui
```

Depois faça commit e push:

```bash
git add README.md .tko/repository.toml labs extra
git commit -m "Publica atividades da turma"
git push origin main
```

Inclua no commit as pastas locais de atividade e os respectivos testes/assets. Não inclua cópias de trabalho de alunos, credenciais ou arquivos pessoais.

## 6. Orientar os alunos a vincular o perfil

Envie aos alunos a URL do repositório da turma. Em um diretório de trabalho novo, eles podem inicializar e vincular em um comando:

```bash
rko init ./poo-2026-2 --profile https://github.com/SEU-USUARIO/poo-2026-2
cd ./poo-2026-2
rko tui
```

Para um workspace RKO já existente:

```bash
rko repo profile link https://github.com/SEU-USUARIO/poo-2026-2
rko repo profile status
```

O RKO verifica o perfil ao carregar o repositório quando o intervalo venceu, que é de 60 minutos por padrão. O professor publica alterações com Git; o aluno também pode solicitar atualização imediata com `rko repo profile update`. `rko repo profile unlink` mantém as configurações já aplicadas e remove o vínculo.

## Fluxo resumido

```text
Professor: cria tarefas e README.md
         → gera o índice raiz com `rko build index`
         → configura fontes e perfil em `.tko/repository.toml`
         → publica no GitHub

Aluno:    vincula a URL do curso
         → RKO lê o perfil e monta a fonte `prof`
         → TUI/Web lista atividades locais e remotas
         → download materializa a atividade no workspace do aluno
```

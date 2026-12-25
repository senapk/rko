# Estados do `rko git sync`

`git sync` não mantém uma sessão de sincronização em memória. Cada execução consulta o estado atual do repositório e executa a próxima etapa possível. Se um merge precisa de edição manual, o comando termina; quando o aluno roda `rko git sync` de novo, o RKO examina novamente os arquivos e continua a partir do estado persistido pelo Git.

```mermaid
flowchart TD
    A[Iniciar rko git sync] --> B{É um repositório Git?}
    B -- não --> E1[Mostrar erro e parar]
    B -- sim --> C{Tem origin?}
    C -- não --> E2[Mostrar erro e parar]
    C -- sim --> D{Há merge pendente?}

    D -- sim --> M1[Adicionar resoluções ao índice]
    M1 --> M2{Há arquivos não resolvidos ou marcadores?}
    M2 -- sim --> M3[Listar apenas arquivos pendentes e orientar]
    M3 --> M4[Parar; próxima chamada reavalia o estado]
    M2 -- não --> M5[Concluir commit do merge]
    M5 --> M6[Parar; próxima chamada verifica fetch e push]

    D -- não --> F1{Branch atual é main?}
    F1 -- não --> E3[Mostrar branch esperada e parar]
    F1 -- sim --> F2{Identidade Git configurada?}
    F2 -- não --> F3[Pedir nome e email]
    F2 -- sim --> G[Mostrar status local]
    F3 --> G
    G --> H{Há alterações locais?}
    H -- não --> I[Buscar atualizações do curso]
    H -- sim --> J{Aluno confirma salvamento?}
    J -- não --> E4[Parar sem fetch nem push]
    J -- sim --> K[Criar commit local]
    K --> I
    I --> L{origin/main tem commits novos?}
    L -- não --> P{Há commits locais para enviar?}
    L -- sim --> N{Fast-forward possível?}
    N -- sim --> O[Fast-forward]
    N -- não --> Q[Tentar merge automático]
    Q -- sucesso --> P
    Q -- conflito --> R[Listar conflitos e orientar resolução]
    R --> M4
    O --> P
    P -- não --> Z[Concluir: atualizado]
    P -- sim --> S[Push para origin]
    S -- sucesso --> Z
    S -- falha --> E5[Mostrar erro; próxima chamada reavalia]
```

## Verificações de conflito

O Git informa arquivos ainda não resolvidos no índice. Ao retomar um merge, o RKO também procura marcadores `<<<<<<<` e `>>>>>>>` nos arquivos staged: `git add -A` pode limpar o estado de conflito do índice mesmo quando esses marcadores continuam no conteúdo. A sincronização só cria o commit de merge quando as duas verificações estão limpas.

Estados terminais são intencionais: recusar o commit não busca atualizações; conflito manual encerra a chamada; concluir um merge pendente também encerra a chamada. O aluno executa `rko git sync` novamente para que o comando reavalie e avance.

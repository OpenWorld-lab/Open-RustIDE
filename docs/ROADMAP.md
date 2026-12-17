# Roteiro

O trabalho anda em ciclos curtos: inspecionar, entender, achar o problema, planejar, implementar, testar, revisar e otimizar. Cada ciclo termina com tudo compilando, testado e no `main`.

## Ciclo 1 — Fundação (feito)

- Zero avisos do compilador e do clippy (29 conversões que virariam erro no Rust corrigidas).
- Nome Open RustIDE em todo o código, pasta de dados e comandos.
- Identidade Open World: logo própria, temas Open World Escuro e Claro, cantos e sombras da marca.
- Testes de ponta a ponta do LSP e do DAP com servidores roteirizados em Rust.
- CI no Windows e no Linux com formatação, clippy, testes e build de release.

## Ciclo 2 — Pronto para o padrão Open World

- Interface em português do Brasil (menus, comandos, mensagens, configurações).
- Tela de licenças com o crédito de cada dependência.
- `--self-test` (abre, carrega um projeto, fecha) e prints em 1360 px e 900 px.
- Workflow de release com portão de qualidade, `build.json` com SHA-256 e instalador.
- Atualização automática.
- Ícone embutido no `.exe`.

## Ciclo 3 — Desempenho medido

- Benchmarks reproduzíveis em `benches/`: abrir, tempo até poder digitar, memória, arquivo de 100 MB, busca no projeto, digitação com o arquivo grande aberto.
- Comparação com outros editores na mesma máquina e nas mesmas condições, com o método publicado. Nenhuma afirmação de "mais rápido" sem esse número.
- Buffer em árvore balanceada se as medições mostrarem o gargalo.

## Ciclo 4 — Edição profissional

- Quebra de linha e dobra de código.
- Editor de diferenças lado a lado.
- Snippets, ações de código, inlay hints, tokens semânticos.

## Ciclo 5 — Sintaxe de verdade

- Gramáticas TextMate (com `fancy-regex` ou Oniguruma) e tree-sitter atrás da interface `Tokenizer`.

## Decisão em aberto — extensões

Rodar extensões existentes exige um runtime de JavaScript, e o projeto é todo em Rust. As opções são: (a) um host de extensões em JavaScript embutido (por exemplo um motor JS escrito em Rust), (b) extensões nativas próprias (Rust/WASM) mais o que já é declarativo (temas, linguagens, snippets), ou (c) os dois. Precisa de decisão antes de começar.
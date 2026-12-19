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

## Extensões — próximos passos

O código das extensões já roda em Node.js, num processo separado (`extension-host/host.js`). A API coberta hoje: comandos, mensagens, barra de status, canais de saída, configurações, escolhas rápidas, caixa de texto e área de transferência. Falta:

- Mais provedores vindos de extensões: ações de código, renomear, símbolos e lentes de código (conclusão, hover, definição, formatação e diagnósticos já funcionam).
- Webviews, árvores de visualização próprias e controle de versão de extensões.
- Snippets: campos espelhados (o mesmo `$1` em dois lugares muda junto) e transformações.
- Atualizar extensões sozinho, sem clicar (hoje avisa e atualiza com um clique).
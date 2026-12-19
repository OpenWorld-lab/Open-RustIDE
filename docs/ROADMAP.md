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

- Feito: benchmarks reproduzíveis (`examples/bench.rs`, `OPEN_RUSTIDE_TIMING`) e resultados em `docs/BENCHMARKS.md`. A medição achou e corrigiu a digitação lenta em arquivos grandes.
- Falta medir: busca no projeto inteiro em disco e tempo de abertura a frio (após reiniciar).
- Comparação com outros editores na mesma máquina e nas mesmas condições, com o método publicado. Nenhuma afirmação de "mais rápido" sem esse número.
- Árvore de pedaços para tirar o custo linear de desfazer (≈ 120 µs em 10 MB) e o pico da compactação (16 ms).
- Reduzir o primeiro quadro (≈ 290 ms, atlas de fontes).

## Ciclo 4 — Edição profissional

- Quebra de linha e dobra de código.
- Editor de diferenças lado a lado.
- Snippets, ações de código, inlay hints, tokens semânticos.

## Ciclo 5 — Sintaxe de verdade

- Gramáticas TextMate (com `fancy-regex` ou Oniguruma) e tree-sitter atrás da interface `Tokenizer`.

## Extensões — próximos passos

O código das extensões já roda em Node.js, num processo separado (`extension-host/host.js`). A API coberta hoje: comandos, mensagens, barra de status, canais de saída, configurações, escolhas rápidas, caixa de texto e área de transferência. Falta:

- Mais provedores vindos de extensões: símbolos e lentes de código (conclusão, hover, definição, formatação, diagnósticos, ações de código e renomear já funcionam).
- Prévia do renomear com marcar/desmarcar cada alteração e renomear arquivos (`documentChanges` com create/rename).
- Webviews, árvores de visualização próprias e controle de versão de extensões.
- Snippets: campos espelhados (o mesmo `$1` em dois lugares muda junto) e transformações.
- Atualizar extensões sozinho, sem clicar (hoje avisa e atualiza com um clique).
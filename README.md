<p align="center"><img src="docs/imagens/logo.png" width="96" alt="Logo do Open RustIDE"></p>

<h1 align="center">Open RustIDE</h1>

<p align="center">Editor de código nativo, feito inteiro em Rust, da família <b>Open World</b>.</p>

<p align="center"><a href="https://github.com/OpenWorld-lab/Open-RustIDE/actions/workflows/ci.yml"><img src="https://github.com/OpenWorld-lab/Open-RustIDE/actions/workflows/ci.yml/badge.svg" alt="CI"></a></p>

> **Em desenvolvimento.** Ainda não há versão para baixar: por enquanto, compile pelo código (abaixo). O que vem em cada ciclo está no [roteiro](docs/ROADMAP.md).

![Open RustIDE](docs/imagens/open-rustide.png)

![Tela de boas-vindas do Open RustIDE](docs/imagens/boas-vindas.png)

## O que já funciona

- **Editor:** vários cursores, desfazer e refazer, comentar linhas, buscar e substituir, ir para a linha, minimapa.
- **Projeto:** explorador de arquivos, abas, editores lado a lado, abrir rápido por nome e paleta de comandos.
- **Busca em todo o projeto,** com substituição.
- **Git:** ver mudanças, preparar, descartar, commit, branches, pull e push, e as linhas alteradas marcadas ao lado do código.
- **Terminal integrado.**
- **Linguagens:** cliente nativo do protocolo de linguagem (LSP), com erros e avisos, hover, completar, ir para a definição, referências, formatar, renomear e símbolos. Basta ter o servidor da linguagem instalado.
- **Depuração:** cliente nativo do protocolo de depuração (DAP), com breakpoints, pilha de chamadas, variáveis e console.
- **Configuração em JSON** (`settings.json`, `keybindings.json`, `launch.json`, `tasks.json`) e temas de cor no formato TextMate.
- Temas **Open World Escuro** e **Open World Claro**.

## Compilar

```
cargo run --release
```

Para rodar os testes: `cargo test --workspace`. Precisa do Rust 1.85 ou mais novo. No Linux, instale antes `libgtk-3-dev libxkbcommon-dev libwayland-dev`.

## Como é feito

Um workspace Rust em que só o crate raiz conhece a interface. Todo o resto é testável sozinho:

| Crate | Cuida de |
|---|---|
| `rustide-text` | texto (piece table), cursores, busca, diferenças |
| `rustide-config` | configurações e atalhos |
| `rustide-files` | árvore de arquivos, busca no projeto, observador |
| `rustide-rpc` | mensagens JSON-RPC sobre stdio |
| `rustide-lsp` / `rustide-dap` | clientes de linguagem e de depuração |
| `rustide-git` | git |
| `rustide-terminal` | terminal |
| `rustide-extensions` | temas e manifestos de extensão |
| `extension-host/` | processo em Node.js que roda o código das extensões |
| `rustide-syntax` | destaque de sintaxe incremental |
| `rustide-protocol-tests` | servidores de teste e testes de ponta a ponta dos protocolos |
| `open-rustide` (raiz) | a interface |

Por que cada coisa é assim: [docs/DECISOES.md](docs/DECISOES.md).

## Licença

MIT. Veja [LICENSE](LICENSE).
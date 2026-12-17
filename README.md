# Open RustIDE

Editor de código nativo, escrito em Rust, da família **Open World**.

> Estado: em desenvolvimento (importado do protótipo *Ferrite*). Ainda não há versão para baixar.

![Open RustIDE](shots/now.png)

## O que já funciona

- Editor com piece table, multicursor, desfazer/refazer, busca e substituição
- Explorador de arquivos, abas, divisão de editores, abrir rápido e paleta de comandos
- Configurações e atalhos em JSON (com camadas de usuário e de projeto)
- Temas de cor, incluindo temas instalados no formato TextMate
- Busca em arquivos, Git (stage, commit, branches, pull/push, diff no gutter)
- Terminal integrado (ConPTY), cliente LSP e cliente DAP nativos

## Compilar

```
cargo run --release
cargo test --workspace
```

Requer Rust 1.85 ou mais novo.

## Estrutura

| Crate | Responsável por |
|---|---|
| `ferrite-text` | buffer (piece table), modelo de texto, cursores, busca, diff |
| `ferrite-config` | JSONC, configurações, atalhos |
| `ferrite-files` | árvore, globs, observador, busca em texto, fuzzy |
| `ferrite-rpc` | framing JSON-RPC sobre stdio |
| `ferrite-lsp` / `ferrite-dap` | clientes de linguagem e de depuração |
| `ferrite-git` | integração com o git |
| `ferrite-terminal` | pty e tela VT |
| `ferrite-extensions` | manifestos, temas e configurações de linguagem |
| `ferrite-syntax` | tokenizador incremental |
| `ferrite` (raiz) | interface (eframe/egui) |

Plano técnico em [PLAN.md](PLAN.md).

## Licença

MIT — veja [LICENSE](LICENSE).
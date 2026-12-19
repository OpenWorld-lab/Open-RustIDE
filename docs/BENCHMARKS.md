# Medições de desempenho

Números medidos, com a máquina, o método e o comando para repetir. Nenhum número de
desempenho é citado em outro lugar sem estar aqui.

**Máquina:** Intel Core i5-13420H, 16 GB de RAM, Windows 11, build `--release` (LTO thin).
**Data:** 18/12/2026, versão 0.2.0.

## Núcleo do editor

Comando: `cargo run --release --example bench` ([examples/bench.rs](../examples/bench.rs)).

O texto é o próprio código Rust deste repositório repetido até o tamanho pedido, então o
conteúdo é realista e a execução é reproduzível. Cada caso é a mediana de 3 a 5 execuções; a
digitação mostra os percentis por tecla.

| Caso | Tamanho | Resultado |
|---|---|---|
| Abrir: decodificar e montar o modelo | 100 MB, 2,5 mi de linhas | 257 ms |
| Ler 10 mil linhas aleatórias | 100 MB | 2,2 ms (0,2 µs por linha) |
| Digitar 10 mil teclas em lugares aleatórios | 10 MB | p50 35 µs · p99 116 µs · máx 16 ms |
| Desfazer as 10 mil edições | 10 MB | 1,2 s (≈ 120 µs cada) |
| Buscar texto literal, todas as ocorrências | 100 MB | 34 ms |
| Buscar expressão regular | 100 MB | 18 ms |
| Colorir 100 mil linhas de Rust | 100 mil linhas | 100 ms (1 µs por linha) |
| Comparar 20 mil linhas com 1% alterado | 20 mil linhas | 95 ms |
| Abrir rápido: pontuar 100 mil caminhos | 100 mil caminhos | 62 ms |

"Abrir" não inclui a leitura do disco, que depende do SSD.

### O que a medição mudou

A primeira rodada mostrou digitação a **748 µs por tecla** (p50) num arquivo de 10 MB e
**9,7 s** para desfazer as 10 mil edições: cada edição descartava o índice de linhas e a
leitura seguinte o reconstruía inteiro. Agora o índice é atualizado só a partir do ponto
editado (teste `line_index_follows_random_edits` compara com a reconstrução em 3 mil edições
aleatórias). Resultado: **21× mais rápido** para digitar e **8× mais rápido** para desfazer.

### Pontos fracos conhecidos

- O máximo de 16 ms ao digitar é a compactação da tabela de pedaços, que roda a cada 8192
  pedaços e reescreve o documento. Em 10 MB isso custa um quadro, uma vez a cada milhares de
  edições.
- Desfazer ainda percorre a lista de pedaços inteira a cada passo (≈ 120 µs em 10 MB).
  Uma árvore de pedaços resolveria; está no roteiro.

## Abertura do aplicativo

Medido com `OPEN_RUSTIDE_TIMING=<arquivo>`, que grava os marcos em milissegundos desde o
início do processo. "Primeiro quadro" é quando o segundo quadro começa, ou seja, o primeiro já
foi mostrado. Perfil limpo (`OPEN_RUSTIDE_DATA_DIR`), mediana de 5 aberturas, janela oculta.

| Caso | Primeiro quadro | Memória em uso após 2 s |
|---|---|---|
| Sem pasta (tela de boas-vindas) | 608 ms | 138 MB |
| Abrindo a pasta deste repositório | 784 ms | 150 MB |
| Pasta e um arquivo de 2 mil linhas | 1075 ms | 162 MB |

Onde vai o tempo, sem pasta: cerca de 300 ms até a janela e o contexto OpenGL existirem
(marco `workbench_new`) e cerca de 290 ms no primeiro quadro, que monta o atlas de fontes e
envia as texturas. O executável tem 13,8 MB.

Para repetir no PowerShell:

```powershell
$env:OPEN_RUSTIDE_TIMING="$env:TEMP\tempo.txt"; $env:OPEN_RUSTIDE_DATA_DIR="$env:TEMP\perfil-limpo"; .\open-rustide.exe
```
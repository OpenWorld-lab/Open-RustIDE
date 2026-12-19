# Novidades

## Interface (em andamento)

- Toda a interface em português do Brasil: menus, paleta de comandos, barras, painéis, avisos, configurações e boas-vindas. Ids de comando e chaves de configuração continuam iguais.
- Nova tela de boas-vindas com a marca, ações em linhas com o atalho ao lado e pastas recentes.
- Títulos em Segoe UI Semibold (600) e fonte de símbolos para ✓ ↑ ↓ não virarem quadradinhos.
- Histórico do Git em uma linha por commit, cortado com reticências.
- `--screenshot` ganhou `--size LARGURAxALTURA` e `--scene` (editor, boas-vindas, busca, git, paleta, configuracoes, claro). A janela abre fora da tela.
- `OPEN_RUSTIDE_DATA_DIR` troca a pasta de dados, para prints e testes não usarem o perfil de ninguém.
- Corrigido: a fonte da interface não carregava no Windows.
- Visual refeito do zero. A barra lateral, os editores e o painel agora são cartões de cantos arredondados sobre um fundo mais escuro, com 6 px de respiro entre eles.
- Abas, itens da barra de atividades e abas do painel viram pílulas. O item ativo ganha o azul da marca.
- Barra de título com uma caixa central "Buscar arquivos e comandos" que abre a paleta. Atalhos aparecem como teclinhas em todo lugar.
- Paleta de comandos maior, com campo de busca próprio, linhas de 32 px e as letras encontradas em destaque.
- Configurações numa coluna centralizada: um cartão por opção, com o nome em português, a chave técnica embaixo e o controle à direita.
- Diálogos e avisos com cantos, sombra e botão principal azul. Apagar fica em vermelho.
- Textos de dica dos campos em cinza, para não parecerem texto digitado.
- A barra lateral se ajusta a janelas estreitas e a busca não transborda mais.
- Ícones de arquivo discretos (uma folha com a ponta dobrada, na cor da linguagem em tom suave) na árvore, nas abas e na busca, no lugar das bolinhas coloridas. Configurações, Git e imagens têm desenho próprio.
- Guias finas de indentação sempre visíveis na árvore de arquivos.
- Editor: cores por nível nos pares de colchetes (`editor.bracketPairColorization.enabled`), guias de indentação que atravessam linhas em branco e guia ativa realçada.
- Rolagem fixa: ao rolar, as linhas de abertura dos blocos em que você está ficam presas no topo e levam até elas com um clique (`editor.stickyScroll.enabled`).
- Voltar e Avançar entre os lugares visitados: setas na barra de título, menu Ir e Alt+← / Alt+→.
- Tema escuro em cinzas neutros, com cores de sintaxe mais legíveis.
- Explorador ganhou **Estrutura** (funções, tipos e blocos do arquivo, com o item onde está o cursor destacado; vem do servidor de linguagem ou, sem ele, de uma leitura própria para Rust, JS/TS, Python, Go e Markdown) e **Linha do tempo** (commits que mexeram no arquivo, com `há 3 dias`).
- Ícones novos: os da interface vêm do Lucide e os de arquivos e pastas vêm do Material Icon Theme (mais de mil tipos reconhecidos), desenhados a partir de SVG. Licenças em `assets/icons/LICENSES.md`.
- Servidor de linguagem mais completo: **ações de código e correções rápidas** (Ctrl+.), **assinatura da função** ao digitar `(` ou `,` (Ctrl+Shift+Espaço), **dicas no código** (tipos e nomes de parâmetros; `editor.inlayHints.enabled`) e **destaque das ocorrências** do símbolo sob o cursor. Edições pedidas pelo servidor (`workspace/applyEdit`) agora são aplicadas.
- Quando o servidor de linguagem para, aparece um aviso dizendo onde ver o motivo (e, para o rust-analyzer, como instalar).
- Correção: o pedido de dicas mandava uma linha além do fim do arquivo e o servidor recusava.
- **Diff lado a lado** no controle de versão: clicar num arquivo alterado mostra a versão anterior à esquerda e a atual à direita, alinhadas, com cores de sintaxe, contagem +/−, setas para a alteração anterior/próxima e `Abrir arquivo`. Arquivos preparados comparam HEAD com o índice.
- Lâmpada na margem: quando o servidor de linguagem (ou uma extensão) tem uma correção ou refatoração para a linha do cursor, aparece uma lâmpada amarela (mais apagada se não houver correção). Clicar nela ou Ctrl+. abre a lista. Testado com o rust-analyzer.
- Renomear (F2) agora pergunta ao servidor o que pode ser renomeado, já sugere o nome atual e mostra uma prévia com cada linha alterada, antes e depois, para confirmar com Enter. `editor.rename.preview` desliga a prévia.
- Extensões podem oferecer ações de código (`registerCodeActionsProvider`) e renomear (`registerRenameProvider`), usados quando não há servidor de linguagem.
- Digitar em arquivos grandes ficou 21× mais rápido e desfazer 8× (o índice de linhas agora é atualizado só a partir do ponto editado). Medições em `docs/BENCHMARKS.md`, com `cargo run --release --example bench` e `OPEN_RUSTIDE_TIMING` para a abertura.
- Snippets: os das extensões e os seus (`Preferências: configurar snippets do usuário`) aparecem na conclusão, com campos (`$1`, `${1:texto}`, escolhas), variáveis de arquivo e a indentação da linha; Tab pula para o próximo campo e Esc encerra.
- Atalhos declarados por extensões passam a valer; os seus em `keybindings.json` continuam valendo por cima.
- Atualizações de extensões: ao abrir Extensões, as instaladas são comparadas com o registro e ganham o botão Atualizar (`extensions.autoCheckUpdates`).
- Loja de extensões: a busca em Extensões também procura no Open VSX (registro aberto, `extensions.registry.url`) e instala com um clique.
- Extensões podem dar definição (F12) e formatação quando não há servidor de linguagem, e publicar diagnósticos, que aparecem no editor e em Problemas junto com os do servidor.
- Extensões agora veem os documentos abertos e o editor ativo, podem editar texto, abrir e salvar arquivos, e dar itens de conclusão e hover, que aparecem junto com os do servidor de linguagem.
- Instalar extensões de um arquivo `.vsix` (botão + em Extensões ou pela paleta) e desinstalar pela página da extensão.
- Blame na linha do cursor: autor, quando e a mensagem do commit, em texto apagado no fim da linha. Edições ainda não salvas aparecem como sem commit. Liga e desliga em `git.blame.editorDecoration.enabled`.
- Stash (guardar, recuperar, aplicar e apagar) e merge de branches pela paleta, com opção de cancelar o merge.
- Extensões com código rodam de verdade: o `main` de cada extensão roda em Node.js num processo separado, com a parte da API mais usada (comandos, mensagens, barra de status, canais de saída, configurações, escolhas rápidas e caixas de texto, área de transferência). Os comandos delas entram na paleta. O que a API ainda não cobre aparece em Saída › Extensões, em vez de falhar calado. Por padrão só rodam as extensões instaladas no Open RustIDE (`extensions.runCode`). Precisa do Node.js instalado.
- Depurador verificado de ponta a ponta com um adaptador real (debugpy): para no breakpoint, mostra variáveis, pilha de chamadas e console. As variáveis agora aparecem todas no mesmo estilo `nome: valor`. Para cada linguagem é preciso ter o adaptador instalado (`debug.adapters`).

## Ciclo 1 — Fundação

- O projeto agora se chama **Open RustIDE** e tem logo própria da família Open World: colchetes de código com um cursor ciano.
- Temas padrão **Open World Escuro** e **Open World Claro**, com as cores, cantos e sombras da marca. Quem tinha escolhido os temas antigos passa para os novos automaticamente.
- Zero avisos do compilador: 29 trechos que deixariam de compilar numa versão futura do Rust foram corrigidos, e o código morto saiu.
- Testes de ponta a ponta do servidor de linguagem e da depuração: 6 testes novos com servidores roteirizados.
- Verificação automática em todo push, no Windows e no Linux.
- As configurações ficam em `Open RustIDE` (antes `Ferrite`) e as extensões do usuário em `~/.open-rustide/extensions`.
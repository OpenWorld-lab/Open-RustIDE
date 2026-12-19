//! Default settings registry. Values marked "observed" match the defaults developers already
//! know from other editors (see docs/DECISOES.md); the rest are Open RustIDE's own.

use serde_json::{json, Value};

pub struct SettingDef {
    pub key: &'static str,
    pub default: fn() -> Value,
    pub description: &'static str,
    /// Allowed values for enum settings (shown as a drop-down in the settings editor).
    pub options: &'static [&'static str],
}

macro_rules! s {
    ($k:expr, $v:tt, $d:expr) => {
        SettingDef { key: $k, default: || json!($v), description: $d, options: &[] }
    };
    ($k:expr, $v:tt, $d:expr, [$($o:expr),*]) => {
        SettingDef { key: $k, default: || json!($v), description: $d, options: &[$($o),*] }
    };
}

pub fn default_font_family() -> &'static str {
    if cfg!(windows) {
        "Consolas, 'Courier New', monospace"
    } else if cfg!(target_os = "macos") {
        "Menlo, Monaco, 'Courier New', monospace"
    } else {
        "'Droid Sans Mono', monospace"
    }
}

pub fn registry() -> Vec<SettingDef> {
    vec![
        s!("editor.fontSize", (if cfg!(target_os = "macos") { 12 } else { 14 }), "Tamanho da fonte, em pixels."),
        SettingDef { key: "editor.fontFamily", default: || json!(default_font_family()), description: "Fonte do editor.", options: &[] },
        s!("editor.lineHeight", 0, "Altura da linha. 0 calcula pela fonte (×1,35, ou ×1,5 no macOS)."),
        s!("editor.tabSize", 4, "Quantos espaços vale um Tab."),
        s!("editor.insertSpaces", true, "Inserir espaços ao apertar Tab."),
        s!("editor.detectIndentation", true, "Descobrir a indentação pelo próprio arquivo."),
        s!("editor.wordWrap", "off", "Quebra de linha.", ["off", "on"]),
        s!("editor.lineNumbers", "on", "Números de linha.", ["on", "off", "relative"]),
        s!("editor.cursorBlinking", "blink", "Animação do cursor.", ["blink", "solid"]),
        s!("editor.cursorStyle", "line", "Formato do cursor.", ["line", "block", "underline"]),
        s!("editor.renderWhitespace", "selection", "Mostrar espaços em branco.", ["none", "selection", "all"]),
        s!("editor.renderLineHighlight", "line", "Destacar a linha atual.", ["none", "line"]),
        s!("editor.minimap.enabled", true, "Mostrar o minimapa."),
        s!("editor.bracketPairColorization.enabled", true, "Colorir pares de colchetes pelo nível de aninhamento."),
        s!("editor.inlayHints.enabled", "on", "Mostrar dicas do servidor de linguagem dentro do código (tipos, nomes de parâmetros).", ["on", "off"]),
        s!("editor.stickyScroll.enabled", true, "Fixar no topo as linhas dos blocos em que o cursor está ao rolar."),
        s!("editor.minimap.maxColumn", 120, "Máximo de colunas desenhadas no minimapa."),
        s!("editor.wordSeparators", "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?", "Caracteres que separam palavras."),
        s!("editor.autoClosingBrackets", "languageDefined", "Fechar parênteses e chaves sozinho.", ["languageDefined", "never"]),
        s!("editor.quickSuggestionsDelay", 10, "Espera, em ms, antes de mostrar sugestões."),
        s!("editor.hover.delay", 300, "Espera, em ms, antes de mostrar informações ao passar o mouse."),
        s!("editor.mouseWheelScrollSensitivity", 1, "Velocidade da roda do mouse."),
        s!("editor.fastScrollSensitivity", 5, "Velocidade da rolagem segurando Alt."),
        s!("editor.scrollBeyondLastLine", true, "Rolar além da última linha."),
        s!("editor.stopRenderingLineAfter", 10000, "Depois de quantos caracteres a linha para de ser desenhada."),
        s!("editor.formatOnSave", false, "Formatar ao salvar (pelo servidor de linguagem)."),
        s!("editor.rulers", [], "Réguas verticais nestas colunas."),
        s!("editor.emptySelectionClipboard", true, "Copiar a linha inteira quando nada está selecionado."),
        s!("files.autoSave", "off", "Salvar sozinho.", ["off", "afterDelay", "onFocusChange"]),
        s!("files.autoSaveDelay", 1000, "Espera, em ms, para salvar sozinho."),
        s!("files.exclude", {"**/.git": true, "**/.svn": true, "**/.hg": true, "**/.jj": true, "**/.DS_Store": true, "**/Thumbs.db": true}, "Padrões escondidos do explorador e da busca."),
        s!("files.trimTrailingWhitespace", false, "Remover espaços no fim das linhas ao salvar."),
        s!("files.insertFinalNewline", false, "Terminar o arquivo com uma linha em branco ao salvar."),
        s!("files.eol", "auto", "Fim de linha padrão.", ["auto", "\n", "\r\n"]),
        s!("files.hotExit", "onExit", "Reabrir arquivos não salvos na próxima vez.", ["off", "onExit"]),
        s!("search.maxResults", 20000, "Máximo de resultados da busca."),
        s!("search.exclude", {"**/node_modules": true, "**/bower_components": true, "**/*.code-search": true, "**/target": true}, "Padrões ignorados pela busca."),
        s!("search.useIgnoreFiles", true, "Respeitar o .gitignore na busca."),
        s!("terminal.integrated.scrollback", 1000, "Linhas que o terminal guarda."),
        s!("terminal.integrated.fontSize", 0, "Fonte do terminal (0 = a mesma do editor)."),
        s!("terminal.integrated.defaultProfile.windows", "PowerShell", "Shell no Windows.", ["PowerShell", "Command Prompt", "Git Bash"]),
        s!("terminal.integrated.cursorBlinking", false, "Piscar o cursor do terminal."),
        s!("workbench.colorTheme", "Open World Escuro", "Tema de cor."),
        s!("workbench.editor.enablePreview", true, "Um clique abre o arquivo em aba de pré-visualização."),
        s!("workbench.sideBar.location", "left", "Lado da barra lateral.", ["left", "right"]),
        s!("workbench.statusBar.visible", true, "Mostrar a barra de status."),
        s!("workbench.activityBar.visible", true, "Mostrar a barra de atividades."),
        s!("window.zoomLevel", 0, "Zoom (cada passo é 20%)."),
        s!("git.enabled", true, "Usar o Git."),
        s!("git.path", null, "Caminho do git."),
        s!("git.blame.editorDecoration.enabled", true, "Mostrar no fim da linha do cursor quem a mudou por último, quando e em qual commit."),
        s!("git.autofetch", false, "Buscar atualizações do remoto de tempos em tempos."),
        s!("git.autofetchPeriod", 180, "Segundos entre essas buscas."),
        s!("git.decorations.enabled", true, "Colorir arquivos pelo estado no Git."),
        s!("scm.diffDecorations", "all", "Marcar alterações ao lado do código.", ["all", "none"]),
        s!("lsp.enabled", true, "Iniciar servidores de linguagem."),
        s!("lsp.servers", {
            "rust": ["rust-analyzer"],
            "typescript": ["typescript-language-server", "--stdio"],
            "javascript": ["typescript-language-server", "--stdio"],
            "python": ["pyright-langserver", "--stdio"],
            "go": ["gopls"],
            "c": ["clangd"],
            "cpp": ["clangd"],
            "json": ["vscode-json-language-server", "--stdio"]
        }, "Comando do servidor de cada linguagem."),
        s!("extensions.autoCheckUpdates", true, "Ao abrir Extensões, procura versões novas das extensões instaladas no registro."),
        s!("extensions.registry.url", "https://open-vsx.org", "Registro aberto onde a busca de extensões procura e de onde baixa os pacotes."),
        s!(
            "extensions.runCode",
            "own",
            "Quais extensões podem rodar código (precisa do Node.js): só as instaladas no Open RustIDE, todas (inclusive as da pasta do VS Code) ou nenhuma.",
            ["own", "all", "off"]
        ),
        s!("debug.adapters", {
            "lldb": ["lldb-dap"],
            "cppdbg": ["OpenDebugAD7"],
            "debugpy": ["python", "-m", "debugpy.adapter"],
            "node": ["js-debug-adapter"]
        }, "Comando do adaptador de depuração de cada tipo."),
    ]
}

pub fn defaults_object() -> serde_json::Map<String, Value> {
    registry().into_iter().map(|d| (d.key.to_string(), (d.default)())).collect()
}

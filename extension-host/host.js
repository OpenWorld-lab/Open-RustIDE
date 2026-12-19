// Open RustIDE extension host.
//
// Runs extension code (package.json "main") in Node, apart from the editor, and gives it the
// parts of the `vscode` API most extensions use. Talks to the editor over stdin/stdout with
// `Content-Length` framed JSON, like a language server. Anything of the API not implemented
// here is reported once in the output instead of failing silently.
'use strict';

const Module = require('module');
const path = require('path');

// ---- transport -----------------------------------------------------------------------------

let buffer = Buffer.alloc(0);
let nextId = 1;
const pending = new Map();

function send(msg) {
  const body = Buffer.from(JSON.stringify(msg), 'utf8');
  process.stdout.write(`Content-Length: ${body.length}\r\n\r\n`);
  process.stdout.write(body);
}
function notify(method, params) {
  send({ jsonrpc: '2.0', method, params });
}
function request(method, params) {
  const id = nextId++;
  send({ jsonrpc: '2.0', id, method, params });
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}
function log(text) {
  notify('log', { text: String(text) });
}

process.stdin.on('data', (chunk) => {
  buffer = Buffer.concat([buffer, chunk]);
  for (;;) {
    const sep = buffer.indexOf('\r\n\r\n');
    if (sep < 0) return;
    const m = /content-length:\s*(\d+)/i.exec(buffer.slice(0, sep).toString('ascii'));
    if (!m) {
      buffer = buffer.slice(sep + 4);
      continue;
    }
    const len = Number(m[1]);
    if (buffer.length < sep + 4 + len) return;
    const body = buffer.slice(sep + 4, sep + 4 + len).toString('utf8');
    buffer = buffer.slice(sep + 4 + len);
    let msg;
    try {
      msg = JSON.parse(body);
    } catch (e) {
      log(`bad message: ${e}`);
      continue;
    }
    handle(msg).catch((e) => log(e && e.stack ? e.stack : String(e)));
  }
});
process.stdin.on('end', () => process.exit(0));

// Extension code must never print on stdout: that is the protocol channel.
console.log = (...a) => log(a.map(String).join(' '));
console.info = console.log;
console.warn = (...a) => log('[aviso] ' + a.map(String).join(' '));
console.error = (...a) => log('[erro] ' + a.map(String).join(' '));

// ---- the vscode API ------------------------------------------------------------------------

class Disposable {
  constructor(fn) {
    this._fn = fn;
  }
  static from(...items) {
    return new Disposable(() => items.forEach((i) => i && i.dispose && i.dispose()));
  }
  dispose() {
    if (this._fn) {
      this._fn();
      this._fn = undefined;
    }
  }
}

class EventEmitter {
  constructor() {
    this._listeners = new Set();
    this.event = (listener, thisArg, disposables) => {
      const l = thisArg ? listener.bind(thisArg) : listener;
      this._listeners.add(l);
      const d = new Disposable(() => this._listeners.delete(l));
      if (Array.isArray(disposables)) disposables.push(d);
      return d;
    };
  }
  fire(data) {
    for (const l of [...this._listeners]) {
      try {
        l(data);
      } catch (e) {
        log(e && e.stack ? e.stack : String(e));
      }
    }
  }
  dispose() {
    this._listeners.clear();
  }
}

class Uri {
  constructor(scheme, fsPath) {
    this.scheme = scheme;
    this.fsPath = fsPath;
    this.path = fsPath.replace(/\\/g, '/');
    this.authority = '';
    this.query = '';
    this.fragment = '';
  }
  static file(p) {
    return new Uri('file', path.resolve(p));
  }
  static parse(s) {
    if (s.startsWith('file://')) return Uri.file(decodeURIComponent(s.slice(7).replace(/^\/([A-Za-z]:)/, '$1')));
    const i = s.indexOf(':');
    return new Uri(i > 0 ? s.slice(0, i) : 'file', i > 0 ? s.slice(i + 1) : s);
  }
  static joinPath(base, ...parts) {
    return Uri.file(path.join(base.fsPath, ...parts));
  }
  with(change) {
    return new Uri(change.scheme || this.scheme, change.path || this.fsPath);
  }
  toString() {
    return this.scheme === 'file' ? 'file:///' + this.path.replace(/^\//, '') : `${this.scheme}:${this.path}`;
  }
  toJSON() {
    return { scheme: this.scheme, fsPath: this.fsPath, path: this.path };
  }
}

class Memento {
  constructor() {
    this._v = new Map();
  }
  get(k, d) {
    return this._v.has(k) ? this._v.get(k) : d;
  }
  update(k, v) {
    this._v.set(k, v);
    return Promise.resolve();
  }
  keys() {
    return [...this._v.keys()];
  }
  setKeysForSync() {}
}

// ---- text documents ------------------------------------------------------------------------
// Positions use UTF-16 columns, like JavaScript strings and the editor's LSP code.

class Position {
  constructor(line, character) {
    this.line = line;
    this.character = character;
  }
  isBefore(o) {
    return this.line < o.line || (this.line === o.line && this.character < o.character);
  }
  isBeforeOrEqual(o) {
    return this.isBefore(o) || this.isEqual(o);
  }
  isAfter(o) {
    return !this.isBeforeOrEqual(o);
  }
  isAfterOrEqual(o) {
    return !this.isBefore(o);
  }
  isEqual(o) {
    return this.line === o.line && this.character === o.character;
  }
  compareTo(o) {
    return this.isBefore(o) ? -1 : this.isEqual(o) ? 0 : 1;
  }
  translate(dl = 0, dc = 0) {
    if (typeof dl === 'object') return new Position(this.line + (dl.lineDelta || 0), this.character + (dl.characterDelta || 0));
    return new Position(this.line + dl, this.character + dc);
  }
  with(line = this.line, character = this.character) {
    if (typeof line === 'object') return new Position(line.line ?? this.line, line.character ?? this.character);
    return new Position(line, character);
  }
}

class Range {
  constructor(a, b, c, d) {
    if (typeof a === 'number') {
      a = new Position(a, b);
      b = new Position(c, d);
    }
    [this.start, this.end] = a.isBeforeOrEqual(b) ? [a, b] : [b, a];
  }
  get isEmpty() {
    return this.start.isEqual(this.end);
  }
  get isSingleLine() {
    return this.start.line === this.end.line;
  }
  contains(p) {
    if (p instanceof Range) return this.contains(p.start) && this.contains(p.end);
    return p.isAfterOrEqual(this.start) && p.isBeforeOrEqual(this.end);
  }
  with(start = this.start, end = this.end) {
    if (start && start.start) return new Range(start.start || this.start, start.end || this.end);
    return new Range(start, end);
  }
}

class Selection extends Range {
  constructor(anchor, active, c, d) {
    if (typeof anchor === 'number') {
      anchor = new Position(anchor, active);
      active = new Position(c, d);
    }
    super(anchor, active);
    this.anchor = anchor;
    this.active = active;
  }
  get isReversed() {
    return this.active.isBefore(this.anchor);
  }
}

class TextEdit {
  constructor(range, newText) {
    this.range = range;
    this.newText = newText;
  }
  static replace(range, text) {
    return new TextEdit(range, text);
  }
  static insert(pos, text) {
    return new TextEdit(new Range(pos, pos), text);
  }
  static delete(range) {
    return new TextEdit(range, '');
  }
}

class WorkspaceEdit {
  constructor() {
    this._edits = [];
  }
  replace(uri, range, text) {
    this._edits.push({ path: uri.fsPath, range, newText: text });
  }
  insert(uri, pos, text) {
    this.replace(uri, new Range(pos, pos), text);
  }
  delete(uri, range) {
    this.replace(uri, range, '');
  }
  set(uri, edits) {
    for (const e of edits) this.replace(uri, e.range, e.newText);
  }
  get size() {
    return new Set(this._edits.map((e) => e.path)).size;
  }
}

function wireEdit(e) {
  const r = e.range;
  return { path: e.path, range: { start: { line: r.start.line, character: r.start.character }, end: { line: r.end.line, character: r.end.character } }, newText: e.newText };
}

class TextDocument {
  constructor(path, languageId, version, text) {
    this.uri = Uri.file(path);
    this.fileName = this.uri.fsPath;
    this.languageId = languageId;
    this.isUntitled = false;
    this.isClosed = false;
    this.eol = 1;
    this._set(version, text);
  }
  _set(version, text) {
    this.version = version;
    this._text = text;
    this._lines = text.split('\n');
  }
  get isDirty() {
    return false;
  }
  get lineCount() {
    return this._lines.length;
  }
  getText(range) {
    if (!range) return this._text;
    return this._text.slice(this.offsetAt(range.start), this.offsetAt(range.end));
  }
  lineAt(l) {
    const line = typeof l === 'number' ? l : l.line;
    const text = this._lines[Math.max(0, Math.min(line, this._lines.length - 1))] || '';
    const ws = text.length - text.trimStart().length;
    return {
      lineNumber: line,
      text,
      range: new Range(line, 0, line, text.length),
      rangeIncludingLineBreak: new Range(line, 0, line + 1, 0),
      firstNonWhitespaceCharacterIndex: ws,
      isEmptyOrWhitespace: text.trim().length === 0,
    };
  }
  offsetAt(p) {
    let off = 0;
    const line = Math.max(0, Math.min(p.line, this._lines.length - 1));
    for (let i = 0; i < line; i++) off += this._lines[i].length + 1;
    return off + Math.min(p.character, this._lines[line].length);
  }
  positionAt(offset) {
    let o = Math.max(0, Math.min(offset, this._text.length));
    for (let i = 0; i < this._lines.length; i++) {
      if (o <= this._lines[i].length) return new Position(i, o);
      o -= this._lines[i].length + 1;
    }
    const last = this._lines.length - 1;
    return new Position(last, this._lines[last].length);
  }
  validateRange(r) {
    return new Range(this.validatePosition(r.start), this.validatePosition(r.end));
  }
  validatePosition(p) {
    return this.positionAt(this.offsetAt(p));
  }
  getWordRangeAtPosition(p, re) {
    const text = this.lineAt(p.line).text;
    const rx = re ? new RegExp(re.source, re.flags.includes('g') ? re.flags : re.flags + 'g') : /[\w$]+/g;
    let m;
    while ((m = rx.exec(text))) {
      if (m.index <= p.character && p.character <= m.index + m[0].length) return new Range(p.line, m.index, p.line, m.index + m[0].length);
      if (m[0].length === 0) rx.lastIndex++;
    }
    return undefined;
  }
  save() {
    return request('saveDocument', { path: this.fileName }).then(() => true);
  }
}

const documents = new Map(); // path -> TextDocument
const docEvents = {
  open: new EventEmitter(),
  close: new EventEmitter(),
  change: new EventEmitter(),
  save: new EventEmitter(),
  active: new EventEmitter(),
  selection: new EventEmitter(),
};
let activeEditor;

function makeEditor(doc, sel) {
  const s = new Selection(sel.anchor.line, sel.anchor.character, sel.active.line, sel.active.character);
  return {
    document: doc,
    selection: s,
    selections: [s],
    visibleRanges: [],
    options: { tabSize: 4, insertSpaces: true },
    viewColumn: 1,
    edit(cb) {
      const edits = [];
      cb({
        replace: (where, text) => edits.push({ path: doc.fileName, range: where instanceof Position ? new Range(where, where) : where, newText: text }),
        insert: (pos, text) => edits.push({ path: doc.fileName, range: new Range(pos, pos), newText: text }),
        delete: (range) => edits.push({ path: doc.fileName, range, newText: '' }),
        setEndOfLine() {},
      });
      return request('applyEdit', { edits: edits.map(wireEdit) }).then(Boolean);
    },
    insertSnippet(snippet, where) {
      const pos = where || s.active;
      const range = pos instanceof Position ? new Range(pos, pos) : pos;
      return request('applyEdit', { edits: [wireEdit({ path: doc.fileName, range, newText: snippetText(snippet) })] }).then(Boolean);
    },
    revealRange() {},
    setDecorations() {},
    show() {},
    hide() {},
  };
}

class SnippetString {
  constructor(value = '') {
    this.value = value;
  }
  appendText(t) {
    this.value += t.replace(/[$}\\]/g, '\\$&');
    return this;
  }
  appendPlaceholder(t) {
    this.value += '${' + (typeof t === 'string' ? t : '') + '}';
    return this;
  }
  appendTabstop() {
    this.value += '$0';
    return this;
  }
}

/// The text a snippet inserts, without its placeholders' markers.
function snippetText(s) {
  const v = typeof s === 'string' ? s : s.value;
  return v.replace(/\$\{\d+:([^}]*)\}/g, '$1').replace(/\$\{\d+\}|\$\d+/g, '').replace(/\\([$}\\])/g, '$1');
}

class MarkdownString {
  constructor(value = '') {
    this.value = value;
    this.isTrusted = false;
  }
  appendText(t) {
    this.value += t;
    return this;
  }
  appendMarkdown(t) {
    this.value += t;
    return this;
  }
  appendCodeblock(code, lang = '') {
    this.value += '\n```' + lang + '\n' + code + '\n```\n';
    return this;
  }
}

class Hover {
  constructor(contents, range) {
    this.contents = Array.isArray(contents) ? contents : [contents];
    this.range = range;
  }
}

class CompletionItem {
  constructor(label, kind) {
    this.label = label;
    this.kind = kind;
  }
}

class CompletionList {
  constructor(items = [], isIncomplete = false) {
    this.items = items;
    this.isIncomplete = isIncomplete;
  }
}

const CompletionItemKind = Object.fromEntries(
  ['Text', 'Method', 'Function', 'Constructor', 'Field', 'Variable', 'Class', 'Interface', 'Module', 'Property', 'Unit', 'Value', 'Enum', 'Keyword', 'Snippet', 'Color', 'File', 'Reference', 'Folder', 'EnumMember', 'Constant', 'Struct', 'Event', 'Operator', 'TypeParameter'].map((k, i) => [k, i])
);

class CodeActionKind {
  constructor(value) {
    this.value = value;
  }
  append(part) {
    return new CodeActionKind(this.value ? this.value + '.' + part : part);
  }
  contains(other) {
    return this.value === '' || other.value === this.value || other.value.startsWith(this.value + '.');
  }
  intersects(other) {
    return this.contains(other) || other.contains(this);
  }
}
for (const [k, v] of Object.entries({ Empty: '', QuickFix: 'quickfix', Refactor: 'refactor', RefactorExtract: 'refactor.extract', RefactorInline: 'refactor.inline', RefactorRewrite: 'refactor.rewrite', Source: 'source', SourceOrganizeImports: 'source.organizeImports', SourceFixAll: 'source.fixAll' })) {
  CodeActionKind[k] = new CodeActionKind(v);
}

class CodeAction {
  constructor(title, kind) {
    this.title = title;
    this.kind = kind;
    this.diagnostics = [];
    this.isPreferred = false;
  }
}

class Location {
  constructor(uri, rangeOrPos) {
    this.uri = uri;
    this.range = rangeOrPos instanceof Position ? new Range(rangeOrPos, rangeOrPos) : rangeOrPos;
  }
}

const DiagnosticSeverity = { Error: 0, Warning: 1, Information: 2, Hint: 3 };

class Diagnostic {
  constructor(range, message, severity = DiagnosticSeverity.Error) {
    this.range = range;
    this.message = message;
    this.severity = severity;
    this.source = '';
    this.code = '';
  }
}

function wireRange(r) {
  return { start: { line: r.start.line, character: r.start.character }, end: { line: r.end.line, character: r.end.character } };
}

let diagSeq = 0;
function createDiagnosticCollection(name) {
  const owner = name || `diagnosticos${++diagSeq}`;
  const paths = new Map();
  const send = (p, list) =>
    notify('diagnostics', {
      owner,
      path: p,
      items: list.map((d) => ({ range: wireRange(d.range), message: String(d.message), severity: d.severity ?? 0, source: d.source || owner, code: d.code === undefined ? '' : String(typeof d.code === 'object' ? d.code.value : d.code) })),
    });
  return {
    name: owner,
    set(uri, list) {
      const entries = Array.isArray(uri) ? uri : [[uri, list]];
      for (const [u, l] of entries) {
        paths.set(u.fsPath, l || []);
        send(u.fsPath, l || []);
      }
    },
    delete(uri) {
      paths.delete(uri.fsPath);
      send(uri.fsPath, []);
    },
    clear() {
      for (const p of paths.keys()) send(p, []);
      paths.clear();
    },
    get: (uri) => paths.get(uri.fsPath),
    has: (uri) => paths.has(uri.fsPath),
    forEach(cb) {
      for (const [p, l] of paths) cb(Uri.file(p), l, this);
    },
    dispose() {
      this.clear();
    },
  };
}

// Language features extensions provide.
const providers = { completion: [], hover: [], definition: [], formatting: [], codeAction: [], rename: [] };

function selectorMatches(selector, doc) {
  const list = Array.isArray(selector) ? selector : [selector];
  return list.some((s) => {
    if (typeof s === 'string') return s === '*' || s === doc.languageId;
    if (s.language && s.language !== doc.languageId && s.language !== '*') return false;
    if (s.scheme && s.scheme !== 'file' && s.scheme !== '*') return false;
    if (s.pattern) {
      const pat = typeof s.pattern === 'string' ? s.pattern : s.pattern.pattern || '';
      const ext = /\*\.([\w.]+)$/.exec(pat);
      if (ext && !doc.fileName.endsWith('.' + ext[1])) return false;
    }
    return true;
  });
}

function register(kind, selector, provider) {
  const entry = { selector, provider };
  providers[kind].push(entry);
  return new Disposable(() => providers[kind].splice(providers[kind].indexOf(entry), 1));
}

const languages = {
  registerCompletionItemProvider: (selector, provider) => register('completion', selector, provider),
  registerHoverProvider: (selector, provider) => register('hover', selector, provider),
  registerDefinitionProvider: (selector, provider) => register('definition', selector, provider),
  registerDocumentFormattingEditProvider: (selector, provider) => register('formatting', selector, provider),
  registerCodeActionsProvider: (selector, provider) => register('codeAction', selector, provider),
  registerRenameProvider: (selector, provider) => register('rename', selector, provider),
  match: (selector, doc) => (selectorMatches(selector, doc) ? 10 : 0),
  getLanguages: () => Promise.resolve([...new Set([...documents.values()].map((d) => d.languageId))]),
  createDiagnosticCollection,

};

const noToken = { isCancellationRequested: false, onCancellationRequested: () => new Disposable(() => {}) };

function text(content) {
  if (!content) return '';
  if (typeof content === 'string') return content;
  if (content.value !== undefined) return content.language ? '```' + content.language + '\n' + content.value + '\n```' : String(content.value);
  return '';
}

async function provideCompletion(doc, pos) {
  const out = [];
  for (const { selector, provider } of providers.completion) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      const r = await provider.provideCompletionItems(doc, pos, noToken, { triggerKind: 0 });
      const items = !r ? [] : Array.isArray(r) ? r : r.items || [];
      for (const it of items) {
        const label = typeof it.label === 'string' ? it.label : it.label.label;
        out.push({
          label,
          kind: (it.kind ?? 0) + 1,
          detail: it.detail || (typeof it.label === 'object' && it.label.description) || '',
          insertText: it.insertText === undefined ? label : typeof it.insertText === 'string' ? it.insertText : it.insertText.value,
          snippet: it.insertText instanceof SnippetString,
          sortText: it.sortText || label,
          filterText: it.filterText || label,
        });
      }
    } catch (e) {
      log(e && e.stack ? e.stack : String(e));
    }
  }
  return out;
}

async function provideDefinition(doc, pos) {
  const out = [];
  for (const { selector, provider } of providers.definition) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      const r = await provider.provideDefinition(doc, pos, noToken);
      for (const l of !r ? [] : Array.isArray(r) ? r : [r]) {
        const uri = l.targetUri || l.uri;
        const range = l.targetSelectionRange || l.targetRange || l.range;
        if (uri && range) out.push({ path: uri.fsPath, range: wireRange(range) });
      }
    } catch (e) {
      log(e && e.stack ? e.stack : String(e));
    }
  }
  return out;
}

async function provideCodeActions(doc, range, diagnostics, silent) {
  const out = [];
  const context = { diagnostics, only: undefined, triggerKind: silent ? 2 : 1 };
  for (const { selector, provider } of providers.codeAction) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      const list = (await provider.provideCodeActions(doc, range, context, noToken)) || [];
      for (let a of list) {
        // A bare Command (title + command string) or a CodeAction (maybe resolved lazily).
        if (typeof a.command === 'string') {
          out.push({ title: a.title, kind: '', preferred: false, edits: [], command: { command: a.command, arguments: a.arguments || [] } });
          continue;
        }
        if (!a.edit && !a.command && provider.resolveCodeAction) a = (await provider.resolveCodeAction(a, noToken)) || a;
        out.push({
          title: a.title,
          kind: a.kind ? a.kind.value : '',
          preferred: !!a.isPreferred,
          edits: a.edit ? a.edit._edits.map(wireEdit) : [],
          command: a.command ? { command: a.command.command, arguments: a.command.arguments || [] } : null,
        });
      }
    } catch (e) {
      log(e && e.stack ? e.stack : String(e));
    }
  }
  return out;
}

async function prepareRename(doc, pos) {
  for (const { selector, provider } of providers.rename) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      if (!provider.prepareRename) {
        const r = doc.getWordRangeAtPosition(pos);
        return r ? { range: wireRange(r), placeholder: doc.getText(r) } : null;
      }
      const r = await provider.prepareRename(doc, pos, noToken);
      if (!r) return null;
      const range = r instanceof Range ? r : r.range;
      return { range: wireRange(range), placeholder: r.placeholder || doc.getText(range) };
    } catch (e) {
      // Throwing is how a provider says "this can't be renamed".
      return { error: e && e.message ? e.message : String(e) };
    }
  }
  return null;
}

async function provideRename(doc, pos, newName) {
  for (const { selector, provider } of providers.rename) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      const edit = await provider.provideRenameEdits(doc, pos, newName, noToken);
      if (edit) return edit._edits.map(wireEdit);
    } catch (e) {
      return { error: e && e.message ? e.message : String(e) };
    }
  }
  return [];
}

async function provideFormatting(doc, options) {
  for (const { selector, provider } of providers.formatting) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      const edits = await provider.provideDocumentFormattingEdits(doc, options, noToken);
      if (edits && edits.length) return edits.map((e) => ({ range: wireRange(e.range), newText: e.newText }));
    } catch (e) {
      log(e && e.stack ? e.stack : String(e));
    }
  }
  return [];
}

async function provideHover(doc, pos) {
  const parts = [];
  for (const { selector, provider } of providers.hover) {
    if (!selectorMatches(selector, doc)) continue;
    try {
      const h = await provider.provideHover(doc, pos, noToken);
      if (h) parts.push(...h.contents.map(text).filter(Boolean));
    } catch (e) {
      log(e && e.stack ? e.stack : String(e));
    }
  }
  return parts.join('\n\n');
}

const state = {
  workspaceFolders: [],
  settings: {},
  extensions: new Map(), // id -> { id, path, main, activationEvents, exports, active }
  commands: new Map(), // command -> handler
  statusSeq: 0,
};
const onDidChangeConfiguration = new EventEmitter();

function configuration(section) {
  const prefix = section ? section + '.' : '';
  const read = (key) => state.settings[prefix + key];
  return {
    get(key, def) {
      const v = read(key);
      return v === undefined ? def : v;
    },
    has(key) {
      return read(key) !== undefined;
    },
    inspect(key) {
      return { key: prefix + key, globalValue: read(key) };
    },
    update(key, value) {
      state.settings[prefix + key] = value;
      notify('updateSetting', { key: prefix + key, value });
      return Promise.resolve();
    },
  };
}

function message(level) {
  return (text, ...items) => {
    const labels = items.filter((i) => typeof i === 'string' || (i && i.title)).map((i) => (typeof i === 'string' ? i : i.title));
    if (labels.length === 0) {
      notify('showMessage', { level, text: String(text) });
      return Promise.resolve(undefined);
    }
    return request('showMessage', { level, text: String(text), items: labels }).then((picked) =>
      items.find((i) => (typeof i === 'string' ? i : i && i.title) === picked)
    );
  };
}

const StatusBarAlignment = { Left: 1, Right: 2 };

function createStatusBarItem(a, b) {
  // (alignment, priority) or (id, alignment, priority).
  const alignment = typeof a === 'string' ? b : a;
  const id = `sb${++state.statusSeq}`;
  const item = {
    id,
    alignment: alignment || StatusBarAlignment.Left,
    text: '',
    tooltip: '',
    command: undefined,
    _visible: false,
    show() {
      this._visible = true;
      push();
    },
    hide() {
      this._visible = false;
      push();
    },
    dispose() {
      notify('statusBar', { id, remove: true });
    },
  };
  let queued = false;
  const push = () => {
    if (queued) return;
    queued = true;
    setImmediate(() => {
      queued = false;
      const cmd = typeof item.command === 'string' ? item.command : item.command && item.command.command;
      notify('statusBar', { id, text: String(item.text || ''), tooltip: String(item.tooltip || ''), command: cmd, right: item.alignment === 2, visible: item._visible });
    });
  };
  return new Proxy(item, {
    set(t, k, v) {
      t[k] = v;
      push();
      return true;
    },
  });
}

function createOutputChannel(name) {
  const out = (text) => notify('output', { channel: name, text: String(text) });
  return {
    name,
    append: out,
    appendLine: out,
    replace: out,
    clear() {},
    show() {
      notify('output', { channel: name, text: '', show: true });
    },
    hide() {},
    dispose() {},
    info: out,
    warn: out,
    error: out,
    debug: out,
    trace: out,
  };
}

const commands = {
  registerCommand(id, handler, thisArg) {
    state.commands.set(id, thisArg ? handler.bind(thisArg) : handler);
    notify('registerCommand', { command: id });
    return new Disposable(() => state.commands.delete(id));
  },
  registerTextEditorCommand(id, handler, thisArg) {
    return commands.registerCommand(id, (...args) => handler.call(thisArg, undefined, undefined, ...args));
  },
  async executeCommand(id, ...args) {
    if (state.commands.has(id)) return state.commands.get(id)(...args);
    return request('executeCommand', { command: id, args });
  },
  getCommands() {
    return Promise.resolve([...state.commands.keys()]);
  },
};

const window = {
  showInformationMessage: message('info'),
  showWarningMessage: message('warning'),
  showErrorMessage: message('error'),
  createStatusBarItem,
  createOutputChannel,
  setStatusBarMessage(text, timeout) {
    notify('statusMessage', { text: String(text) });
    return new Disposable(() => {});
  },
  showQuickPick(items) {
    return Promise.resolve(items).then((list) => {
      const labels = list.map((i) => (typeof i === 'string' ? i : i.label));
      return request('quickPick', { items: labels }).then((picked) => list.find((i) => (typeof i === 'string' ? i : i.label) === picked));
    });
  },
  showInputBox(opts = {}) {
    return request('inputBox', { prompt: opts.prompt || opts.title || '', value: opts.value || '' }).then((v) => (v === null ? undefined : v));
  },
  withProgress(opts, task) {
    return Promise.resolve(task({ report() {} }, { isCancellationRequested: false, onCancellationRequested: () => new Disposable(() => {}) }));
  },
  get activeTextEditor() {
    return activeEditor;
  },
  get visibleTextEditors() {
    return activeEditor ? [activeEditor] : [];
  },
  onDidChangeActiveTextEditor: docEvents.active.event,
  onDidChangeVisibleTextEditors: new EventEmitter().event,
  onDidChangeTextEditorSelection: docEvents.selection.event,
  showTextDocument(target) {
    const p = target.fileName || target.fsPath || (target.uri && target.uri.fsPath);
    return request('openDocument', { path: p }).then(() => activeEditor);
  },
};

const workspace = {
  get workspaceFolders() {
    return state.workspaceFolders.length ? state.workspaceFolders.map((p, index) => ({ uri: Uri.file(p), name: path.basename(p), index })) : undefined;
  },
  get rootPath() {
    return state.workspaceFolders[0];
  },
  get name() {
    return state.workspaceFolders[0] ? path.basename(state.workspaceFolders[0]) : undefined;
  },
  getConfiguration: configuration,
  onDidChangeConfiguration: onDidChangeConfiguration.event,
  onDidOpenTextDocument: docEvents.open.event,
  onDidCloseTextDocument: docEvents.close.event,
  onDidChangeTextDocument: docEvents.change.event,
  onDidSaveTextDocument: docEvents.save.event,
  onDidChangeWorkspaceFolders: new EventEmitter().event,
  get textDocuments() {
    return [...documents.values()];
  },
  async openTextDocument(target) {
    const p = typeof target === 'string' ? target : target && (target.fsPath || target.fileName);
    if (p && documents.has(path.resolve(p))) return documents.get(path.resolve(p));
    if (!p) throw new Error('documento sem caminho não é suportado');
    const text = require('fs').readFileSync(p, 'utf8').replace(/\r\n/g, '\n');
    return new TextDocument(path.resolve(p), path.extname(p).slice(1) || 'plaintext', 0, text);
  },
  applyEdit(edit) {
    return request('applyEdit', { edits: edit._edits.map(wireEdit) }).then(Boolean);
  },
  asRelativePath(p) {
    const f = typeof p === 'string' ? p : p.fsPath;
    const root = state.workspaceFolders[0];
    return root && f.startsWith(root) ? path.relative(root, f).replace(/\\/g, '/') : f;
  },
  fs: {
    readFile: (uri) => require('fs').promises.readFile(uri.fsPath),
    writeFile: (uri, data) => require('fs').promises.writeFile(uri.fsPath, data),
    stat: (uri) => require('fs').promises.stat(uri.fsPath).then((s) => ({ type: s.isDirectory() ? 2 : 1, size: s.size, mtime: s.mtimeMs, ctime: s.ctimeMs })),
  },
};

const env = {
  appName: 'Open RustIDE',
  appRoot: __dirname,
  language: 'pt-br',
  machineId: 'open-rustide',
  sessionId: String(process.pid),
  uriScheme: 'open-rustide',
  clipboard: {
    readText: () => request('clipboardRead', {}),
    writeText: (text) => {
      notify('clipboardWrite', { text: String(text) });
      return Promise.resolve();
    },
  },
  openExternal: (uri) => {
    notify('openExternal', { uri: String(uri) });
    return Promise.resolve(true);
  },
};

const extensionsApi = {
  getExtension(id) {
    const e = state.extensions.get(id);
    return e && { id, extensionPath: e.path, isActive: e.active, exports: e.exports, packageJSON: e.packageJSON, activate: () => activate(id) };
  },
  get all() {
    return [...state.extensions.keys()].map((id) => extensionsApi.getExtension(id));
  },
};

const api = {
  version: '1.90.0',
  Disposable,
  EventEmitter,
  Uri,
  StatusBarAlignment,
  ConfigurationTarget: { Global: 1, Workspace: 2, WorkspaceFolder: 3 },
  ViewColumn: { Active: -1, Beside: -2, One: 1, Two: 2, Three: 3 },
  ProgressLocation: { SourceControl: 1, Window: 10, Notification: 15 },
  ExtensionMode: { Production: 1, Development: 2, Test: 3 },
  Position,
  Range,
  Selection,
  TextEdit,
  WorkspaceEdit,
  CodeAction,
  CodeActionKind,
  SnippetString,
  MarkdownString,
  Hover,
  CompletionItem,
  CompletionList,
  CompletionItemKind,
  Location,
  Diagnostic,
  DiagnosticSeverity,
  EndOfLine: { LF: 1, CRLF: 2 },
  TextEditorRevealType: { Default: 0, InCenter: 1, InCenterIfOutsideViewport: 2, AtTop: 3 },
  commands,
  window,
  workspace,
  languages,
  env,
  extensions: extensionsApi,
};

// Unknown parts of the API are reported once and come back undefined.
const reported = new Set();
function guard(obj, name) {
  return new Proxy(obj, {
    get(t, k) {
      if (k in t || typeof k === 'symbol' || k === 'then' || k === 'default' || k === '__esModule') return t[k];
      const full = `${name}.${String(k)}`;
      if (!reported.has(full)) {
        reported.add(full);
        log(`API ainda não suportada: ${full}`);
      }
      return undefined;
    },
  });
}
const vscode = guard(
  Object.fromEntries(Object.entries(api).map(([k, v]) => [k, ['commands', 'window', 'workspace', 'languages', 'env', 'extensions'].includes(k) ? guard(v, `vscode.${k}`) : v])),
  'vscode'
);

const originalLoad = Module._load;
Module._load = function (request, parent, isMain) {
  if (request === 'vscode') return vscode;
  return originalLoad.call(this, request, parent, isMain);
};

// ---- activation ----------------------------------------------------------------------------

async function activate(id) {
  const e = state.extensions.get(id);
  if (!e) throw new Error(`extensão desconhecida: ${id}`);
  if (e.active) return e.exports;
  if (e.activating) return e.activating;
  e.activating = (async () => {
    const context = {
      subscriptions: [],
      extensionPath: e.path,
      extensionUri: Uri.file(e.path),
      globalState: new Memento(),
      workspaceState: new Memento(),
      secrets: { get: async () => undefined, store: async () => {}, delete: async () => {}, onDidChange: new EventEmitter().event },
      storagePath: path.join(e.path, '.storage'),
      globalStoragePath: path.join(e.path, '.global-storage'),
      logPath: path.join(e.path, '.log'),
      extensionMode: 1,
      asAbsolutePath: (p) => path.join(e.path, p),
      environmentVariableCollection: { replace() {}, append() {}, prepend() {}, clear() {} },
    };
    e.context = context;
    try {
      const mod = require(path.resolve(e.path, e.main));
      e.exports = mod && typeof mod.activate === 'function' ? await mod.activate(context) : undefined;
      e.module = mod;
      e.active = true;
      notify('activated', { id });
      return e.exports;
    } catch (err) {
      notify('activated', { id, error: err && err.stack ? err.stack : String(err) });
      throw err;
    } finally {
      e.activating = undefined;
    }
  })();
  return e.activating;
}

function matching(event) {
  return [...state.extensions.values()].filter((e) => !e.active && e.activationEvents.some((a) => a === event || a === '*'));
}

async function activateFor(event) {
  for (const e of matching(event)) {
    await activate(e.id).catch(() => {});
  }
}

// ---- messages from the editor --------------------------------------------------------------

async function handle(msg) {
  if (msg.id !== undefined && msg.method === undefined) {
    const p = pending.get(msg.id);
    if (p) {
      pending.delete(msg.id);
      if (msg.error) p.reject(new Error(msg.error.message || 'erro'));
      else p.resolve(msg.result);
    }
    return;
  }
  const params = msg.params || {};
  const reply = (result, error) => {
    if (msg.id !== undefined) send({ jsonrpc: '2.0', id: msg.id, result: error ? undefined : result === undefined ? null : result, error });
  };
  try {
    switch (msg.method) {
      case 'init':
        state.workspaceFolders = params.workspaceFolders || [];
        state.settings = params.settings || {};
        for (const e of params.extensions || []) state.extensions.set(e.id, { ...e, active: false });
        reply({ pid: process.pid, node: process.version });
        await activateFor('*');
        await activateFor('onStartupFinished');
        break;
      case 'activate':
        await activateFor(params.event);
        reply(null);
        break;
      case 'executeCommand': {
        if (!state.commands.has(params.command)) await activateFor(`onCommand:${params.command}`);
        const h = state.commands.get(params.command);
        if (!h) {
          reply(undefined, { code: -32601, message: `comando não registrado: ${params.command}` });
          break;
        }
        const r = await h(...(params.args || []));
        let out = null;
        try {
          out = JSON.parse(JSON.stringify(r === undefined ? null : r));
        } catch (_) {}
        reply(out);
        break;
      }
      case 'didOpen': {
        const p = path.resolve(params.path);
        const doc = new TextDocument(p, params.languageId, params.version, params.text);
        documents.set(p, doc);
        docEvents.open.fire(doc);
        await activateFor(`onLanguage:${params.languageId}`);
        break;
      }
      case 'didChange': {
        const doc = documents.get(path.resolve(params.path));
        if (doc) {
          doc._set(params.version, params.text);
          docEvents.change.fire({ document: doc, contentChanges: [{ text: params.text }], reason: undefined });
        }
        break;
      }
      case 'didClose': {
        const p = path.resolve(params.path);
        const doc = documents.get(p);
        if (doc) {
          documents.delete(p);
          doc.isClosed = true;
          docEvents.close.fire(doc);
        }
        break;
      }
      case 'didSave': {
        const doc = documents.get(path.resolve(params.path));
        if (doc) docEvents.save.fire(doc);
        break;
      }
      case 'activeEditor': {
        const doc = params.path && documents.get(path.resolve(params.path));
        const changed = !activeEditor || !doc || activeEditor.document !== doc;
        activeEditor = doc ? makeEditor(doc, params.selection) : undefined;
        if (changed) docEvents.active.fire(activeEditor);
        else docEvents.selection.fire({ textEditor: activeEditor, selections: activeEditor.selections });
        break;
      }
      case 'provideCompletion': {
        const doc = documents.get(path.resolve(params.path));
        reply(doc ? await provideCompletion(doc, new Position(params.line, params.character)) : []);
        break;
      }
      case 'provideDefinition': {
        const doc = documents.get(path.resolve(params.path));
        reply(doc ? await provideDefinition(doc, new Position(params.line, params.character)) : []);
        break;
      }
      case 'provideFormatting': {
        const doc = documents.get(path.resolve(params.path));
        reply(doc ? await provideFormatting(doc, { tabSize: params.tabSize, insertSpaces: params.insertSpaces }) : []);
        break;
      }
      case 'provideCodeActions': {
        const doc = documents.get(path.resolve(params.path));
        const r = params.range;
        const range = new Range(new Position(r.start.line, r.start.character), new Position(r.end.line, r.end.character));
        const diags = (params.diagnostics || []).map((x) => {
          const d = new Diagnostic(new Range(new Position(x.range.start.line, x.range.start.character), new Position(x.range.end.line, x.range.end.character)), x.message || '', x.severity ?? 0);
          d.source = x.source || '';
          d.code = x.code ?? '';
          return d;
        });
        reply(doc ? await provideCodeActions(doc, range, diags, !!params.silent) : []);
        break;
      }
      case 'prepareRename': {
        const doc = documents.get(path.resolve(params.path));
        reply(doc ? await prepareRename(doc, new Position(params.line, params.character)) : null);
        break;
      }
      case 'provideRename': {
        const doc = documents.get(path.resolve(params.path));
        reply(doc ? await provideRename(doc, new Position(params.line, params.character), params.newName) : []);
        break;
      }
      case 'provideHover': {
        const doc = documents.get(path.resolve(params.path));
        reply(doc ? await provideHover(doc, new Position(params.line, params.character)) : '');
        break;
      }
      case 'settings':
        state.settings = params.settings || {};
        onDidChangeConfiguration.fire({ affectsConfiguration: () => true });
        break;
      case 'shutdown':
        for (const e of state.extensions.values()) {
          if (e.active && e.module && typeof e.module.deactivate === 'function') {
            try {
              await e.module.deactivate();
            } catch (_) {}
          }
          for (const s of (e.context && e.context.subscriptions) || []) {
            try {
              s.dispose();
            } catch (_) {}
          }
        }
        reply(null);
        process.exit(0);
        break;
      default:
        reply(undefined, { code: -32601, message: `método desconhecido: ${msg.method}` });
    }
  } catch (e) {
    reply(undefined, { code: -32000, message: e && e.message ? e.message : String(e) });
  }
}
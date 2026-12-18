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
  activeTextEditor: undefined,
  visibleTextEditors: [],
  onDidChangeActiveTextEditor: new EventEmitter().event,
  onDidChangeVisibleTextEditors: new EventEmitter().event,
  onDidChangeTextEditorSelection: new EventEmitter().event,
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
  onDidOpenTextDocument: new EventEmitter().event,
  onDidCloseTextDocument: new EventEmitter().event,
  onDidChangeTextDocument: new EventEmitter().event,
  onDidSaveTextDocument: new EventEmitter().event,
  onDidChangeWorkspaceFolders: new EventEmitter().event,
  textDocuments: [],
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
  commands,
  window,
  workspace,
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
  Object.fromEntries(Object.entries(api).map(([k, v]) => [k, v && typeof v === 'object' && !Array.isArray(v) && k !== 'version' ? guard(v, `vscode.${k}`) : v])),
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
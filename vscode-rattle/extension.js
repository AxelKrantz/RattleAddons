// Starts rattle-lsp for .rt files, if it can be found. Without it, the extension still highlights.
'use strict';

const fs = require('fs');
const path = require('path');
const vscode = require('vscode');

let client;

/** The server binary: the `rattle.server.path` setting, or `rattle-lsp` on PATH. */
function findServer(setting) {
  const isFile = (p) => {
    try {
      return fs.statSync(p).isFile();
    } catch {
      return false;
    }
  };
  if (setting) {
    const p = setting.startsWith('~') ? path.join(require('os').homedir(), setting.slice(1)) : setting;
    return isFile(p) ? p : undefined;
  }
  const exe = process.platform === 'win32' ? 'rattle-lsp.exe' : 'rattle-lsp';
  for (const dir of (process.env.PATH || '').split(path.delimiter)) {
    if (dir && isFile(path.join(dir, exe))) return path.join(dir, exe);
  }
  return undefined;
}

function activate(context) {
  const setting = vscode.workspace.getConfiguration('rattle').get('server.path');
  const command = findServer(setting);
  if (!command) {
    if (setting) {
      vscode.window.showWarningMessage(
        `Rattle: rattle.server.path is ${setting}, which isn't a file. Highlighting still works.`
      );
    }
    return;
  }
  try {
    const { LanguageClient } = require('vscode-languageclient/node');
    client = new LanguageClient(
      'rattle',
      'Rattle language server',
      { command },
      { documentSelector: [{ scheme: 'file', language: 'rattle' }] }
    );
    client.start().catch((err) => {
      client = undefined;
      vscode.window.showWarningMessage(`Rattle: rattle-lsp didn't start (${err.message}). Highlighting still works.`);
    });
  } catch (err) {
    client = undefined;
    vscode.window.showWarningMessage(`Rattle: rattle-lsp didn't start (${err.message}). Highlighting still works.`);
  }
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate, findServer };

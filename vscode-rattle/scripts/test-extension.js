// Loads extension.js with a stub `vscode` module and checks that it never throws, finds the server
// on PATH or from the setting, and does nothing but warn when the setting points nowhere.
// Usage: node scripts/test-extension.js [EXTENSION_DIR]   (default: this repo; or an unpacked .vsix)
'use strict';

const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

const dir = path.resolve(process.argv[2] || path.join(__dirname, '..'));
const warnings = [];
let setting = '';
const vscode = {
  workspace: { getConfiguration: () => ({ get: (key) => (key === 'server.path' ? setting : undefined) }) },
  window: { showWarningMessage: (m) => warnings.push(m) },
};
const load = Module._load;
Module._load = function (request, ...rest) {
  return request === 'vscode' ? vscode : load.call(this, request, ...rest);
};

const ext = require(path.join(dir, 'extension.js'));
const context = { subscriptions: [] };
let passed = 0;
function test(name, fn) {
  warnings.length = 0;
  fn();
  passed++;
  console.log(`ok - ${name}`);
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'rattle-ext-'));
const fake = path.join(tmp, process.platform === 'win32' ? 'rattle-lsp.exe' : 'rattle-lsp');
fs.writeFileSync(fake, '');

test('no binary, no setting: nothing starts, no warning', () => {
  process.env.PATH = path.join(tmp, 'empty');
  setting = '';
  assert.strictEqual(ext.findServer(''), undefined);
  ext.activate(context);
  assert.deepStrictEqual(warnings, []);
  assert.strictEqual(ext.deactivate(), undefined);
});

test('a setting that points nowhere: one warning', () => {
  setting = path.join(tmp, 'missing');
  ext.activate(context);
  assert.strictEqual(warnings.length, 1);
  assert.match(warnings[0], /Highlighting still works/);
});

test('rattle-lsp on PATH is found', () => {
  process.env.PATH = ['/nonexistent', tmp].join(path.delimiter);
  assert.strictEqual(ext.findServer(''), fake);
  assert.strictEqual(ext.findServer(fake), fake);
});

test('a client that fails to start is caught', () => {
  setting = fake;
  ext.activate(context); // The stub has no real API, so the client throws; activate must not.
});

test('vscode-languageclient resolves from the extension', () => {
  assert.ok(require.resolve('vscode-languageclient/node', { paths: [dir] }).startsWith(dir));
});

fs.rmSync(tmp, { recursive: true });
console.log(`extension: ${passed} passed (${dir})`);

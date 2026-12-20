// Tests the Rattle grammar with VS Code's own tokenizer.
//
//   node scripts/test-grammar.mjs                 cases and sample files only
//   node scripts/test-grammar.mjs --corpus [DIR]  also every .rt file under DIR
//                                                 (default ../vendor/rattle)
//   node scripts/test-grammar.mjs --corpus --verbose   lists each file that fails
//
// Exits with 1 if a case or a sample file fails. The corpus run only reports its rate, since
// some of its files are malformed on purpose.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import vsctm from 'vscode-textmate';
import oniguruma from 'vscode-oniguruma';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const require = createRequire(import.meta.url);

const wasm = readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm')).buffer;
await oniguruma.loadWASM(wasm);

const grammarFiles = {
  'source.rattle': join(root, 'syntaxes/rattle.tmLanguage.json'),
  'source.antt': join(root, 'syntaxes/antt.tmLanguage.json'),
};
const registry = new vsctm.Registry({
  onigLib: Promise.resolve({
    createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
    createOnigString: (text) => new oniguruma.OnigString(text),
  }),
  loadGrammar: async (scope) => {
    const path = grammarFiles[scope];
    if (!path) throw new Error(`no grammar for ${scope}`);
    return vsctm.parseRawGrammar(readFileSync(path, 'utf8'), path);
  },
});
const grammar = await registry.loadGrammar('source.rattle');

// Tokens of each line, and the scopes that are open after the last one.
function tokenize(text) {
  let stack = vsctm.INITIAL;
  const lines = text.split(/\r?\n/);
  const out = [];
  let slow = false;
  for (const line of lines) {
    const result = grammar.tokenizeLine(line, stack, 1000);
    if (result.stoppedEarly) slow = true;
    out.push({ line, tokens: result.tokens });
    stack = result.ruleStack;
  }
  const after = grammar.tokenizeLine('', stack).tokens[0].scopes;
  return { lines: out, after, slow };
}

// The scopes of the first token that covers the `nth` occurrence of `needle` in `text`.
function scopesAt(text, needle, nth = 0) {
  const { lines } = tokenize(text);
  let seen = 0;
  for (const { line, tokens } of lines) {
    let from = 0;
    for (;;) {
      const at = line.indexOf(needle, from);
      if (at < 0) break;
      if (seen++ === nth) {
        const token = tokens.find((t) => t.startIndex <= at && at < t.endIndex);
        return token.scopes;
      }
      from = at + 1;
    }
  }
  throw new Error(`'${needle}' #${nth} not in the text`);
}

let passed = 0;
let failed = 0;
function check(name, ok, detail = '') {
  if (ok) passed++;
  else {
    failed++;
    console.log(`FAIL ${name}${detail ? `\n     ${detail}` : ''}`);
  }
}

// [text, needle, expected scope (a prefix of one of the token's scopes), occurrence]
// An expected scope that starts with '!' must not be among them.
const cases = [
  // Keywords
  ['fn main() {}', 'fn', 'storage.type.function.rattle'],
  ['fn main() {}', 'main', 'entity.name.function.rattle'],
  ['if x { a } else { b }', 'if', 'keyword.control.rattle'],
  ['if x { a } else { b }', 'else', 'keyword.control.rattle'],
  ['while i < n { i += 1; }', 'while', 'keyword.control.rattle'],
  ['let mut x = 0;', 'let', 'keyword.other.rattle'],
  ['let mut x = 0;', 'mut', 'storage.modifier.rattle'],
  ['pub struct Even {', 'struct', 'storage.type.struct.rattle'],
  ['pub struct Even {', 'Even', 'entity.name.type.rattle'],
  ['pub struct Even {', 'pub', 'storage.modifier.rattle'],
  ['impl<T> Stack<T> {', 'impl', 'storage.type.rattle'],
  ['enum E { A, B }', 'E', 'entity.name.type.rattle'],
  ['trait Score {', 'Score', 'entity.name.type.rattle'],
  ['match self { _ => 0 }', 'self', 'variable.language.self.rattle'],
  ['let t = true;', 'true', 'constant.language.boolean.rattle'],
  ['asm fn scalars() -> u64', 'asm', 'storage.modifier.rattle'],
  ['fn poll(self: &pin mut Self)', 'pin', 'storage.modifier.rattle'],
  ['let pin = 3;', 'pin', '!storage.modifier.rattle'],
  ['let x: u8 = 1;', 'u8', 'entity.name.type.primitive.rattle'],
  ['const INPUT: u32 = 0;', 'INPUT', 'constant.other.caps.rattle'],
  ['check_eq!(right, FOUR);', 'check_eq!', 'entity.name.function.macro.rattle'],
  ['macro_rules! twice {', 'macro_rules', 'entity.name.function.macro.rules.rattle'],
  ['($($token:tt)*) => {};', '$token', 'variable.other.metavariable.rattle'],
  ['io::write(OUTPUT, bytes)?;', 'write', 'entity.name.function.call.rattle'],
  ['io::write(OUTPUT, bytes)?;', 'io', 'entity.name.namespace.rattle'],
  ['let r#type = 1;', 'type', '!storage.type.rattle'],

  // Contracts hold AnTT
  ['    ensures { result ≡ specs.larger x y }', 'ensures', 'keyword.other.contract.rattle'],
  ['    ensures { result ≡ specs.larger x y }', 'result', 'meta.embedded.block.antt'],
  ['    ensures { result ≡ specs.larger x y }', '≡', 'keyword.operator.antt'],
  ['    ensures { result ≡ specs.larger x y }', '{', 'punctuation.section.embedded.begin.rattle'],
  ['    ensures { result ≡ specs.larger x y }', '}', 'punctuation.section.embedded.end.rattle'],
  ['    requires { 0 < length self.old }', '<', 'meta.embedded.block.antt'],
  ['    ensures hit { (i : ℕ) → result ≡ Some i }', 'hit', 'entity.name.label.clause.rattle'],
  ['    ensures hit { (i : ℕ) → result ≡ Some i }', 'ℕ', 'entity.name.type.antt'],
  ['    requires io { specs.Behind io.old [] }', 'io', 'entity.name.label.clause.rattle'],
  ['    requires* { specs.bytes_at place size }', '*', 'keyword.operator.contract.raw.rattle'],
  ['    always io { specs.Own specs.Copying io.log }', 'always', 'keyword.other.contract.rattle'],
  ['    total_if { forever ≡ false }', 'forever', 'meta.embedded.block.antt'],
  ['    panics_only_if { n ≡ 0 }', 'panics_only_if', 'keyword.other.contract.rattle'],
  ['    spec { λ run. limited_to (λ _ _. no_effects) this-clauses run }', 'λ', 'keyword.control.antt'],
  ['    canceled { n.new ≡ n.old }', 'canceled', 'keyword.other.contract.rattle'],
  ['    for "x86-64-v3" { specs.scalars }', 'specs', 'meta.embedded.block.antt'],
  ['ghost { from native.List use get_elem? as item_at };', 'from', 'keyword.control.antt'],
  ['ghost { from native.List use get_elem? as item_at };', 'ghost', 'storage.modifier.ghost.rattle'],
  ['ghost { from native.List use get_elem? as item_at };', ';', '!meta.embedded.block.antt'],
  ['    ghost even: { n % 2 ≡ 0 },', 'even', 'variable.other.ghost.rattle'],
  ['    ghost even: { n % 2 ≡ 0 },', '%', 'meta.embedded.block.antt'],
  ['    ghost even: { n % 2 ≡ 0 },', ',', '!meta.embedded.block.antt'],
  ['    ghost Value = { List T };', 'List', 'meta.embedded.block.antt'],
  ['    ghost x: { ℕ } = { 5 };', '5', 'meta.embedded.block.antt'],
  ['    ghost x: { ℕ } = { 5 };', ';', '!meta.embedded.block.antt'],
  ['    prove! { left + right < 256 };', 'right', 'meta.embedded.block.antt'],
  ['    prove! { left + right < 256 };', 'prove', 'entity.name.function.macro.prove.rattle'],
  ['    ensures { elim result [ Ok _ ↦ x | Err _ ↦ y ] }', '↦', 'keyword.operator.antt'],
  ['    ensures { record { a = tt } ≡ x }\nfn f() {}', 'fn', 'storage.type.function.rattle'],
  ['    ensures { a {- a } comment -} ≡ b }\nfn f() {}', 'fn', 'storage.type.function.rattle'],
  ['    ensures { a {- a } comment -} ≡ b }', 'comment', 'comment.block.antt'],
  ['    ensures { s ≡ "}" }\nfn f() {}', 'fn', 'storage.type.function.rattle'],
  ['    ensures { c ≡ b\'}\' }\nfn f() {}', 'fn', 'storage.type.function.rattle'],
  ['    ensures {\n        result ≡ 1\n    }\nfn f() {}', 'result', 'meta.embedded.block.antt'],
  ['    ensures {\n        result ≡ 1\n    }\nfn f() {}', 'fn', 'storage.type.function.rattle'],
  ['    ensures { x ≡ «data» }', '«data»', 'variable.other.escaped.antt'],
  // Clause words are names elsewhere
  ['    same!(if always { 1 } else { 0 })', '1', '!meta.embedded.block.antt'],
  ['spec.IsEven self.old', 'IsEven', '!meta.embedded.block.antt'],
  ['    always: HashMap<ItemId, Vec<usize>>,', 'HashMap', '!meta.embedded.block.antt'],
  ['match spec { A => 1 }', 'A', '!meta.embedded.block.antt'],

  // Strings and characters
  ['let s = "a \\" b";', 'b', 'string.quoted.double.rattle'],
  ['let s = "a \\" b";', '\\"', 'constant.character.escape.rattle'],
  ['let s = "a\nb";\nfn f() {}', 'fn', 'storage.type.function.rattle'],
  ['let s = b"bytes";', 'b"', 'storage.type.string.rattle'],
  ['let s = c"text";', 'text', 'string.quoted.double.rattle'],
  ['let s = r#"a "quoted" b"#; fn f() {}', 'quoted', 'string.quoted.double.raw.rattle'],
  ['let s = r#"a "quoted" b"#; fn f() {}', 'fn', 'storage.type.function.rattle'],
  ['let s = br##"a "# b"##; fn f() {}', 'fn', 'storage.type.function.rattle'],
  ['let c = \'"\'; fn f() {}', 'fn', 'storage.type.function.rattle'],
  ['let c = \'x\';', 'x', 'string.quoted.single.char.rattle'],
  ['let c = \'\\n\';', '\\n', 'constant.character.escape.rattle'],
  ['let c = \'é\';', 'é', 'string.quoted.single.char.rattle'],
  ['let c = b\'a\';', 'a\'', 'string.quoted.single.char.rattle'],
  ['let s = "{}";', '{}', 'string.quoted.double.rattle'],

  // Lifetimes
  ["fn f<'a>(x: &'a u8) -> &'a u8", "'a", 'entity.name.type.lifetime.rattle', 1],
  ["impl<'src> Parser<'src> {", "'src", 'entity.name.type.lifetime.rattle'],
  ["'scan: while i < n {", "'scan", 'entity.name.type.lifetime.rattle'],
  ["fn f(x: &'static str)", 'static', 'entity.name.type.lifetime.rattle'],

  // Comments
  ['// a comment', 'comment', 'comment.line.double-slash.rattle'],
  ['/// docs', 'docs', 'comment.line.documentation.rattle'],
  ['//! docs', 'docs', 'comment.line.documentation.rattle'],
  ['/* a /* nested */ still */ fn f() {}', 'still', 'comment.block.rattle'],
  ['/* a /* nested */ still */ fn f() {}', 'fn', 'storage.type.function.rattle'],
  ['/** docs */', 'docs', 'comment.block.documentation.rattle'],
  ['/* ensures { */ fn f() {}', 'fn', 'storage.type.function.rattle'],
  ['// ensures {\nfn f() {}', 'fn', 'storage.type.function.rattle'],

  // Attributes
  ['#[total]', 'total', 'entity.name.function.attribute.rattle'],
  ['#[total]', '#', 'meta.attribute.rattle'],
  ['#![dialect(Rust)]', 'dialect', 'entity.name.function.attribute.rattle'],
  ['#![dialect(Rust)]', 'Rust', 'meta.attribute.inner.rattle'],
  ['#![targets("x86_64-linux")]', 'x86_64', 'string.quoted.double.rattle'],
  ['#[derive(Drop)]\nstruct S;', 'Drop', 'meta.attribute.rattle'],
  ['#[derive(Drop)]\nstruct S;', 'struct', '!meta.attribute.rattle'],
  ['#[lang = "prelude"]', 'prelude', 'string.quoted.double.rattle'],
  ['#[cfg(not(test))] fn f() {}', 'fn', '!meta.attribute.rattle'],

  // Numbers
  ['let x = 42;', '42', 'constant.numeric.integer.decimal.rattle'],
  ['let x = 0x67a9_20d7;', '0x67a9_20d7', 'constant.numeric.integer.hexadecimal.rattle'],
  ['let x = 0b1010;', '0b1010', 'constant.numeric.integer.binary.rattle'],
  ['let x = 0o17;', '0o17', 'constant.numeric.integer.octal.rattle'],
  ['let x = 3u8;', '3u8', 'constant.numeric.integer.decimal.rattle'],
  ['let x = 3u8;', 'u8', 'entity.name.type.numeric.rattle'],
  ['let x = 2.5e-3;', '2.5e-3', 'constant.numeric.float.rattle'],
  ['let x = 1.0f64;', '1.0f64', 'constant.numeric.float.rattle'],
  ['let x = 1.;', '1.', 'constant.numeric.float.rattle'],
  ['for i in 0..n {}', '0', 'constant.numeric.integer.decimal.rattle'],
  ['for i in 0..n {}', '..', 'keyword.operator.range.rattle'],
  ['let x = t.0;', '0', '!constant.numeric.float.rattle'],
  ['let x = t.0.1;', '0', '!constant.numeric.float.rattle'],
  ['let x = t.0.1;', '1', 'constant.numeric.integer.decimal.rattle'],
];

for (const [text, needle, expected, nth = 0] of cases) {
  const name = `${JSON.stringify(text)} @ ${JSON.stringify(needle)} -> ${expected}`;
  try {
    const scopes = scopesAt(text, needle, nth);
    const negated = expected.startsWith('!');
    const want = negated ? expected.slice(1) : expected;
    const has = scopes.some((s) => s === want || s.startsWith(`${want}.`));
    check(name, negated ? !has : has, `scopes: ${scopes.join(' ')}`);
  } catch (error) {
    check(name, false, String(error));
  }
}
console.log(`cases: ${passed} passed, ${failed} failed`);

// The corpus

const corpus = (() => {
  const i = process.argv.indexOf('--corpus');
  const next = process.argv[i + 1];
  return i >= 0 && next && !next.startsWith('--') ? next : join(root, '..', 'vendor', 'rattle');
})();

// Lines that start an item at column 0 should be plain code.
const ITEM_START = /^(?:pub |fn |impl[ <]|struct |enum |trait |use |mod |#\[|#!\[)/;
const INSIDE = /^(?:string|comment|meta\.embedded)/;
// A line that starts with a clause and its brace should open a contract.
const CLAUSE_LINE = /^\s*(?:requires|ensures|always|canceled|panics_only_if|spec|total_if)\b\*?(?:\s+\w+)?\s*\{/;

function examine(path) {
  const text = readFileSync(path, 'utf8');
  const { lines, after, slow } = tokenize(text);
  const balanced = after.length === 1 && after[0] === 'source.rattle';
  let suspicious = 0;
  let firstSuspicious = null;
  let clauses = 0;
  let missed = 0;
  lines.forEach(({ line, tokens }, index) => {
    if (CLAUSE_LINE.test(line)) {
      clauses++;
      if (!tokens.some((t) => t.scopes.some((s) => s.startsWith('meta.contract')))) missed++;
    }
    if (!ITEM_START.test(line)) return;
    if (tokens[0].scopes.slice(1).some((s) => INSIDE.test(s))) {
      suspicious++;
      firstSuspicious ??= `${index + 1} (${tokens[0].scopes.at(-1)})`;
    }
  });
  return { balanced, after, suspicious, firstSuspicious, slow, clauses, missed };
}

// Files that show the main kinds of syntax. Each has to end in plain code, with no item start
// inside a string, a comment or AnTT.
const samples = [
  'rattle/tests/programs/cat/src/main.rt',
  'rattle/tests/programs/assembly/instructions/src/main.rt',
  'rattle/tests/programs/macros/src/main.rt',
  'rattle/tests/runner/stack/src/lib.rt',
  'rattle/tests/first_programs/word_frequency/src/main.rt',
  'rattle/compiler/syntax/src/scan.rt',
  'rattle/compiler/syntax/src/parser.rt',
  'rattle/compiler/syntax/src/glance.rt',
  'rattle/compiler/syntax/tests/src/long.rt',
  'rattle/library/core/src/algebra.rt',
  'rattle/tests/programs/by_hand/clauses/src/lib.rt',
  'rattle/tests/programs/impl_trait/cards/src/lib.rt',
  'rattle/tests/language/errors/macros.rt',
];
// Scopes at places in those files: [file, needle, expected scope, occurrence]
const sampleScopes = [
  ['rattle/tests/programs/cat/src/main.rt', '#!', 'meta.attribute.inner.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', 'never_panics', 'entity.name.function.attribute.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', 'Copyright', 'comment.line.double-slash.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', 'Copies', 'comment.line.documentation.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', 'OUTPUT', 'constant.other.caps.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', '1;', 'constant.numeric.integer.decimal.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', 'requires', 'keyword.other.contract.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', 'io {', 'entity.name.label.clause.rattle'],
  ['rattle/tests/programs/cat/src/main.rt', '×', 'keyword.operator.antt'],
  ['rattle/tests/programs/cat/src/main.rt', 'Behind', 'meta.embedded.block.antt'],
  ['rattle/tests/programs/cat/src/main.rt', 'while', 'keyword.control.rattle'],
  ['rattle/tests/programs/assembly/instructions/src/main.rt', 'asm', 'storage.modifier.rattle'],
  ['rattle/tests/programs/assembly/instructions/src/main.rt', '"x86-64-v3"', 'string.quoted.double.rattle'],
  ['rattle/tests/programs/assembly/instructions/src/main.rt', 'specs.scalars', 'meta.embedded.block.antt'],
  ['rattle/tests/programs/assembly/instructions/src/main.rt', '0x67a9_20d7_b679_ac04', 'constant.numeric.integer.hexadecimal.rattle', 2],
  ['rattle/compiler/syntax/src/scan.rt', 'b\'"\'', 'string.quoted.single.char.rattle'],
  ['rattle/compiler/syntax/src/scan.rt', "b'\\''", 'string.quoted.single.char.rattle'],
  ['rattle/compiler/syntax/src/scan.rt', 'after_comment', 'meta.embedded.block.antt'],
  ['rattle/compiler/syntax/src/parser.rt', "'_", 'entity.name.type.lifetime.rattle'],
  ['rattle/tests/first_programs/word_frequency/src/main.rt', 'dialect', 'entity.name.function.attribute.rattle'],
  ['rattle/tests/first_programs/word_frequency/src/main.rt', 'Rust', 'meta.attribute.inner.rattle'],
  ['rattle/tests/programs/macros/src/main.rt', 'twice ≡', 'meta.embedded.block.antt'],
  ['rattle/tests/runner/stack/src/lib.rt', '#[test]', 'meta.attribute.rattle'],
];
const failedBefore = failed;
for (const [file, needle, expected, nth = 0] of sampleScopes) {
  const name = `${file} @ ${JSON.stringify(needle)} -> ${expected}`;
  try {
    const scopes = scopesAt(readFileSync(join(corpus, file), 'utf8'), needle, nth);
    check(name, scopes.some((s) => s === expected || s.startsWith(`${expected}.`)), `scopes: ${scopes.join(' ')}`);
  } catch (error) {
    check(name, false, String(error));
  }
}
console.log(`scopes in sample files: ${sampleScopes.length - (failed - failedBefore)}/${sampleScopes.length} passed`);

let samplesPassed = 0;
for (const sample of samples) {
  const path = join(corpus, sample);
  let result;
  try {
    statSync(path);
  } catch {
    console.log(`skip ${sample}: not found`);
    continue;
  }
  try {
    result = examine(path);
  } catch (error) {
    check(`sample ${sample}`, false, String(error));
    continue;
  }
  const ok = result.balanced && result.suspicious === 0 && !result.slow;
  check(`sample ${sample}`, ok,
    `ends in [${result.after.join(' ')}], ${result.suspicious} item lines inside (first at line ${result.firstSuspicious})${result.slow ? ', too slow' : ''}`);
  if (ok) samplesPassed++;
}
console.log(`sample files: ${samplesPassed}/${samples.length} passed`);

let corpusErrors = 0;
if (process.argv.includes('--corpus')) {
  const isFile = (path) => {
    try {
      return statSync(path).isFile();
    } catch {
      return false;
    }
  };
  const files = [];
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.name === 'node_modules' || entry.name.startsWith('.')) continue;
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      // Many files are links to others, as `find -name '*.rt'` counts them.
      else if (entry.name.endsWith('.rt') && (entry.isFile() || (entry.isSymbolicLink() && isFile(path)))) {
        files.push(path);
      }
    }
  };
  walk(corpus);
  files.sort();
  const verbose = process.argv.includes('--verbose');
  let errors = 0;
  let balanced = 0;
  let clean = 0;
  let slow = 0;
  let clauses = 0;
  let missed = 0;
  const started = Date.now();
  for (const path of files) {
    let result;
    try {
      result = examine(path);
    } catch (error) {
      errors++;
      if (verbose) console.log(`error ${relative(corpus, path)}: ${error}`);
      continue;
    }
    if (result.balanced) balanced++;
    if (result.balanced && result.suspicious === 0) clean++;
    if (result.slow) slow++;
    clauses += result.clauses;
    missed += result.missed;
    if (verbose && (!result.balanced || result.suspicious || result.slow)) {
      console.log(`${relative(corpus, path)}: ends in [${result.after.join(' ')}]` +
        `${result.suspicious ? `, ${result.suspicious} item lines inside from line ${result.firstSuspicious}` : ''}` +
        `${result.slow ? ', a line hit the time limit' : ''}`);
    }
  }
  const pct = (n) => `${((100 * n) / files.length).toFixed(2)}%`;
  console.log(`corpus: ${files.length} files in ${((Date.now() - started) / 1000).toFixed(1)} s`);
  console.log(`  exceptions: ${errors}`);
  corpusErrors = errors;
  console.log(`  end in source.rattle: ${balanced} (${pct(balanced)})`);
  console.log(`  and no item line inside a string, comment or AnTT: ${clean} (${pct(clean)})`);
  console.log(`  files with a line that hit the 1 s limit: ${slow}`);
  console.log(`  lines that start with a clause: ${clauses}, of which ${missed} open no contract scope`);
}

process.exit(failed || corpusErrors ? 1 : 0);

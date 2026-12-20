// External scanner for tree-sitter-rattle.
//
// It reads what a context-free lexer can't:
// - the AnTT text between a clause's braces, which ends where AnTT would end it
//   (rattle/compiler/syntax/specs/AnttText.antt): braces in AnTT comments, strings, escaped
//   names and byte literals don't count;
// - nested `/* */` comments, raw strings, and floats such as `1.` (but not `1..2` or `1.max()`);
// - words that are keywords only before certain tokens, as the grammar's lookahead tests say
//   (Lookahead.antt `at_clause`, Items.antt `at_modifier_word`, Words.antt `at_pin`, ...).

#include "tree_sitter/parser.h"

#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include <wctype.h>

enum TokenType {
  ANTT_TEXT,
  BLOCK_COMMENT,
  RAW_STRING_LITERAL,
  FLOAT_LITERAL,
  KW_SAFE,
  KW_ASM,
  KW_ALWAYS,
  KW_CANCELED,
  KW_PANICS_ONLY_IF,
  KW_SPEC,
  KW_TOTAL_IF,
  KW_PIN,
  KW_LEVEL,
  KW_LOGIC,
  KW_RAW,
  KW_PROVE,
  KW_MACRO_RULES,
  STRING_CONTENT,
  ERROR_SENTINEL,
};

void *tree_sitter_rattle_external_scanner_create(void) { return NULL; }
void tree_sitter_rattle_external_scanner_destroy(void *payload) {}
unsigned tree_sitter_rattle_external_scanner_serialize(void *payload, char *buffer) { return 0; }
void tree_sitter_rattle_external_scanner_deserialize(void *payload, const char *buffer,
                                                     unsigned length) {}

static inline void advance(TSLexer *lexer) { lexer->advance(lexer, false); }
static inline void skip(TSLexer *lexer) { lexer->advance(lexer, true); }

static inline bool is_word_char(int32_t c) {
  return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
}

static inline bool is_digit(int32_t c) { return c >= '0' && c <= '9'; }

static inline bool is_space(int32_t c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r'; }

// ---------------------------------------------------------------------------------------------
// AnTT text

enum Mode { GAP, WORD, BLOCK, LINE, STRING, ESCAPED_NAME };

typedef struct {
  enum Mode mode;
  unsigned outer;  // nesting of `{- -}` comments, in BLOCK
  unsigned depth;  // open braces, counting the one before the text
  bool no_literal; // right after a `.`, a `b'` starts no byte literal
  bool stop;       // reached the brace that closes the text
} Antt;

static inline bool is_code(enum Mode mode) { return mode == GAP || mode == WORD; }

// `ends_word` in AnttText.antt
static inline bool ends_word(int32_t c) {
  return c == ' ' || c == '\n' || c == '(' || c == ')' || c == '{' || c == '}' || c == '.' ||
         c == ';' || c == ',' || c == '@' || c == '"' || c == 0xab || c == 0xbb || c == 0x2983 ||
         c == 0x2984;
}

// `is_plain_byte`
static inline bool is_plain(int32_t c) { return c >= ' ' && c <= '~' && c != '\'' && c != '\\'; }

// `is_escape`'s second byte
static inline bool is_escape_char(int32_t c) {
  return c == '\\' || c == '"' || c == '\'' || c == 'n' || c == 'r' || c == 't' || c == '0';
}

static inline void consume(TSLexer *lexer, int32_t c) {
  advance(lexer);
  if (!is_space(c)) lexer->mark_end(lexer);
}

// `step_in_word`, for a character `c` that was just consumed, with `la` after it. `{` and `}`
// were handled by the caller.
static void word_step(Antt *a, int32_t c) {
  if (c == '"') a->mode = STRING;
  else if (c == 0xab) a->mode = ESCAPED_NAME;  // «
  else if (c == 0x2983 || c == 0x2984) a->mode = GAP;  // ⦃ ⦄
  else if (c == '.') {
    a->mode = GAP;
    a->no_literal = true;
  } else if (c == ' ' || c == '\n' || c == '(' || c == ')' || c == ';' || c == ',' || c == '@')
    a->mode = GAP;
  else a->mode = WORD;
}

// One step for a consumed character `c`. Returns after consuming any bytes that the step ignores.
static void antt_step(Antt *a, TSLexer *lexer, int32_t c) {
  int32_t la = lexer->lookahead;
  bool no_literal = a->no_literal;
  a->no_literal = false;
  switch (a->mode) {
    case GAP:
      if (c == '-' && la == '-') {
        a->mode = LINE;
        return;
      }
      (void)no_literal;
      // fallthrough
    case WORD:
      if (c == '{') {
        if (la == '-') {
          a->mode = BLOCK;
          a->outer = 0;
          consume(lexer, la);
        } else {
          a->depth++;
          a->mode = GAP;
        }
        return;
      }
      if (c == '}') {
        a->depth--;
        a->mode = GAP;
        return;
      }
      word_step(a, c);
      return;
    case BLOCK:
      if (c == '{' && la == '-') {
        a->outer++;
        consume(lexer, la);
      } else if (c == '-' && la == '}') {
        if (a->outer == 0) a->mode = GAP;
        else a->outer--;
        consume(lexer, la);
      }
      return;
    case LINE:
      if (c == '\n') a->mode = GAP;
      return;
    case STRING:
      if (c == '\n' || c == '"') a->mode = GAP;
      else if (c == '\\' && la != '\n') consume(lexer, la);
      return;
    case ESCAPED_NAME:
      if (c == '\n' || c == 0xbb) a->mode = GAP;
      return;
  }
}

// After a `b'` in a gap, which may start a byte literal like `b'{'` or `b'\n'`.
static void antt_after_b_quote(Antt *a, TSLexer *lexer) {
  int32_t c3 = lexer->lookahead;
  if (is_plain(c3)) {
    bool could_stop = c3 == '}' && a->depth == 1;
    advance(lexer);  // no mark yet: if this is the closing brace, the text ends before it
    if (lexer->lookahead == '\'') {
      advance(lexer);
      if (ends_word(lexer->lookahead)) {
        lexer->mark_end(lexer);
        a->mode = WORD;
        return;
      }
      if (could_stop) {
        a->stop = true;
        return;
      }
      if (!is_space(c3)) lexer->mark_end(lexer);
      // Not a literal: `c3` then `'`, in a word.
      a->mode = WORD;
      if (c3 == '{') {
        a->depth++;
        a->mode = GAP;
      } else if (c3 == '}') {
        a->depth--;
        a->mode = GAP;
      } else {
        word_step(a, c3);
      }
      // the `'`
      lexer->mark_end(lexer);
      if (is_code(a->mode)) a->mode = WORD;
      return;
    }
    if (could_stop) {
      a->stop = true;
      return;
    }
    if (!is_space(c3)) lexer->mark_end(lexer);
    a->mode = WORD;
    antt_step(a, lexer, c3);
    return;
  }
  if (c3 == '\\') {
    consume(lexer, c3);
    int32_t c4 = lexer->lookahead;
    if (!is_escape_char(c4)) {
      a->mode = WORD;
      return;
    }
    consume(lexer, c4);
    if (lexer->lookahead == '\'') {
      consume(lexer, '\'');
      if (ends_word(lexer->lookahead)) {
        a->mode = WORD;
        return;
      }
      // `\`, `c4` and `'`, in a word
      a->mode = c4 == '"' ? STRING : WORD;
      return;
    }
    a->mode = WORD;
    if (c4 == '"') a->mode = STRING;
    return;
  }
  a->mode = WORD;
}

static bool scan_antt_text(TSLexer *lexer) {
  while (lexer->lookahead == ' ' || lexer->lookahead == '\n') skip(lexer);
  Antt a = {.mode = GAP, .outer = 0, .depth = 1, .no_literal = false, .stop = false};
  bool has_content = false;
  for (;;) {
    int32_t c = lexer->lookahead;
    if (lexer->eof(lexer)) return false;
    if (is_code(a.mode) && c == '}' && a.depth == 1) break;
    if (a.mode == GAP && c == 'b' && !a.no_literal) {
      consume(lexer, c);
      has_content = true;
      a.no_literal = false;
      if (lexer->lookahead == '\'') {
        consume(lexer, '\'');
        antt_after_b_quote(&a, lexer);
        if (a.stop) break;
      } else {
        a.mode = WORD;
      }
      continue;
    }
    consume(lexer, c);
    if (!is_space(c)) has_content = true;
    antt_step(&a, lexer, c);
  }
  if (!has_content) return false;
  lexer->result_symbol = ANTT_TEXT;
  return true;
}

// ---------------------------------------------------------------------------------------------
// Comments, strings and floats

// The text of a string up to its next escape or its closing quote. Done here so that a `/*` in
// it starts no comment.
static bool scan_string_content(TSLexer *lexer) {
  bool has_content = false;
  while (!lexer->eof(lexer) && lexer->lookahead != '"' && lexer->lookahead != '\\') {
    advance(lexer);
    has_content = true;
  }
  lexer->mark_end(lexer);
  lexer->result_symbol = STRING_CONTENT;
  return has_content;
}

// After the `/`. Comments nest.
static bool scan_block_comment(TSLexer *lexer) {
  if (lexer->lookahead != '*') return false;
  advance(lexer);
  unsigned depth = 1;
  int32_t previous = 0;
  for (;;) {
    if (lexer->eof(lexer)) return false;
    int32_t c = lexer->lookahead;
    advance(lexer);
    if (previous == '/' && c == '*') {
      depth++;
      previous = 0;
    } else if (previous == '*' && c == '/') {
      depth--;
      previous = 0;
      if (depth == 0) {
        lexer->mark_end(lexer);
        lexer->result_symbol = BLOCK_COMMENT;
        return true;
      }
    } else {
      previous = c;
    }
  }
}

// After the `r` of `r"`, `br"` or `cr"`.
static bool scan_raw_string(TSLexer *lexer) {
  unsigned hashes = 0;
  while (lexer->lookahead == '#') {
    hashes++;
    advance(lexer);
  }
  if (lexer->lookahead != '"') return false;
  advance(lexer);
  for (;;) {
    if (lexer->eof(lexer)) return false;
    int32_t c = lexer->lookahead;
    advance(lexer);
    if (c == '"') {
      unsigned seen = 0;
      while (seen < hashes && lexer->lookahead == '#') {
        seen++;
        advance(lexer);
      }
      if (seen == hashes) {
        lexer->mark_end(lexer);
        lexer->result_symbol = RAW_STRING_LITERAL;
        return true;
      }
    }
  }
}

static void word_rest(TSLexer *lexer) {
  while (is_word_char(lexer->lookahead)) advance(lexer);
}

static void decimals(TSLexer *lexer) {
  while (is_digit(lexer->lookahead) || lexer->lookahead == '_') advance(lexer);
}

// `number_len` in Tokens.antt, for the numbers that aren't one word.
static bool scan_float(TSLexer *lexer) {
  decimals(lexer);
  bool is_float = false;
  if (lexer->lookahead == '.') {
    advance(lexer);
    if (is_digit(lexer->lookahead)) {
      decimals(lexer);
      is_float = true;
    } else if (lexer->lookahead == '.' || is_word_char(lexer->lookahead)) {
      return false;
    } else {
      lexer->mark_end(lexer);
      lexer->result_symbol = FLOAT_LITERAL;
      return true;
    }
  }
  lexer->mark_end(lexer);
  if (lexer->lookahead == 'e' || lexer->lookahead == 'E') {
    advance(lexer);
    if (lexer->lookahead == '+' || lexer->lookahead == '-') {
      advance(lexer);
      word_rest(lexer);
      lexer->mark_end(lexer);
      lexer->result_symbol = FLOAT_LITERAL;
      return true;
    }
    if (!is_float) return false;
    // an exponent with no sign is part of the suffix
    word_rest(lexer);
    lexer->mark_end(lexer);
    lexer->result_symbol = FLOAT_LITERAL;
    return true;
  }
  if (!is_float) return false;
  word_rest(lexer);
  lexer->mark_end(lexer);
  lexer->result_symbol = FLOAT_LITERAL;
  return true;
}

// ---------------------------------------------------------------------------------------------
// Contextual keywords

#define MAX_WORD 24

static unsigned read_word_from(TSLexer *lexer, char *buffer, unsigned len) {
  while (is_word_char(lexer->lookahead)) {
    if (len < MAX_WORD) buffer[len] = (char)lexer->lookahead;
    len++;
    advance(lexer);
  }
  if (len > MAX_WORD) return 0;
  buffer[len] = 0;
  return len;
}

static unsigned read_word(TSLexer *lexer, char *buffer) { return read_word_from(lexer, buffer, 0); }

// Skips white space and comments. Returns false at a `/` that starts no comment.
static bool skip_trivia(TSLexer *lexer) {
  for (;;) {
    while (is_space(lexer->lookahead)) advance(lexer);
    if (lexer->lookahead != '/') return true;
    advance(lexer);
    if (lexer->lookahead == '/') {
      while (!lexer->eof(lexer) && lexer->lookahead != '\n') advance(lexer);
    } else if (lexer->lookahead == '*') {
      advance(lexer);
      unsigned depth = 1;
      int32_t previous = 0;
      while (depth > 0) {
        if (lexer->eof(lexer)) return true;
        int32_t c = lexer->lookahead;
        advance(lexer);
        if (previous == '/' && c == '*') {
          depth++;
          previous = 0;
        } else if (previous == '*' && c == '/') {
          depth--;
          previous = 0;
        } else {
          previous = c;
        }
      }
    } else {
      return false;
    }
  }
}

static const char *const KEYWORDS[] = {
    "_",        "Self",     "as",     "async",  "await",  "break",   "const",    "continue",
    "crate",    "do",       "dyn",    "else",   "ensures", "enum",   "extern",   "false",
    "final",    "fn",       "for",    "ghost",  "if",     "impl",    "in",       "let",
    "loop",     "match",    "mod",    "move",   "mut",    "pub",     "ref",      "requires",
    "return",   "self",     "static", "struct", "super",  "trait",   "true",     "type",
    "unsafe",   "use",      "where",  "while",  "abstract", "become", "box",     "gen",
    "macro",    "override", "priv",   "try",    "typeof", "unsized", "virtual",  "yield",
};

static bool is_keyword(const char *word) {
  for (unsigned i = 0; i < sizeof(KEYWORDS) / sizeof(KEYWORDS[0]); i++) {
    if (strcmp(word, KEYWORDS[i]) == 0) return true;
  }
  return false;
}

typedef enum { NEXT_OTHER, NEXT_WORD, NEXT_BRACE, NEXT_BANG } NextKind;

// Looks at the token after the word, without making it part of the token.
static NextKind peek_next(TSLexer *lexer, char *word) {
  word[0] = 0;
  if (!skip_trivia(lexer)) return NEXT_OTHER;
  int32_t c = lexer->lookahead;
  if (c == '{') return NEXT_BRACE;
  if (c == '!') {
    advance(lexer);
    return lexer->lookahead == '=' ? NEXT_OTHER : NEXT_BANG;
  }
  if (c == 'r') {
    // a raw name such as `r#type` is an identifier
    advance(lexer);
    if (lexer->lookahead == '#') {
      advance(lexer);
      if (is_word_char(lexer->lookahead)) {
        strcpy(word, "r#");
        return NEXT_WORD;
      }
      return NEXT_OTHER;
    }
    char rest[MAX_WORD + 2];
    unsigned len = read_word(lexer, rest);
    if (len == 0 && is_word_char(lexer->lookahead)) return NEXT_OTHER;
    word[0] = 'r';
    memcpy(word + 1, rest, len + 1);
    return NEXT_WORD;
  }
  if (is_word_char(c) && !is_digit(c)) {
    if (read_word(lexer, word) == 0) strcpy(word, "r#");  // too long for a keyword
    return NEXT_WORD;
  }
  return NEXT_OTHER;
}

static bool next_is_identifier(NextKind kind, const char *word) {
  return kind == NEXT_WORD && !is_keyword(word);
}

// `prefix` holds the letters already read.
static bool scan_contextual(TSLexer *lexer, const bool *valid_symbols, const char *prefix,
                            unsigned len) {
  char word[MAX_WORD + 2];
  memcpy(word, prefix, len);
  if (read_word_from(lexer, word, len) == 0) return false;
  enum TokenType found;
  if (strcmp(word, "safe") == 0) found = KW_SAFE;
  else if (strcmp(word, "asm") == 0) found = KW_ASM;
  else if (strcmp(word, "always") == 0) found = KW_ALWAYS;
  else if (strcmp(word, "canceled") == 0) found = KW_CANCELED;
  else if (strcmp(word, "panics_only_if") == 0) found = KW_PANICS_ONLY_IF;
  else if (strcmp(word, "spec") == 0) found = KW_SPEC;
  else if (strcmp(word, "total_if") == 0) found = KW_TOTAL_IF;
  else if (strcmp(word, "pin") == 0) found = KW_PIN;
  else if (strcmp(word, "level") == 0) found = KW_LEVEL;
  else if (strcmp(word, "logic") == 0) found = KW_LOGIC;
  else if (strcmp(word, "raw") == 0) found = KW_RAW;
  else if (strcmp(word, "prove") == 0) found = KW_PROVE;
  else if (strcmp(word, "macro_rules") == 0) found = KW_MACRO_RULES;
  else return false;
  if (!valid_symbols[found]) return false;
  lexer->mark_end(lexer);

  char next[MAX_WORD + 2];
  NextKind kind = peek_next(lexer, next);
  bool ok = false;
  switch (found) {
    case KW_SAFE:
      ok = kind == NEXT_WORD && (strcmp(next, "fn") == 0 || strcmp(next, "static") == 0);
      break;
    case KW_ASM:
      ok = kind == NEXT_WORD && strcmp(next, "fn") == 0;
      break;
    case KW_ALWAYS:
    case KW_CANCELED:
    case KW_PANICS_ONLY_IF:
    case KW_SPEC:
    case KW_TOTAL_IF:
      ok = kind == NEXT_BRACE || next_is_identifier(kind, next);
      break;
    case KW_PIN:
      ok = next_is_identifier(kind, next) ||
           (kind == NEXT_WORD &&
            (strcmp(next, "mut") == 0 || strcmp(next, "const") == 0 || strcmp(next, "self") == 0));
      break;
    case KW_LEVEL:
    case KW_LOGIC:
      ok = next_is_identifier(kind, next);
      break;
    case KW_RAW:
      ok = kind == NEXT_WORD && (strcmp(next, "const") == 0 || strcmp(next, "mut") == 0);
      break;
    case KW_PROVE:
    case KW_MACRO_RULES:
      ok = kind == NEXT_BANG;
      break;
    default:
      break;
  }
  if (!ok) return false;
  lexer->result_symbol = found;
  return true;
}

// ---------------------------------------------------------------------------------------------

bool tree_sitter_rattle_external_scanner_scan(void *payload, TSLexer *lexer,
                                              const bool *valid_symbols) {
  bool recovering = valid_symbols[ERROR_SENTINEL];

  if (valid_symbols[ANTT_TEXT] && !recovering) return scan_antt_text(lexer);
  if (valid_symbols[STRING_CONTENT] && !recovering) return scan_string_content(lexer);

  while (is_space(lexer->lookahead)) skip(lexer);
  int32_t c = lexer->lookahead;

  if (c == '/') {
    if (!valid_symbols[BLOCK_COMMENT]) return false;
    advance(lexer);
    return scan_block_comment(lexer);
  }
  if (recovering) return false;

  if (is_digit(c)) {
    return valid_symbols[FLOAT_LITERAL] && scan_float(lexer);
  }

  char prefix[3];
  unsigned len = 0;
  if (valid_symbols[RAW_STRING_LITERAL] && (c == 'r' || c == 'b' || c == 'c')) {
    if (c != 'r') {
      prefix[len++] = (char)c;
      advance(lexer);
    }
    if (lexer->lookahead == 'r') {
      prefix[len++] = 'r';
      advance(lexer);
      if (lexer->lookahead == '#' || lexer->lookahead == '"') return scan_raw_string(lexer);
    }
  }

  if (is_word_char(c) && !is_digit(c)) {
    for (int i = KW_SAFE; i <= KW_MACRO_RULES; i++) {
      if (valid_symbols[i]) return scan_contextual(lexer, valid_symbols, prefix, len);
    }
  }
  return false;
}

// Only token forms relevant to explicit source inputs and attributes are decoded.
// Verus remains responsible for parsing Rust and verifying the expanded crate.
function* rustTokens(source: string, start: number): Generator<string> {
  const next =
    /\s+|\/\/[^\n]*|(?<comment>\/\*)|[bc]?r(?<raw>#*)"|(?<quoted>[bc]?")|(?<character>b?'(?:\\(?:x[\da-fA-F]{2}|u\{[\da-fA-F_]+\}|[^\r\n])|[^'\\\r\n])')|(?<identifier>(?:r#)?[\p{XID_Start}_]\p{XID_Continue}*)|(?<punctuation>.)/suy;
  next.lastIndex = start;
  for (let match = next.exec(source); match; match = next.exec(source)) {
    const { comment, raw, quoted, character, identifier, punctuation } = match.groups ?? {};
    if (comment) {
      next.lastIndex = afterBlockComment(source, next.lastIndex);
    } else if (raw !== undefined) {
      const end = source.indexOf('"' + raw, next.lastIndex);
      next.lastIndex = end < 0 ? source.length : end + 1 + raw.length;
      yield 'literal';
    } else if (quoted || character) {
      if (quoted) next.lastIndex = afterQuotedString(source, next.lastIndex);
      yield 'literal';
    } else if (identifier) {
      yield identifier.replace(/^r#/u, '');
    } else if (punctuation) {
      yield punctuation;
    }
  }
}

function tokensOfRust(source: string): string[] {
  const start = source.startsWith('\uFEFF') ? 1 : 0;
  if (!source.startsWith('#!', start)) return [...rustTokens(source, start)];

  // Rust treats a leading #! as a shebang unless it starts a crate attribute.
  const tail = rustTokens(source, start + 2);
  if (tail.next().value === '[') return ['#', '!', '[', ...tail];
  const end = source.indexOf('\n', start + 2);
  return end === -1 ? [] : [...rustTokens(source, end + 1)];
}

function afterBlockComment(source: string, start: number): number {
  let depth = 1;
  let index = start;
  while (depth > 0 && index < source.length) {
    if (source.startsWith('/*', index)) {
      depth += 1;
      index += 2;
    } else if (source.startsWith('*/', index)) {
      depth -= 1;
      index += 2;
    } else {
      index += 1;
    }
  }
  return index;
}

function afterQuotedString(source: string, start: number): number {
  let index = start;
  while (index < source.length && source[index] !== '"') {
    index += source[index] === '\\' ? 2 : 1;
  }
  return Math.min(index + 1, source.length);
}

function closingToken(tokens: string[], open: number, left: string, right: string): number {
  let depth = 1;
  for (let i = open + 1; i < tokens.length; i += 1) {
    if (tokens[i] === left) depth += 1;
    if (tokens[i] === right) {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return tokens.length;
}

function isExclusion(name: string): boolean {
  return name.startsWith('external') || name === 'trusted' || name === 'internal';
}

function attributeProblem(tokens: string[], open: number): string | undefined {
  const close = closingToken(tokens, open, '[', ']');
  for (let i = open + 1; i < close; i += 1) {
    const name = tokens[i];
    if (name === 'path' && (i === open + 1 || tokens[i - 1] === ',')) {
      return 'Verus requires standalone Rust source; path attributes are unsupported';
    }
    if (name !== 'verifier' && name !== 'verus') continue;
    const [separator, colon, setting] = [tokens[i + 1], tokens[i + 2], tokens[i + 3]];
    if (separator === ':' && colon === ':' && setting && isExclusion(setting)) {
      return 'Verus source declares ' + name + '::' + setting;
    }
    if (separator === '(') {
      const end = closingToken(tokens, i + 1, '(', ')');
      const excluded = tokens.slice(i + 2, end).find((setting) => isExclusion(setting));
      if (excluded !== undefined) return 'Verus source declares ' + name + '(' + excluded + ')';
    }
  }
  return undefined;
}

const includeMacros = new Set(['include', 'include_str', 'include_bytes']);

/** Catch explicit exclusions and out-of-file inputs, including in unexpanded macro tokens. */
export function rustSourceProblem(source: string): string | undefined {
  const tokens = tokensOfRust(source);
  for (const [i, lexeme] of tokens.entries()) {
    if (lexeme === '#') {
      const open = i + (tokens[i + 1] === '!' ? 2 : 1);
      if (tokens[open] === '[') {
        const problem = attributeProblem(tokens, open);
        if (problem) return problem;
      }
    }
    if (
      lexeme === 'mod' &&
      tokens[i + 2] === ';' &&
      /^[\p{XID_Start}_]/u.test(tokens[i + 1] ?? '')
    ) {
      return 'Verus requires standalone Rust source; out-of-line module ' + tokens[i + 1];
    }
    if (includeMacros.has(lexeme) && (tokens[i + 1] === '!' || tokens[i + 1] === 'as')) {
      return 'Verus requires standalone Rust source; ' + lexeme + '! is unsupported';
    }
  }
  return undefined;
}

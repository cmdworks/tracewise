#!/bin/bash
# Seeds a throwaway project with a few attributed changes, then records cli.tape with VHS (needs vhs, ttyd and ffmpeg).
set -euo pipefail
cd "$(dirname "$0")"
S=$(mktemp -d /tmp/tracewise-demo.XXXXXX)
mkdir -p "$S/home" "$S/parser/src"
export HOME=$S/home TRACEWISE_HOME=$S/home/.tw
(
  cd "$S/parser"
  git init -q && git config user.name "Sam Rivera" && git config user.email sam@example.com
  printf 'fn parse(input: &str) -> Result<Ast> {\n    build(tokens)\n}\n' > src/parser.rs
  git add -A && git commit -qm baseline
  tracewise init >/dev/null
  TRACEWISE_ACTOR=agent:claude tracewise run -m "handle empty input without panicking" -- sh -c "printf 'fn parse(input: &str) -> Result<Ast> {\n    let tokens = lex(input)?;\n    build(tokens)\n}\n' > src/parser.rs" >/dev/null
  TRACEWISE_ACTOR=agent:codex tracewise run -m "make lex return a Result so parse can use the question mark" -- sh -c "printf 'pub fn lex(input: &str) -> Result<Vec<Token>> {\n    Ok(tokenize(input))\n}\n' > src/lexer.rs" >/dev/null
)
DEMO_HOME=$S/home vhs cli.tape
rm -rf "$S"

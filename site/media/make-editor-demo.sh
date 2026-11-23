#!/bin/bash
# Makes a small project with a real Tracewise history (a Claude change, a Codex change, a change from you) for recording the editors.
# It uses its own Tracewise home, so your own projects and history are not touched.
# Usage: site/media/make-editor-demo.sh [folder]   (default: ~/tracewise-demo)
set -euo pipefail
D=${1:-$HOME/tracewise-demo}
rm -rf "$D" && mkdir -p "$D/parser/src"
export TRACEWISE_HOME=$D/.tw
cd "$D/parser"
git init -q && git config user.name "Sam Rivera" && git config user.email sam@example.com
printf 'fn parse(input: &str) -> Result<Ast> {\n    build(tokens)\n}\n' > src/parser.rs
printf 'pub fn lex(input: &str) -> Vec<Token> {\n    tokenize(input)\n}\n' > src/lexer.rs
git add -A && git commit -qm baseline
tracewise init >/dev/null
TRACEWISE_ACTOR=agent:claude tracewise run -m "handle empty input without panicking" -- sh -c "printf 'fn parse(input: &str) -> Result<Ast> {\n    let tokens = lex(input)?;\n    build(tokens)\n}\n' > src/parser.rs" >/dev/null
TRACEWISE_ACTOR=agent:codex tracewise run -m "make lex return a Result so parse can use the question mark" -- sh -c "printf 'pub fn lex(input: &str) -> Result<Vec<Token>> {\n    Ok(tokenize(input))\n}\n' > src/lexer.rs" >/dev/null
echo "Demo project: $D/parser"
echo
echo "Open it with the demo history (the editor must start from this shell so it sees TRACEWISE_HOME):"
echo "  export TRACEWISE_HOME=$D/.tw"
echo "  open -n -a 'Visual Studio Code' --args $D/parser     # or: /Applications/Zed.app/Contents/MacOS/cli $D/parser"
echo "Then hover or look at src/parser.rs line 2, edit and save the file, and record with Shift-Cmd-5."

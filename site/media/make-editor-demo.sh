#!/bin/bash
# Makes a small project with a real Tracewise history (a Claude change, a Codex change, and a baseline) for recording the editors.
# The project is the folder itself. Its history goes to your normal Tracewise home, so `tw log` works there and the editors see it.
# Set TRACEWISE_HOME first if you want it kept apart from your own history.
# Usage: site/media/make-editor-demo.sh [folder]   (default: ~/tracewise-demo; the folder is deleted and rebuilt)
set -euo pipefail
D=${1:-$HOME/tracewise-demo}
case "$D" in "" | "/" | "$HOME") echo "refusing to rebuild $D" >&2; exit 2 ;; esac
rm -rf "$D" && mkdir -p "$D/src"
cd "$D"
git init -q && git config user.name "Sam Rivera" && git config user.email sam@example.com
printf 'fn parse(input: &str) -> Result<Ast> {\n    build(tokens)\n}\n' > src/parser.rs
printf 'pub fn lex(input: &str) -> Vec<Token> {\n    tokenize(input)\n}\n' > src/lexer.rs
git add -A && git commit -qm baseline
tracewise init >/dev/null
TRACEWISE_ACTOR=agent:claude tracewise run -m "handle empty input without panicking" -- sh -c "printf 'fn parse(input: &str) -> Result<Ast> {\n    let tokens = lex(input)?;\n    build(tokens)\n}\n' > src/parser.rs" >/dev/null
TRACEWISE_ACTOR=agent:codex tracewise run -m "make lex return a Result so parse can use the question mark" -- sh -c "printf 'pub fn lex(input: &str) -> Result<Vec<Token>> {\n    Ok(tokenize(input))\n}\n' > src/lexer.rs" >/dev/null
echo "Demo project: $D"
echo "  cd $D && tw log"
echo "  open -n -a 'Visual Studio Code' --args $D     # or: /Applications/Zed.app/Contents/MacOS/cli $D"
echo "Then look at src/parser.rs line 2, edit and save the file, and record with Shift-Cmd-5."

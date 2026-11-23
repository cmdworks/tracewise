# Records the command-line demo for the home page. Run `site/media/make-cli-video.sh`: it seeds a throwaway project first.
Output cli.gif
Output cli.mp4
Output cli.webm

Set Shell "bash"
Set FontFamily "Menlo"
Set FontSize 15
Set Width 1500
Set Height 340
Set Padding 28
Set Margin 0
Set WindowBar Colorful
Set BorderRadius 12
Set TypingSpeed 45ms
Set Framerate 30
Set Theme { "name": "tracewise", "black": "#14161b", "red": "#f0716a", "green": "#7fd18b", "yellow": "#f0b25c", "blue": "#7aa7f0", "magenta": "#c39af0", "cyan": "#6fd0d8", "white": "#e6e8ee", "brightBlack": "#6b7280", "brightRed": "#f0716a", "brightGreen": "#7fd18b", "brightYellow": "#f0b25c", "brightBlue": "#7aa7f0", "brightMagenta": "#c39af0", "brightCyan": "#6fd0d8", "brightWhite": "#ffffff", "background": "#14161b", "foreground": "#e6e8ee", "selection": "#2a2e38", "cursor": "#e06324" }

Hide
Type "export HOME=$DEMO_HOME TRACEWISE_HOME=$DEMO_HOME/.tw PS1='\[\e[38;5;202m\]$\[\e[0m\] ' && cd $DEMO_HOME/../parser && clear"
Enter
Sleep 600ms
Show

Sleep 700ms
Type "tracewise log"
Sleep 400ms
Enter
Sleep 3s

Hide
Type "clear"
Enter
Show
Type "tracewise blame src/parser.rs"
Sleep 400ms
Enter
Sleep 3.5s

Hide
Type "clear"
Enter
Show
Type "tracewise why src/parser.rs:2"
Sleep 400ms
Enter
Sleep 3s

Hide
Type "clear"
Enter
Show
Type "tracewise undo --actor claude --since 1h"
Sleep 400ms
Enter
Sleep 3s

Type "tracewise blame src/parser.rs"
Sleep 400ms
Enter
Sleep 3.5s

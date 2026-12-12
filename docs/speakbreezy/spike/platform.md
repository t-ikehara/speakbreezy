# Claude Code、シェル、Windows、ターミナル

調べた環境：設計メモ v3 の時点（2026-11-28）。Phase 0 で、自分の PC の版をここに書き直す。

## Claude Code・エージェントの CLI

- 入力欄の先頭に `!` を付けるとシェルモードでコマンドを実行できる。`!` で始まる文字列を空の入力欄に貼るだけでシェルモードに入る（[参考](https://dev.classmethod.jp/articles/claude-code-strict-sandbox-shell-mode/)）。Windows Terminal と VS Code の統合ターミナルの CLI で、`! git status` を貼るとシェルモードに入ることを確かめた（2026-11-28）〔PF-001 実験・確認済み〕
- VS Code の拡張機能（Claude Code のパネル）の入力欄では、`! git status` を貼ってもシェルモードの表示にならない。送ると、Claude が内容を読み取ってコマンドを実行する（シェルモードではなく、ふつうの指示として扱われる）〔PF-030 実験・仮〕
- Claude Code 内のシェルは `defaultShell` 設定で bash か PowerShell かが決まる〔PF-002 公式・仮〕
- `!` で実行した結果に、標準で Claude が応答する。`respondToBashCommands: false` で止められる〔PF-003 公式・仮〕
- Gemini CLI、Codex CLI にも `!` の仕組みがある〔PF-004 公式・仮〕
- Claude Code は会話内容をもとにターミナルのタイトルを書き換え、Windows Terminal に反映される。VS Code の統合ターミナルでは使えない。`CLAUDE_CODE_DISABLE_TERMINAL_TITLE` で無効にできる〔PF-005 公式・仮〕
- Claude Code のフックで、セッションの開始・終了時にアプリへ通知できる。どのウィンドウのセッションかまではわからない〔PF-006 公式・仮〕
- 800文字より多いか、3行より多い貼り付けは、入力欄で `[Pasted text #1 +120 lines]` のような1つのまとまりになる。1行でも800文字を超えればなる。まとまりごと消えると書いてあるのは単語や行を消すキー（Ctrl+W など）で、ふつうの Backspace 1回で消えるかは書いていない（[terminal-config](https://code.claude.com/docs/en/terminal-config) の「Paste large content」）。取り消しのキーで消すのは200文字までにした〔PF-031 公式・仮〕
- Windows では、`^H` で届いた Backspace を Ctrl+Backspace（単語を消す）として読む。`TERM_PROGRAM=mintty` か `TERM=cygwin` のときは除く（[terminal-config](https://code.claude.com/docs/en/terminal-config)）。Windows Terminal の Claude Code に取り消しのキーで Backspace を6個送ると、貼った6文字だけが消え、前に打った文字は残った（2026-12-12）。単語ごとには消えていない〔PF-032 公式・実験・確認済み〕
- 一度に届いた多くの Backspace を、入力欄が1つずつ処理するか（取り消しのキーで、まとめて送る）。メモ帳・VS Code のエディタ・Windows Terminal の Claude Code で、6〜7個をまとめて送り、貼った文だけが消えた（2026-12-12）。PowerShell・ブラウザ・mintty は試していない〔PF-033 実験・確認済み〕

## ターミナル・Windows

- Git Bash の標準ターミナル mintty の貼り付けは Ctrl+V ではなく Shift+Insert。fork では前面のウィンドウのプロセスが `mintty.exe` のとき Shift+Insert で貼り、実機で貼れた（2026-12-01、利用者）〔PF-010 実験・確認済み〕
- Windows Terminal ではアクティブなプロセスが `WindowsTerminal.exe` になるため、中のシェルをほぼ判定できない。前面のウィンドウのプロセス名（`GetWindowThreadProcessId` → `QueryFullProcessImageNameW`）は、メモ帳で `notepad.exe`、Windows Terminal で `windowsterminal.exe`、Git Bash で `mintty.exe` になった。Windows 11 では、スタートメニューの「Windows PowerShell」も既定で Windows Terminal に開くので `windowsterminal.exe` になった（2026-12-01）〔PF-011 実験・確認済み〕
- 単独のコンソールのウィンドウ（conhost）で `GetWindowThreadProcessId` が返すのは、中で動くプロセス（bash.exe・wsl.exe・ssh.exe・cmd.exe など）の見込み。ConEmu は `conemu64.exe`／`conemu.exe`、PuTTY は `putty.exe` で、PuTTY の貼り付けは Shift+Insert（Ctrl+V は相手に ^V として届く）。fork のターミナルの一覧はこれを前提にしている。外れても改行を消すだけで安全側〔PF-023 公式・仮〕
- 内蔵 GPU で動いているかの判定方法〔PF-012 公式・未確認〕
- Windows のクリップボードの履歴（Win+V）に、貼り付けのために置いた文字が残るか〔PF-013 実験・未確認〕
- 日本語の Windows の MSVC（cl.exe）は、BOM のない UTF-8 のソースを CP932 として読む。transcribe-cpp-sys 0.5.0 の `src/arch/canary/model.cpp` は、行末のコメントの `▁`（U+2581）が次の改行を飲み込み、`C2065: 'sp_space_id'` などで止まる。`/utf-8` を付けると通る。cl.exe は環境変数 `CL` を読むので、ルートの `.cargo/config.toml` の `[env]` に `CL = "/utf-8"` を足した（2026-11-29）〔PF-014 実験・確認済み〕
- Rust 1.100 の Cargo は、ビルドスクリプトの `OUT_DIR` を `target/debug/build/<パッケージ>/<ハッシュ>/out` にする（1.99 までは `build/<パッケージ>-<ハッシュ>/out`）。tauri-build 2.6.3 は `OUT_DIR` の3つ上を target のフォルダとみなすので、`resources/` を `target/debug/build/resources/` にコピーしてしまい、`bun run tauri dev` がトレイのアイコンを読めずに止まる（`lib.rs` の `unwrap`、NotFound）。tauri-build 2.8.0 は `build` のフォルダを探して直している。2つの版で小さなクレートを作って確かめた（2026-11-29）〔PF-015 実験・確認済み〕
- Windows Terminal は、既定（`trimPaste`）で貼る文の末尾の空白を消す。5 KiB を超える貼り付けは、既定（`largePasteWarning`）で確かめの画面が出る（[interaction](https://learn.microsoft.com/en-us/windows/terminal/customize-settings/interaction)）。末尾に空白のある文は、取り消しのキーで消さない〔PF-034 公式・仮〕
- 1回の Backspace で消える単位は、貼り先で違う。Windows Terminal＋PSReadLine では、サロゲートペアの絵文字が半分ずつ消える報告がある（[PSReadLine #1329](https://github.com/PowerShell/PSReadLine/issues/1329)、[terminal #16856](https://github.com/microsoft/terminal/issues/16856)）。Chromium の入力欄は、ZWJ や異体字セレクタの並びをまとめて消す作り（[BackspaceStateMachine](https://chromium.googlesource.com/chromium/src/+/HEAD/third_party/blink/renderer/core/editing/state_machines/backspace_state_machine.h)）。日本語（BMP の文字）は、どこでも1回で1文字の見込み。取り消しのキーは、ASCII・日本語・よく使う記号だけの文を消す〔PF-035 公式・仮〕
- `SendInput` は、渡した配列の入力を続けて入れ、利用者の入力やほかの `SendInput` と混ざらない。UIPI で止められても、戻り値や `GetLastError` では分からない（[SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)）〔PF-036 公式・仮〕
- 貼ったあとに利用者が操作したかは、`GetLastInputInfo` では分からない（最新の時刻が1つだけで、押した取り消しのキーも入力になる。[GetLastInputInfo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getlastinputinfo)）。handy-keys の低レベルのフック（キーボードとマウス）で、修飾キー以外のキーとマウスのボタンを押した回数を数える。enigo が送った入力は `dwExtraInfo = 100` で見分ける（enigo 0.6.1 の `EVENT_MARKER`）〔PF-037 コード・確認済み〕
- 取り消しのキー（Shift+無変換）を押して1秒たっても、`GetAsyncKeyState(VK_SHIFT)` が押されたままと返った回があった。原因は確かめていない。handy-keys の修飾キーの記録も、`GetAsyncKeyState` で押されていると取り込み直すため、Ctrl+無変換 のあと Ctrl を離しても押されたままになり、次にキーを押すまで戻らなかった。修飾キーを離したかは、フックが見た押す・離すだけで判断する（`handy_keys::modifiers_held`。`GetAsyncKeyState` からは足さず、外れたことだけを取り込む）。フックで見ると、離すまで0.1〜0.8秒だった〔PF-038 実験・確認済み〕

## PowerShell

- PowerShell 5.1 は `&&` を使えない。7 は使える〔PF-020 公式・仮〕
- PowerShell 5.1（と 7.2 以前）は、外部コマンドに渡す引数の中の `"` が正しく渡らない〔PF-021 公式・仮〕
- PowerShell は、全角のシングルクォート（U+2018〜U+201B）も `'` と同じ引用符として扱う〔PF-022 公式・仮〕

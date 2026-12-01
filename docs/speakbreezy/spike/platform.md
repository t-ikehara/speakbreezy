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

## ターミナル・Windows

- Git Bash の標準ターミナル mintty の貼り付けは Ctrl+V ではなく Shift+Insert。fork では前面のウィンドウのプロセスが `mintty.exe` のとき Shift+Insert で貼り、実機で貼れた（2026-12-01、利用者）〔PF-010 実験・確認済み〕
- Windows Terminal ではアクティブなプロセスが `WindowsTerminal.exe` になるため、中のシェルをほぼ判定できない。前面のウィンドウのプロセス名（`GetWindowThreadProcessId` → `QueryFullProcessImageNameW`）は、メモ帳で `notepad.exe`、Windows Terminal で `windowsterminal.exe`、Git Bash で `mintty.exe` になった。Windows 11 では、スタートメニューの「Windows PowerShell」も既定で Windows Terminal に開くので `windowsterminal.exe` になった（2026-12-01）〔PF-011 実験・確認済み〕
- 単独のコンソールのウィンドウ（conhost）で `GetWindowThreadProcessId` が返すのは、中で動くプロセス（bash.exe・wsl.exe・ssh.exe・cmd.exe など）の見込み。ConEmu は `conemu64.exe`／`conemu.exe`、PuTTY は `putty.exe` で、PuTTY の貼り付けは Shift+Insert（Ctrl+V は相手に ^V として届く）。fork のターミナルの一覧はこれを前提にしている。外れても改行を消すだけで安全側〔PF-023 公式・仮〕
- 内蔵 GPU で動いているかの判定方法〔PF-012 公式・未確認〕
- Windows のクリップボードの履歴（Win+V）に、貼り付けのために置いた文字が残るか〔PF-013 実験・未確認〕
- 日本語の Windows の MSVC（cl.exe）は、BOM のない UTF-8 のソースを CP932 として読む。transcribe-cpp-sys 0.5.0 の `src/arch/canary/model.cpp` は、行末のコメントの `▁`（U+2581）が次の改行を飲み込み、`C2065: 'sp_space_id'` などで止まる。`/utf-8` を付けると通る。cl.exe は環境変数 `CL` を読むので、ルートの `.cargo/config.toml` の `[env]` に `CL = "/utf-8"` を足した（2026-11-29）〔PF-014 実験・確認済み〕
- Rust 1.100 の Cargo は、ビルドスクリプトの `OUT_DIR` を `target/debug/build/<パッケージ>/<ハッシュ>/out` にする（1.99 までは `build/<パッケージ>-<ハッシュ>/out`）。tauri-build 2.6.3 は `OUT_DIR` の3つ上を target のフォルダとみなすので、`resources/` を `target/debug/build/resources/` にコピーしてしまい、`bun run tauri dev` がトレイのアイコンを読めずに止まる（`lib.rs` の `unwrap`、NotFound）。tauri-build 2.8.0 は `build` のフォルダを探して直している。2つの版で小さなクレートを作って確かめた（2026-11-29）〔PF-015 実験・確認済み〕

## PowerShell

- PowerShell 5.1 は `&&` を使えない。7 は使える〔PF-020 公式・仮〕
- PowerShell 5.1（と 7.2 以前）は、外部コマンドに渡す引数の中の `"` が正しく渡らない〔PF-021 公式・仮〕
- PowerShell は、全角のシングルクォート（U+2018〜U+201B）も `'` と同じ引用符として扱う〔PF-022 公式・仮〕

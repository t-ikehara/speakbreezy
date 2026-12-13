# SpeakBreezy（仮）

Windows で日常の開発に使う音声入力アプリ。話した文章を入力欄に貼るテキストモードと、日本語の指示を1行の CLI コマンドにしてターミナルに入れるコマンドモードを持つ。Handy の fork として作り、最初の利用者は作った本人。

エージェント向けの指示は、このファイルだけに書く。ルートの `CLAUDE.md` は、このファイルと本家の `AGENTS.md`（Handy の開発の決まり）を読み込むだけ。本家の `AGENTS.md` は変えない。本家の決まりのうち、PR・Issue のテンプレートとコミットの接頭辞（`feat:` など）は、本家に PR を出すときだけ従う。

## 最初に読むもの

| ファイル | 中身 | 読むとき |
|---|---|---|
| `docs/speakbreezy/01-product.md` | 何を、誰のために作るか | 最初に1回。機能の判断に迷ったとき |
| `docs/speakbreezy/02-architecture.md` | 技術の構成、データ、安全の方針 | 実装の前 |
| `docs/speakbreezy/03-roadmap.md` | フェーズ、完了の条件、タスク | 毎回の作業の開始時 |
| `docs/speakbreezy/04-decisions.md` | 決定／仮／未確認、判断の記録 | 判断が必要なとき。判断したとき |
| `docs/speakbreezy/spike/` | 外の仕様（Handy・Claude Code・シェル・API）について調べた事実 | 外の仕様に頼る実装の前 |

`docs/speakbreezy/archive/design-memo-v3.md` は振り分け済みの原本。読まなくてよく、直さない。

## 進め方

- `docs/speakbreezy/03-roadmap.md` の、今のフェーズの最初の未完了タスクから進める。順番を変えたほうがよければ、変えずに提案する
- 1タスクずつ：着手の前に、やることと完了の条件を短く伝える → 実装する → テストする → 確認する（下の「確認」）→ タスクにチェックを付ける
- 外の仕様（API・ツール・ファイルの形式・Handy のコード）は推測で実装しない。調べた結果（`docs/speakbreezy/spike/` か公式のドキュメント）を根拠にする。なければ調べて書いてから実装する。spike で「仮」の事実に頼るときは、先に確かめて「確認済み」にする
- 自分で決めたこと（ライブラリの選定、仕様の解釈）は `docs/speakbreezy/04-decisions.md` に1行で追記する
- docs は計画。実装でよりよい形が見つかったら、docs を直して判断の記録に残し、ユーザーに伝える。目的・範囲・「守ること」を変えるものは、先にユーザーに確認する
- docs にない機能を足したくなったら、実装せずに提案し、ロードマップの「候補」に足す
- フェーズの完了の条件を満たしたら、次に進む前にユーザーに確認する
- モックを作る前に、参考のスクリーンショット（Superwhisper など）を `mocks/reference/` に置くようユーザーに頼む。スクリーンショットは抜け漏れの確認だけに使い、見た目はオリジナルにする

## 確認

- サブエージェントに、タスクの完了の条件・差分（`git diff main...`）・関係する docs だけを渡す。実装の判断の説明は渡さない（追認を防ぐ）
- 見るのは、機械では見つからないもの：docs の仕様どおりか、「守ること」に反していないか、テストが完了の条件を確かめているか。型・整形・テストは静的チェックとテストに任せる
- 重さで回数を変える。確認させるときは、重要に当たるかも答えさせる
  - 重要（「守ること」に触れる差分：キーや文字をほかのアプリに送るもの、外への通信、API キー、利用者のファイルへの書き込み、データを消す・書き換えるもの。迷ったら重要）：確認 → 直す → 直した差分だけを確認する、を回す。上限は3回で、超えたら止めてユーザーに報告する。`/security-review` も1回通す
  - 普通：確認は1回
  - 軽い（文言・docs の小さな直し・整形）：確認を省く
- モックは、`design-critic` と `ai-slop-detector` のエージェントがあれば、それで確認する
- 止める条件は「不具合・『守ること』の違反・完了の条件を満たさないもの」がなくなったとき。言い回しや好みの指摘は、その回で直すか見送り、そのために確認を回し直さない

## 整理（フェーズの区切りごと）

- `docs/speakbreezy/04-decisions.md` の判断の記録のうち、今の決まりに取り込まれた・古くなったものを `docs/speakbreezy/archive/` に移す
- この `AGENTS.md` の決まりに例外や条件を足し続けて長くなった段落は、書き直すか別のファイルに分けて参照だけにする
- 残りのフェーズの量が見込みより増えていたら、範囲を削って先に使える形にする案をユーザーに出す

## 守ること

- Enter を送らない。Handy の Auto Submit はオフに固定する。コマンドモードの出力は必ず1行にする（詳しくは `docs/speakbreezy/02-architecture.md` の「安全の方針」）
- 貼り先のウィンドウが録音開始時とずれていたら貼らない
- LLM に送るのは、文字起こしの文、語彙の語の一覧、補正の指示（プロンプト）だけ。コードやファイルの中身は送らない
- LLM には API キーだけを使う。サブスクの OAuth トークンは使わない
- API キー・`.env`・個人の音声や文字起こしの履歴を、リポジトリに入れない。抽出スクリプトは `.env` などの秘密情報を読まない
- 音声は標準では保存しない。テストセットとして意図して保存したものだけを残す
- 書き込んでよい場所：このリポジトリと、アプリの設定（`%APPDATA%\<アプリ名>\`）。Handy 本体や、ほかのアプリの設定は開発中に書き換えない
- GitHub の fork の作成・push・本家（`cjpais/Handy`）への PR や Issue は、ユーザーに確認してから行う

## コーディング

- Handy に合わせる：Tauri 2.11（Rust edition 2021、stable）＋ React 18・TypeScript 5.6・Vite 6、パッケージは Bun。書き方は本家の `AGENTS.md` の「Code Style」に従う
- `docs/speakbreezy/` は Prettier の対象から外している（`.prettierignore`）
- 対象の OS：Windows 11。Mac・Linux は壊さない程度にする
- 自作の部分は独立したモジュールにし、Handy 本体のファイルの変更を最小限にする
- アプリ名は仮なので、名前を書く場所を1か所にまとめる
- 外から来るデータ（CSV、API の応答）は検証する。読めないものは例外で止めず、件数を数えて縮退する
- コメントは、例外的な指定の理由だけを短く書く
- コミットは1タスクにつき1つを目安にする
- タスクのまとまりごとに main からブランチを切り、PR を作る。マージはユーザーが行う
- 別のセッションが同じディレクトリで作業しているときは、git worktree で分ける

## コマンド

本家の `AGENTS.md` の「Development Commands」にあるもの。よく使うものと、自作の部分で足したものをここに書く。

| コマンド | 中身 |
|---|---|
| `bun install` | 依存を入れる |
| `bun run tauri dev` | 開発モードで起動する（先に Silero VAD のモデルを `src-tauri/resources/models/` に置く。本家の `AGENTS.md`） |
| `bun run lint` | ESLint |
| `bun run format:check` | Prettier と cargo fmt の確かめ |
| `cargo clippy` | Rust の静的チェック（`src-tauri/` で実行） |
| `cargo test` | Rust のテスト（`src-tauri/` で実行） |
| `bun src/speakbreezy/brand.test.ts` | アプリ名の置き換えのテスト（画面の文に「Handy」が残らないか） |
| `bun src/speakbreezy/models.test.ts` | 標準のモデルのテスト（おすすめの先頭が標準のモデルか、Rust 側と id が同じか） |
| `bun src/speakbreezy/overlay/levels.test.ts` | 録音オーバーレイの声の値のテスト（部屋の音で動かない、小声でも動く、Rust 側と下限の値が同じか） |
| `bun src/speakbreezy/overlay/wave.test.ts` | 録音オーバーレイの縦線のテスト（高さは声の強さに比例して最大7割、揺らぎで隣どうしに差が出る、文字起こし中にそろう） |
| `bun src/speakbreezy/overlay/state.test.ts` | 録音オーバーレイの状態の振り分けのテスト（言葉を出すのは通知のときだけ、色は録音中だけ） |
| `bun src/speakbreezy/overlay/mode.test.ts` | 録音オーバーレイのモードの色のテスト（カスタムモードの間だけ色を変える、決まった値のほかはテキストモードとして扱う） |
| `bun src/speakbreezy/onboarding/plan.test.ts` | 初回の案内のモデルの計画のテスト（代わりのモデルを先に使う、標準のモデルが入ったら切り替える、利用者が選んだら計画を捨てる、再開は5回まで） |
| `bun src/speakbreezy/standard/list.test.ts` | 標準リストの一覧のテスト（効いている数は項目とジャンルがオンのものだけ、項目は同じキーでまとめてオンオフする） |
| `bun src/speakbreezy/history/applyLog.test.ts` | 適用ログの表示のテスト（変わったところの印、要約の数、ルールの層、アプリの名前、時間の分け方） |
| `bun src/speakbreezy/settings/modeRules.test.ts` | カスタムモードの画面の決まりのテスト（`${output}` と名前がないと保存しない、一覧の要約の行、Rust 側と `${output}`・モデルが同じか） |
| `src-tauri/target/debug/handy.exe --regress tests/expected.csv` | 回帰テスト（テストセットを話して入れたときと同じ流れに通し、用語の正解数を出す。先に `src-tauri/` で `cargo build`。`--json` で JSON） |
| `src-tauri/target/debug/handy.exe --regress tests/expected.csv --llm` | 回帰テストに LLM 補正も通す（送った数・待った時間・誤爆の数も出す。設定の Anthropic の API キーを使う。`--llm-always` で全部送る、`--llm-dry-run` で送る文と怪しい語だけを見る） |
| `bun scripts/speakbreezy/generate-icons.ts` | ロゴからアプリとトレイのアイコンを作り直す |

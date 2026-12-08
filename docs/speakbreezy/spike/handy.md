# Handy・handy-keys・音声認識モデル

調べた環境：Handy v0.10.2（タグ `v0.10.2`、コミット a822741）のソース。2026-11-28。ファイルのパスは `src-tauri/src/` からの相対。行番号はこの版のもの。

## 全体

- Handy は MIT ライセンス、Tauri 2.x（Rust＋React・TypeScript）製〔HD-001 ソース・確認済み〕
- 「一番 fork しやすいアプリ」を掲げ、録音→文字起こし→貼り付けの段階が分かれている〔HD-002 公式・仮〕
- 本家は「1つのツールに1つの仕事」を掲げている〔HD-003 公式・仮〕
- Handy の名前とロゴは fork で使えない（ブランド方針）〔HD-004 公式・仮〕
- 本家の Discussion で、正規表現による単語置換を求める声がある（[#168](https://github.com/cjpais/Handy/discussions/168)）〔HD-005 公式・仮〕
- 本家は機能の受け付けを止めている（feature freeze）。新しい機能の PR は、Discussions で支持を集めてからとされる（本家の `AGENTS.md`）〔HD-007 ソース・確認済み〕
- 本家のリポジトリのルートに `AGENTS.md`・`CLAUDE.md`（中身は `Read @AGENTS.md` の1行）・`docs/`（`docs/troubleshooting/` だけ）がある〔HD-008 ソース・確認済み〕
- 開発の道具：Rust（stable）と Bun。`bun run tauri dev`、`bun run lint`、`bun run format`（Prettier＋cargo fmt）、`cargo clippy`。開発には Silero VAD のモデルを `src-tauri/resources/models/` に置く必要がある（本家の `AGENTS.md`、`BUILD.md`）〔HD-009 ソース・確認済み〕
- 利用者に見せるエラーは `notices::raise` に一本化されている。新しいエラーは `NoticeCode` を足し、各言語の翻訳に文言を足す（本家の `AGENTS.md`）〔HD-050 ソース・確認済み〕
- 画面の文字はすべて i18next の翻訳を使い、ESLint で直書きを禁じている〔HD-051 ソース・確認済み〕

## 文字起こしから貼り付けまでの流れ

ショートカットを押すと、`actions.rs` の `ACTION_MAP`（1090行目）でキーの割り当て（binding）の ID から処理を選ぶ。ID は `transcribe`（LLM 補正なし）、`transcribe_with_post_process`（あり）、`cancel`、`test`。前の2つは同じ `TranscribeAction { post_process: bool }` で、違いはこの bool だけ〔HD-060 ソース・確認済み〕

`TranscribeAction::stop`（actions.rs 700行目〜）の中の順番〔HD-061 ソース・確認済み〕：

1. `rm.stop_recording` で音声のサンプルを受け取る
2. WAV を履歴のフォルダに保存する（`handy-<時刻>.wav`、775〜783行目）。並行して `tm.transcribe_recording(samples)` で文字起こしする（790行目）
3. 文字起こしの中（`managers/transcription.rs` の `post_process_transcription_text`、1688行目）で、中国語の字体の変換 → カスタム単語のあいまい一致 → フィラー除去 → 空白の整理、の順に直す。ここにはモードの情報が来ない
4. `process_transcription_output`（actions.rs 458行目）で LLM 補正をする（`post_process` が true のときだけ）
5. WAV の保存に成功していれば、履歴に保存する（861行目）。保存するのは補正の前後の文
6. `transcription_hook::apply` で外部コマンドに文字列を渡し、書き換えてもらう（876行目）
7. 別のスレッドで `utils::paste` → `clipboard.rs` の `paste`（902行目）で貼る

- 自作の処理を差し込む場所の候補は 02-architecture.md の「Handy への差し込み」に書いた〔HD-006 ソース・確認済み〕

## 音声認識モデル

- 文字起こしは、どのモデルも transcribe-cpp 0.4.2（GGUF／ggml）で動く（Cargo.toml）〔HD-010 ソース・確認済み〕
- Whisper Large v3 Turbo は量子化 Q8_0 で約 0.89GB〔HD-011 公式・仮〕
- Handy 同梱のベンチマーク（FLEURS）での日本語の誤り率：Fun-ASR-MLT-Nano 2.32%、Whisper Turbo 4.82%。Handy の説明で Fun-ASR Nano は「日本語に最適」〔HD-012 公式・仮〕
- Fun-ASR のライセンス〔HD-013 公式・未確認〕
- 自分の PC（RTX 4060 Laptop）で、キーを離してから貼られるまでは約 1.0〜2.3 秒（Whisper Large v3 Turbo、カスタム単語あり、4.6〜7.1 秒の発話）。電源接続時とバッテリー駆動時で大きな差はなく、体感はどちらも「すぐ」。詳しくは下の「自分の PC での試し」〔HD-014 実験・確認済み〕
- 配布版は Windows で Vulkan で GPU を使う。暗黙の Vulkan レイヤー（オーバーレイ等）は `main.rs` で切っている〔HD-015 ソース・確認済み〕
- CUDA で自前ビルドして約 3.2 倍速くなった報告がある（[#494](https://github.com/cjpais/Handy/discussions/494)、RTX 4060 Ti）。ただし音声認識エンジンが transcribe-cpp に変わり、当時の手順はそのまま使えない〔HD-016 公式・仮〕

## 自分の PC での試し（2026-11-28、Handy v0.10.2）

手順は [phase0-test.md](../phase0-test.md)。PC は RTX 4060 Laptop、マイクは内蔵（マイク配列）だけ、静かな部屋。

- Releases のインストーラ（`Handy_0.10.2_x64-setup.exe`）で入った。最初の文字起こしまで約 70 分で、ほとんどがモデルのダウンロード待ち（回線が遅かった）。Whisper Large v3 Turbo の追加のダウンロードは約 30 分〔HD-062 実験・確認済み〕
- どちらのモデルも、GPU（NVIDIA GeForce RTX 4060 Laptop GPU、Vulkan1）で動いた（ログの「bound device」）。設定の画面に「ハードウェアアクセラレーション」の項目はなく、設定ファイルの `transcribe_accelerator` は `auto`〔HD-063 実験・確認済み〕
- 用語の正解数（テストセット10文の用語26個。用語の文字列がそのまま出たら正解。括弧は大文字・小文字を区別しない数）〔HD-064 実験・確認済み〕

  | 条件 | モデル | カスタム単語 | 正解 |
  |---|---|---|---|
  | B | Fun-ASR Nano（初期のモデル） | なし | 6/26（7） |
  | A | Whisper Large v3 Turbo | なし | 8/26（12） |
  | C | Whisper Large v3 Turbo | あり（13語） | 11/26（18） |

- Fun-ASR Nano は、英語の語の多くをカタカナで書いた（「パッケージジェイソン」「クラウドコード」「ヒットハブアクションズ」）。T09 では語の間に空白が入った（「明日、 いや、 明後日 に ピーアール の…」）。FLEURS での誤り率（HD-012）とは逆に、技術用語の多い文では Whisper のほうが良い〔HD-065 実験・確認済み〕
- Whisper でカスタム単語を入れると、`useAuth`・`Authorization`・`GitHub Actions`・`Tailwind CSS` が正しくなった。一方で、悪くなった語もある：`feature/login` が「featureスラッシュログイン」から「feature.com.login」に、`Header.tsx` が「ヘッダーTSX」から「Headder TSX」に変わった〔HD-066 実験・確認済み〕
- カスタム単語を入れても直らなかった語：`Claude Code`（クロードコード）、`CLAUDE.md`（cloud.md）、`scripts`（スクリプツ）、`format`（フォーマット）、`components`（コンポーネンツ）、`Node 20`（Node20）。`Claude Code` と `CLAUDE.md` はカスタム単語に入れていたのに出なかった。置換ルール（Phase 1・2）で直す対象になる〔HD-067 実験・確認済み〕
- 日本語のフィラー「えっと」「ええ」は、Handy のフィラー削除（オン）では消えなかった（Fun-ASR の結果に残った）。Whisper は、モデル自身がフィラーを書かなかった。言い直し（T09「明日、いや、明後日に」）は、どの条件でもそのまま残った〔HD-068 実験・確認済み〕
- モデルの言語が「自動」のまま、Whisper Large v3 Turbo で「テストで話しています」と話すと、「Testo de hanašte jimás.」と書かれたことがある（短い発話。チェコ語などと判定されたとみられる）。言語を日本語に固定すると避けられる見込み（2026-12-01、利用者）〔HD-085 実験・確認済み〕
- 「使用する言語」で日本語を選ぶと、設定ファイルでは `spoken_languages: ["ja"]` になり、`selected_language` は `auto` のまま。ログでは Whisper に言語を指定せずに渡し（`language=None`）、モデルが ja と判定した〔HD-069 実験・確認済み〕
- 速さの内訳（ログ。Whisper、カスタム単語あり）〔HD-070 実験・確認済み〕

  | 電源 | 発話 | 録音を止めて音声を受け取る | 文字起こし | 貼り付け | 合計 |
  |---|---|---|---|---|---|
  | 接続 | 6.8 秒 | 0.19 秒 | 0.56 秒 | 0.23 秒 | 約 1.0 秒 |
  | 接続 | 4.6 秒 | 0.76 秒 | 0.64 秒 | 0.23 秒 | 約 1.6 秒 |
  | 接続 | 6.3 秒 | 0.96 秒 | 0.53 秒 | 0.24 秒 | 約 1.7 秒 |
  | バッテリー | 5.7 秒 | 0.17 秒 | 1.84 秒 | 0.23 秒 | 約 2.2 秒 |
  | バッテリー | 4.7 秒 | 0.18 秒 | 0.58 秒 | 0.24 秒 | 約 1.0 秒 |
  | バッテリー | 7.1 秒 | 0.16 秒 | 1.41 秒 | 0.24 秒 | 約 1.8 秒 |

- 録音を止めたあと、マイクを閉じるのに最大で約 0.95 秒かかることがある（ログの「stream released in 946ms」）。録音の開始（マイクを開く）にも 0.1〜1.1 秒かかる〔HD-071 実験・確認済み〕
- 2026-12-03 に開発版で10回ずつ話して測った（電源接続、メモ帳、5〜13秒の発話）。本家のままでは「録音を止めて音声を受け取る」がマイクを閉じる時間（ログの stream released）とほぼ同じで 0.2〜2.4 秒かかり、キーを離してから貼られるまでの合計は 1.2〜3.4 秒、10回中3回が 2.5 秒を超えた。音声は止めた時点で手元にあり、`managers/audio.rs` の `stop_recording` がマイクを閉じ終えてから戻るのが原因。マイクを別のスレッドで閉じるようにすると、受け取りは 0.01〜0.02 秒、合計は中央値 0.99 秒・最大 1.08 秒（文字起こし 0.66〜0.83 秒、貼り付け 0.23〜0.25 秒）〔HD-092 実験・確認済み〕
- マイクを別のスレッドで閉じるようにしたあと、続けて話した9回目で、マイクを開く処理（WASAPI、インテル スマート・サウンドのマイク配列）が10秒で終わらず録音できなかった。そのあとも開くのに3〜8秒かかり、デバイスを探すだけで3.3秒かかった回もある。閉じる途中で次を開けるようになったのが引き金か、ドライバーがもともと不安定かは分かっていない（この回のマイクを閉じる時間はログに残っていない）。開く前に閉じ終わるのを待つようにしたあとの19回では、開くのは0.07〜0.7秒、閉じるのは0.1〜0.4秒で、待つことは一度もなく、止まることもなかった。中身のある18回で、キーを離してから貼られるまでは中央値 0.93 秒・最大 1.08 秒（1.0 秒を超えたのは4回）〔HD-093 実験・仮〕
- ヒント語ありで6回話すと、キーを離してから貼られるまでは 0.84〜1.14 秒だった。例外が2回あり、起動して最初の回は 1.96 秒（読み込み）、1回はマイクのドライバーの届けが途切れ（xrun）、録音を止める処理が 2.93 秒待って合計 3.8 秒になった。止める処理は、録音のライブラリ（handy-recorder 0.1.1）がコールバックの一時停止の返事を待つもので、その上限（2秒・5秒）はライブラリの中に固定されている。話し終えてからキーを離すまでは 0.19〜0.35 秒が4回、約 1.1 秒が2回。止める処理を待つのを最大 0.2 秒にしたあと、確かめるために上限を一時的に 0 秒にして8回話すと（すぐ続けて話した回を含む）、8回とも写しの音声で文字起こしへ進んで貼られ、遅れた止める処理のあとにマイクが閉じ、エラーはなかった。写しに届いていなかった音声は 64〜96ms が7回、704ms が1回（届けの処理が遅れていた）〔HD-094 実験・確認済み〕
- 録音の開始が遅れて、話し始めが切れたと見られる例が1つある（T10 の文の先頭「Docker Compose で」が抜けた。この回は最初の音が入るまで 392ms）〔HD-072 実験・仮〕
- Fun-ASR Nano の最初の読み込みに約 38 秒かかった〔HD-073 実験・確認済み〕
- 設定の「履歴上限」の入力欄に数字をキーボードで打つと、1文字ごとに入力欄からフォーカスが外れる。ショートカットが2つのキーの組み合わせ（Ctrl+Space）だと、長押しはしにくい〔HD-074 実験・確認済み〕
- テストの間（約2時間）のログに、ERROR や panic はなかった〔HD-075 実験・確認済み〕
- Slack・Chrome・VS Code・ターミナルで、貼り付けに失敗しなかった。全体に少し待つので、文字起こし中の表示がもっと分かりやすいとよい（利用者の感想）〔HD-076 実験・確認済み〕

## カスタム単語・フィラー

- カスタム単語は、モデルが「vocabulary」の機能を持つなら、全部をそのまま transcribe-cpp の `vocabulary` に渡す（`managers/transcription.rs` の `vocabulary_for_model`、1616行目）。持たないモデルでは、文字起こしのあとにあいまい一致で直す。モデルに渡したときは、あいまい一致をしない〔HD-020 ソース・確認済み〕
- Handy 側では、`vocabulary` に渡す語の数やトークン数を打ち切らない〔HD-024 ソース・確認済み〕
- あいまい一致（`audio_toolkit/text.rs` の `apply_custom_words`、151行目）は、空白で区切った語の 1〜3 語の並びを、レーベンシュタイン距離と Soundex で比べる。日本語や中国語の文字（CJK）の語では、あいまい一致を飛ばす（テスト `test_apply_custom_words_skips_cjk_fuzzy_matching`）。空白のない日本語の文には、ほぼ効かない〔HD-025 ソース・確認済み〕
- `vocabulary` は transcribe-cpp 0.4.2 の C++ 側（transcribe-cpp-sys 0.4.2）でモデルごとの形に整えられる。Rust 側は語の一覧をそのまま渡すだけ（transcribe-cpp の `src/session.rs`）〔HD-023 ソース・確認済み〕
  - Whisper：語を「, 」でつなぎ、先頭に空白を付けて、前の文脈の枠（`<|startofprev|>`）に入れる（`src/arch/whisper/model.cpp` 992行目）
  - Fun-ASR Nano：中国語の前置き（「请结合上下文信息，更加准确地完成语音转写任务。…热词列表：[」）のあとに、語を「, 」でつないで「]」で閉じる（`src/arch/funasr_nano/model.cpp` 168〜196行目）
  - どちらも、上限のトークン数に入りきらないときは、先頭から入るだけの語を残し、残りを捨てて警告をログに出す（`src/transcribe-prompting.cpp` の `fit_terms_and_context`）。並びの順が優先順になる
- Whisper の前の文脈の枠の上限は、デコーダの窓の長さ（`dec_max_target_positions`）の半分から1を引いた数（`whisper_prev_cap`、model.cpp 943行目）。標準の Whisper の窓は 448 なので 223 トークン〔HD-022 ソース・確認済み〕
- Fun-ASR Nano の語の枠の上限は、文脈の窓の長さから、生成用の 256・音声のトークン数・前後の決まり文の 48 を引いた数（`hotword_budget`、model.cpp 183行目）。Whisper より大きい〔HD-027 ソース・確認済み〕
- Whisper の `initial_prompt`（Handy の設定にはない）と `vocabulary` は同時に使えない（model.cpp 3551行目）〔HD-028 ソース・確認済み〕
- transcribe-cpp に `cuda` の機能フラグがある（transcribe-cpp の `Cargo.toml`）。CUDA 対応のビルドは、このフラグで作れる見込み〔HD-057 ソース・仮〕
- 「使用する言語」（`spoken_languages`）は、オンボーディングのモデルのおすすめ、トレイの言語のメニュー、言語を自分で判定できないモデルの判定の候補に使う。Whisper のように自分で判定できるモデルで、モデルの言語が「自動」（`selected_language` が `auto`）なら、既定の `language_detection`（`WhenNeeded`）ではこの一覧は効かず、モデルが自分で判定する（`language_detection/policy.rs` の `plan`・`auto_language`）。判定のぶれを止めるには、モデルの言語を固定する。phase0-test.md の「使用する言語＝日本語（自動判定のぶれをなくす）」の理由は、Whisper には当たらない〔HD-079 ソース・確認済み〕
- フィラーの既定の対象は、どの言語でも「uh」「hmm」など。言語ごとに足すのは英語・ドイツ語・フランス語だけで、日本語はない（text.rs 308〜324行目）〔HD-021 ソース・確認済み〕
- `custom_filler_words` を設定すると既定の対象を置き換える（足すのではない）。各語は `(?i)\b語\b[,.]?` の正規表現になる。日本語は文字が続くので、前後が句読点・空白・文の端でないと `\b` に当たらず、消えないと考えられる〔HD-026 ソース・仮〕
- Rust の regex クレート（Handy は `regex = "1"`）は先読み・後読みを使えない〔HD-030 公式・仮〕
- 回帰テストの CLI（`handy.exe --regress tests/expected.csv`、2026-12-02）で、Phase 1 の終わりの正解数は 8/26（大文字・小文字を区別しない数で 12/26）。モデルは Whisper Large v3 Turbo（Q8_0）、カスタム単語なし、置換ルールなし、フィラー除去は設定どおり。Phase 0 の条件 A（同じモデル、カスタム単語なし）と同じ数で、CLI が Phase 0 と同じものを測っていることも確かめられた。テストセットの WAV は、アプリが録音のときに無音の除去（VAD）を通してから保存したものなので、話して入れたときと同じ音声になる。利用者のフック（`hooks/transcription`）は通さない〔HD-090 実験・確認済み〕
- 語彙の3層とヒント語の仕組みができたところで、回帰テストの CLI で合格ライン（U-23）の正解数を測った（2026-12-03、利用者が条件を選んだ）。A：自分用の `vocabulary.csv` に Phase 0 の13語を `hint=true` で入れただけで 11/26（区別しない数で 18/26）。Phase 0 の条件 C と同じ数。B：A に、ふだんの入力でも同じように聞き間違えそうな語の置換ルール10行（クロードコード → Claude Code、cloud.md → CLAUDE.md、スクリプツ → scripts、コンポーネンツ → components、フォーマット → format、ヘッダーTSX → Header.tsx、Node20 → Node 20、UseAuth → useAuth、Text-SM → text-sm、Text-Base → text-base）を足して 21/26（区別しない数で 25/26）。残ったのは `feature/login`（「feature.com.login」と出る。この1回の形に合わせたルールは作らなかった）。どちらも合格ラインの 18/26 以上。Whisper は大文字・小文字を区別する数を落としやすく（「Lint」「Any」など文頭や単独の語）、置換ルールで直る〔HD-091 実験・確認済み〕

## ショートカット（handy-keys）

- キーの受け取りは、handy-keys 0.3.5（crates.io の外部クレート）と rdev の2つの実装があり、設定 `KeyboardImplementation` で選ぶ〔HD-033 ソース・確認済み〕
- handy-keys では、設定の文字列を `handy_keys::Hotkey` に解析して登録する（`shortcut/handy_keys.rs` 191行目）。無変換・変換を足すなら、この解析とキーの対応表（クレートの中）に手を入れることになる〔HD-034 ソース・確認済み〕
- 単独キー・左右を区別した修飾キー・F13〜F24・長押しと短押しの両対応を持つ〔HD-031 公式・仮〕
- handy-keys 0.3.5 は、Windows で無変換（VK_NONCONVERT、0x1D）と変換（VK_CONVERT、0x1C）を扱えない。Windows のキーの対応表（クレートの `src/platform/windows/keycode.rs` の `vk_to_key`）にどちらもなく、表にないキーは `None` になってショートカットに使えない〔HD-032 ソース・確認済み〕（crates.io の handy-keys-0.3.5.crate）。fork では `src-tauri/vendor/handy-keys/` に置いて足した（2026-11-29）
- ブラウザの `KeyboardEvent.code` では、無変換が `NonConvert`、変換が `Convert`（W3C の UI Events KeyboardEvent code Values）〔HD-077 公式・仮〕
- handy-keys は MIT ライセンス（リポジトリは handy-computer/handy-keys）〔HD-036 ソース・確認済み〕
- キーの種類（`src/types/key.rs` の `Key`）には、Mac の JIS キーボード用に `JisEisu`（英数）と `JisKana`（かな）がある。名前の解析では「eisu」「英数」「kana」「かな」なども受け付ける（key.rs 444〜445行目）。無変換・変換はない〔HD-037 ソース・確認済み〕
- Handy は handy-keys を `HotkeyManager::new_with_blocking()` で起動する（Handy の `shortcut/handy_keys.rs` 98行目）。この形では、登録したショートカットのキーを Windows の低レベルのキーボードフックで止め（`LRESULT(1)`）、ほかのアプリに渡さない〔HD-038 ソース・確認済み〕
- handy-keys で登録して止めた無変換は、IME にも届かない。IME のオンとオフの両方で無変換を押しても、タスクバーの表示が「あ」と「A」の間で切り替わらず、録音して貼れた。メモ帳・VS Code・Windows Terminal・ブラウザで確かめた（2026-11-29、利用者）〔HD-039 実験・確認済み〕
- 管理者として実行した PowerShell が前面のとき、無変換を押しても録音は始まらず、見た目には何も起きなかった（2026-11-29、利用者）。昇格していないアプリの低レベルフックにキーが届かない（UIPI）ためと考えられる。管理者のウィンドウでは音声入力できない〔HD-080 実験・確認済み〕
- 録音のキャンセルは本家にある。既定のキーは `escape`（ショートカットの ID は `cancel`）で、録音を始めたときだけ登録し、止めたときに外す（`shortcut/mod.rs` の `register_cancel_shortcut`・`unregister_cancel_shortcut`。Linux では登録しない）。押すと `utils::cancel_current_operation` が録音と文字起こしを止め、coordinator を待機に戻す。handy-keys は押されたキーごとに照合するので、無変換を押したままでも Esc が当たる。そのあと無変換を離しても、待機の状態では何も起きない（テスト `hold_or_toggle_cancel_while_held_ignores_the_release`）〔HD-081 ソース・確認済み〕
- Windows の実機で、無変換の長押し中・短押しで録音中のどちらでも、Esc で何も貼られなかった。録音中の Esc は Claude Code に届かず（入力欄の文字が残った）、キャンセルの直後も録音でき、録音していないときの Esc はふつうに効いた（2026-11-30、利用者）〔HD-082 実験・確認済み〕
- 画面側（`src/`）には、キーの名前を独自に扱う処理はない（キーの記録も handy-keys の `KeyboardListener` で行う）〔HD-056 ソース・確認済み〕
- 本家の Windows の既定のショートカットは、録音が `ctrl+space`、LLM 補正つきが `ctrl+shift+space`（settings.rs 961・981行目）〔HD-035 ソース・確認済み〕。fork では録音の既定を `nonconvert` にした
- 「既定に戻す」（`reset_binding`）は、`get_default_settings()` ではなく、設定ファイルに保存された `default_binding` に戻す。起動時に足すのは、設定ファイルにないショートカットだけ（`shortcut/mod.rs` 282行目、`settings.rs` の `get_settings`）〔HD-078 ソース・確認済み〕

## 貼り付け

- 貼り付けの方法は設定 `paste_method` で、アプリ全体で1つ：`Direct`（キー入力で打つ）／`CtrlV`／`CtrlShiftV`／`ShiftInsert`／`None`／`ExternalScript`。送り先ごとには変えられない〔HD-048 ソース・確認済み〕
- クリップボード経由の貼り付けでは、元の文字（なければ画像）を覚えておき、貼ったあと `paste_delay_after_ms` 待ってから戻す。元が空ならクリップボードを空にする（`clipboard.rs` の `paste_via_clipboard`、74行目）〔HD-042 ソース・確認済み〕
- クリップボード経由の貼り付けの約 0.23 秒の内訳：クリップボードに書いてから Ctrl+V を送るまでの `paste_delay_ms`（本家の既定 60ms。設定の説明は「違う文が貼られるなら増やす」）、Ctrl を押したままにする 100ms、`paste_delay_after_ms`（60ms）、元の中身の読み書き。文字が出るのは Ctrl+V を送った時点なので、待たされると感じるのは前の 60ms だけ。後ろの 160ms は文字が出たあとで、縮めると貼り先が読む前に元の中身に戻り、古い中身が貼られるおそれが増える（本家の `paste_tx/mod.rs` の説明、#502）〔HD-095 ソース・確認済み〕
- `paste_delay_ms` を 0 にして、VS Code・Windows Terminal・ブラウザーの入力欄で11回話すと、11回とも話した文がそのまま貼られ、先にコピーしておいた語が貼られたり何も出なかったりした回はなかった（2026-12-03、Ctrl+V、クリップボードを変えない設定、Windows のクリップボードの履歴（Win+V）は有効）。貼り付けにかかる時間は 0.17〜0.26 秒（前は約 0.23 秒）。録音を止めてから貼り付けのスレッドを作るまでは 0.37〜0.81 秒（2〜3 秒の発話）で、文字起こしが終わってから貼り付けのスレッドを作るまでに 0.02〜0.08 秒ある。Ctrl+V を送る直前で測るログ（「Paste keys sent … after the recording stopped」）に替えて、メモ帳で5回話すと 0.40〜1.00 秒（2〜3 秒の発話。1.00 秒の回は文字起こしが 0.90 秒）〔HD-096 実験・確認済み〕
- 速さを測るときに話す文を2つに決めた。短い文「明日の打ち合わせの資料を、午前中に共有フォルダへ置いておきます。」（音声 4.0〜4.6 秒）、長めの文「先ほどの変更をプルリクエストにまとめました。テストはすべて通っていますが、設定画面の文言だけ確認してもらえると助かります。急ぎではないので、明日の午後までに見てもらえれば大丈夫です。」（音声 9.9〜12.3 秒）。2026-12-04 に、止める処理の上限 0.2 秒と貼る前の待ち 0ms を入れた開発版で、メモ帳に各5回話すと、録音を止めてから Ctrl+V を送るまで（ログの「Paste keys sent」）は、短い文 0.60〜0.78 秒、長めの文 0.73〜0.87 秒、10回の中央値 0.77 秒・最大 0.87 秒。止める処理の上限を超えた回はない。ヒント語 13 語あり、Whisper Large v3 Turbo（Q8_0）〔HD-097 実験・確認済み〕
- 2026-12-07 にテストセットの録音で続けて15回話すと、2回、話した文が貼られなかった。1回は、マイクを閉じる処理が失敗した（ログの「Closing the microphone failed」）直後に、次にマイクを開くのに 7.9 秒かかり、その間に話した声が入らず音声が空だった。もう1回は、マイクの最初の音が届くまで 1.6 秒かかり、止める処理の上限 0.2 秒を超えて、届いていた分（空）で進んだ。どちらも通知は出ず、何も貼られなかった。別の回では、最初の音が届くまで 0.48 秒かかり、話し始めの語が抜けた。HD-093 と同じマイク（インテル スマート・サウンドのマイク配列）〔HD-100 実験・仮〕
- 貼り付け後の Enter（Auto Submit）は、既定でオフ（`default_auto_submit` が false、settings.rs 689行目）。送る場所は2か所：`paste_as_configured` の最後（本家の clipboard.rs 1006行目）と、`reliable_paste` の設定が有効なときの `paste_tx::try_reliable_paste`〔HD-041 ソース・確認済み〕
- Windows では、前面のウィンドウが管理者権限で動いているかを貼る前に調べ（`utils::foreground_window_is_elevated`）、そうなら「貼れなかった」と通知する（`PasteBlockedElevated`）。貼れるようにはならない〔HD-040 ソース・確認済み〕
- 録音を始めたときの前面のウィンドウを覚えておく仕組みはない（`GetForegroundWindow` は管理者権限の判定にだけ使っている）〔HD-049 ソース・確認済み〕。fork で足した（`speakbreezy/focus.rs`）
- 録音のオーバーレイは `focusable(false)`・`focused(false)` で作られ、前面のウィンドウにならない（`overlay.rs` 454行目）。前面のウィンドウを比べても、オーバーレイで誤判定しない〔HD-083 ソース・確認済み〕
- Windows の実機で、録音中（短押しで録音を続けている間）と、キーを離したあとの文字起こしの間のどちらでも、別のウィンドウをクリックすると貼られず、通知が出て、Ctrl+V で話した文が貼れた。メモ帳と Windows Terminal（Claude Code）では、ずれと誤判定せずに貼れ、貼ったあとはクリップボードが元の文字に戻った（2026-11-30、利用者）〔HD-084 実験・確認済み〕

## LLM 補正

- 試験的機能で、OpenAI 互換の API と Anthropic などを、プロバイダ・モデル・プロンプトの設定で選ぶ〔HD-043 ソース・仮〕
- 待ち時間の上限は、リトライを含めて 60 秒の決め打ち（actions.rs の `POST_PROCESS_TIMEOUT`、106行目）。設定では変えられない。失敗・空の応答・時間切れのときは、補正なしの文を貼って「補正に失敗」を通知する〔HD-052 ソース・確認済み〕
- 構造化出力（JSON スキーマ）に対応するプロバイダでは、プロンプトを system に、文字起こしを user に分けて送る。対応しなければ、プロンプトの `${output}` を文字起こしで置き換えて送る〔HD-053 ソース・確認済み〕
- 組み込みの Anthropic のプロバイダは、構造化出力に対応しない扱い（`settings.rs` の `supports_structured_output: false`）なので、プロンプトの `${output}` を文字起こしで置き換えた1つの文を user として送る（system は使わない）。送るのは `model`・`max_tokens`（4096）・`messages` だけで、`thinking` は送らない（`llm_client.rs` の `send_anthropic_message`。説明には「thinking は頼まない限りオフ」とあるが、Haiku 5.5 は送らないと考える処理が動く。AP-005）。返事は text のブロックだけをつなぎ、thinking などのブロックは捨てる。`stop_reason` が `max_tokens` なら失敗にする。`refusal` は見ていない。ヘッダーは `x-api-key`・`anthropic-version: 2023-06-01` と、`Referer`・`User-Agent`・`X-Title` に「Handy」〔HD-098 ソース・確認済み〕
- HTTP のクライアントは、つなぐまでの上限 10 秒（`connect_timeout`）だけで、1回の要求の上限はない。全体の上限は actions.rs の 60 秒（HD-052）。考える処理を切る項目（`disable_reasoning`）を付けるのは、プロバイダが `custom` と `openrouter` のときだけ（actions.rs 294行目）〔HD-099 ソース・確認済み〕
- 2026-12-08 に、SpeakBreezy の LLM 補正（怪しい語が残った回だけ送り、用語だけを直させる。04-decisions.md の 2026-12-07）を回帰テストで測った（ヒント語は自分用の語彙の 13 語：useAuth・Authorization・package.json・feature/login・Header.tsx・GitHub Actions・TypeScript・Tailwind CSS・Claude Code・CLAUDE.md・Docker Compose・PostgreSQL・Redis。標準の層は空。テストセット20文＝用語の文10・ふつうの文10）。`--llm`：用語の正解 23/26（大文字・小文字を区別しないと 25/26。LLM なしは 20/26）、送った 5・送らない 14・失敗 1（初回の時間切れ、spike AP-011）、送らない文の用語は 11/11、誤爆 0。直らなかったのは、T02 の「フォーマット」（U-24 のとおりカタカナのまま残した）と、T03 の develop ブランチの語。`--llm-always`（全部送る）：用語の正解 22/26、誤爆 3。ふつうの文を送ると直しすぎが出るので、怪しい語で送るかを決める作りが効いている〔HD-101 実験・確認済み〕
- 同じ日に開発版で話した例（メモ帳）。「Package.jsonのScriptsにLintを追加して」→「package.jsonのscriptsにLintを追加して」。「SourceのComponentsフォルダにあるHeader.tsxを開いて」→「srcのcomponentsフォルダにあるHeader.tsxを開いて」。「Develop Branchを最新にしてから、feature//loginを切ってください。」→「develop branchを最新にしてから、feature/loginを切ってください。」（「Lint」の大文字と「branch」の英語は残った）。「useAuthで取得したトークンをヘッダーに入れてください」は語彙で最初から正しく、送らなかった。「片付き」（型付きの聞き間違い）は漢字なので怪しい語にならず、送らなかった。待ち時間は spike AP-009〔HD-102 実験・確認済み〕
- 2026-12-09 に、返事の文を「組を元の文に当てた結果と（空白を除いて）一致しなければ捨てる」にして回帰テストを回すと、送った5回のうち T01・T03 の2回が捨てられ、用語の正解が 21/26 に下がった。LLM は直した組を全部は報告しないことがある（同じ文の前の回は一致していた）。貼る文を「用語の組だけを元の文に当てた文」に変えると、`--llm` は 22/26（大文字・小文字を区別しないと 25/26）・失敗 0・誤爆 2（T01 で Hook を hook に、T04 で「フォルダ」を消す組）、`--llm-always` は 23/26・誤爆 1（前の作りでは 3）で、ふつうの文10個を送っても変化は貼られなかった。待ち時間の中央値は 1.25〜1.33 秒〔HD-103 実験・確認済み〕
- 同じ日に、組を「元の文を1回なめて、語の途中（カタカナや英数字の続き）を避けて当てる」形にし、消すだけの組・かなをかなに替える組・返事の文にない `to` の組を捨てると、`--llm` は 23/26（大文字・小文字を区別しないと 25/26）・失敗 0・誤爆 1（T01 で Hook を hook に）で、T04 の「フォルダ」を消す組は貼られなくなった。`--llm-always` は 22/26・誤爆 1 で、ふつうの文10個を送っても変化は貼られなかった。T06 の「Any」は、`--llm` の回では小文字に直り、`--llm-always` の回では直らなかった（同じ文でも LLM の返事が揺れる）。待ち時間の中央値は 1.17〜1.35 秒〔HD-104 実験・確認済み〕

## そのほかの機能

- 貼る前に外部コマンドで文字列を書き換える仕組み（Transcription hook）：アプリのデータのフォルダの `hooks/transcription` というファイルに、標準入力で文を渡し、標準出力を貼る。待ち時間の上限は 30 秒（`transcription_hook.rs`）。コードの中で OS による分けはないが、拡張子のないファイルをそのまま実行する作りなので、Windows では動かないと考えられる〔HD-044 ソース・仮〕
- 録音のたびに WAV を保存する。保存しない設定はない。保存した WAV がないと、履歴にも残らない（actions.rs 861行目）。既定では新しい5件を残す（`history_limit` が 5、`recording_retention_period` が `PreserveLimit`）。`Never` は「消さない」の意味〔HD-054 ソース・確認済み〕
- fork では、設定「録音を保存する」がオフ（初期値）のとき WAV を書かずに文字だけを履歴に残す。実機で、オフのまま2回話すと履歴に2行残って WAV は増えず、行に再生と「文字起こしし直し」のボタンは出なかった。オンにして話すと WAV が1つでき、履歴の行から再生できた（2026-12-01、利用者）〔HD-086 実験・確認済み〕
- 無音検出は無音部分を取り除くだけで、自動停止はない〔HD-045 公式・仮〕
- Windows で Vulkan のオーバーレイが原因のクラッシュが報告されている（#2049、Handy 側で回避済み）〔HD-046 公式・仮〕
- リアルタイム対応（streaming）のモデルがあり、オーバーレイに途中経過を出せる（設定 `OverlayStyle::Live`）〔HD-047 ソース・確認済み〕
- オーバーレイの声の値（`mic-level`）は16帯の値で、録音の塊（VAD の1フレーム＝512 サンプル、16kHz で 32ms）ごとに計算し、`overlay.rs` が 33ms 以上の間隔に間引いて送る。このため本家では値が1つおきに落ち、約64ms ごとにしか届かない（fork では間引きを 25ms にした）。帯は 400〜4000Hz を2乗の間隔で分け、低い帯は FFT（512 点）の1〜2 bin しかないので、雑音の dB が1回ごとに大きく揺れる。開発機のマイクでは、帯の dB は部屋の音で -100〜-115、話し声で -60〜-90 で、ソースのコメントの値（部屋 -48、話し声 -32）よりずっと低い。録音を始めた直後の約0.3秒は全部の帯が完全な 0（-120dB 以下）で、高い帯ほど長い（2026-12-02、開発版のログで実測）。本家は帯ごとの dB を -68〜-30 の範囲で 0〜1 にし、1.3 倍して 0.7 乗し、1で頭打ちにする。ソースのコメントの実測（部屋の音 -48、話し声 -32）を当てると、部屋の音は約0.77、話し声は1になる（`visualizer.rs`・`sink.rs`）。オーバーレイの窓は通常のピルで 266×50、Live で 400×120、クリックを受ける（`set_ignore_cursor_events` を呼んでいない）。既定のオーバーレイの種類は Live で、ストリーミングできないモデルでは通常のピルになる〔HD-087 ソース・確認済み〕
- Windows の `set_ignore_cursor_events(true)` は、窓に `WS_EX_TRANSPARENT | WS_EX_LAYERED` を付ける（cjpais/tao の `window_state.rs`）。透明なオーバーレイの窓に付けても、ピルは描かれる（2026-12-02、開発版の画面で確かめた）。ピルが出ている間も、ピルの近くの下のアプリ（タスクバーなど）をクリックできた（2026-12-02、利用者）〔HD-088 ソース・確認済み〕
- Esc の取り消しのショートカットは、録音を止めた時点で外れる（`actions.rs` の `unregister_cancel_shortcut`）。本家で文字起こし中・補正中に取り消す手段は、ピルの × とトレイの Cancel〔HD-089 ソース・確認済み〕
- 起動中のアプリに、コマンドラインの引数（`--toggle-transcription`、`--cancel` など）で操作を送れる〔HD-055 ソース・確認済み〕

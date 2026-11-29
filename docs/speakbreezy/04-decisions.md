# 決まったこと・仮・未確認

## 決定

- Handy（MIT）を fork して作る。理由：段階が分かれていて差し込みやすい、ショートカットの仕組みが揃っている、一から作るとホットキー・録音・モデル管理・貼り付けなどの差のつかない土台だけで数週間かかる、本家は「1つのツールに1つの仕事」でコマンドモードは取り込まれにくい。Handy が自分の PC で安定して動かない場合だけ OpenWhispr を検討する
- 決まった処理は仕組み（CSV）で、LLM は補助。ローカル LLM は置かない
- モードは押すキーで決める（無変換＝テキスト、変換＝コマンド、Shift＋変換＝! 付き）。自動判定・言葉での指定に頼らない
- Enter は送らない。コマンドは必ず1行
- 録音は押している間だけを基本にし、短押しのトグルも使える
- 設定は CSV。MVP では編集画面を作らない
- LLM には API キーだけを使う（OAuth トークンは使わない）
- MVP は、テキストモード → 語彙の仕組み → コマンドモードの順に作る（一番よく使うのはテキストモード）
- 作るかどうかの判断は、作りきって使ってから行う（Phase 0 では判断しない）
- 作った人以外に触ってもらう予定は、今は無い（自分用）
- （U-15）fork での置き場所：本家の `AGENTS.md` は変えない。こちらの指示は `docs/speakbreezy/AGENTS.md` に置き、ルートの `CLAUDE.md` を「`@docs/speakbreezy/AGENTS.md`」と「`@AGENTS.md`」（本家の開発の決まり）の2行にする（spike HD-008）。こちらの docs も `docs/speakbreezy/` に置く。本家の更新で衝突しうるのは `CLAUDE.md` の1ファイルだけになる
- （U-16）テキストモードは「オンラインなら LLM 補正あり」の1つにまとめる。本家の2つの割り当て（`transcribe`・`transcribe_with_post_process`）は消さずに、キーを割り当てないでおく
- （U-17）WAV を保存せずに文字の履歴だけを残すように変える。回帰テスト用に録音を保存する設定を別に作る（標準はオフ）（spike HD-054）
- （U-18）handy-keys への無変換・変換の追加は、本家に PR を出さず fork 側で持つ（spike HD-007）
- 音声認識のモデルは Whisper Large v3 Turbo（Q8_0）にし、カスタム単語（ヒント語）を渡す。Fun-ASR Nano は英語の語をカタカナで書くことが多く、技術用語の多い文で劣った（spike HD-064・HD-065）
- （U-23）Phase 1 の合格ライン：テストセット（`tests/audio/int/`）の用語の正解が 18/26 以上（大文字・小文字を区別しない数。Phase 0 の Whisper＋カスタム単語と同じかそれ以上）、かつキーを離してから貼られるまで 2.5 秒以内（spike HD-064・HD-070）。Phase 2 は「Phase 1 の終わりより上がった」のまま
- （U-20）無変換・変換は IME の切り替えに使っていないので、キーの初期値（無変換＝テキスト、変換＝コマンド）は変えない

## 仮（途中で見直してよい）

- アプリ名：SpeakBreezy。公開前に GitHub・crates.io・npm・商標で重複がないか確かめて確定する。単独の「Breezy」は開発者向けのツールなどと重なるため不可。短くしたい場合の候補は Spreezy。名前は変わりうるので、コードや設定に名前を書く場所は1か所にまとめる
- LLM 補正：Anthropic API の軽量モデル。オンライン時は標準でオン、設定で切れる。タイムアウトは3秒
- 長押しと短押しの境目：300 ミリ秒
- 標準リストの中身：テストセットでよく誤認識される語から作る

## 未確認

### 仕様の穴（設計メモ v3 を docs に振り分けたときに見つけたもの）

- U-01：`confirm=never` のマクロに値が決まらないプレースホルダ（`{branch}` など）があると、順位4で空欄のまま貼られる。案：「値が決まらないプレースホルダがあれば必ず確認（編集）」を順位2の次に入れる
- U-02：MVP（LLM の組み立てを作らない間）は、オンラインでも一致しなければ「一致なし」と表示する、でよいか
- U-03：確認ウィンドウを開いたまま話し直すと、「録音開始時のウィンドウ」が確認ウィンドウになる。案：話し直しでは、貼り先を元のターミナルのまま変えない
- U-04：PowerShell 向けのエスケープで、全角のシングルクォート（spike PF-022）をどう扱うか。案：`''` と同じように二重にするか、半角の `'` に置き換えてから処理する
- U-05：照合は正規化後の文字列で行い、値は正規化前の文字列から切り出す。位置の対応の取り方
- U-06：cmd.exe を対象外にするか、警告を出すか
- U-07：Windows のクリップボードの履歴（Win+V）に、貼った文字が残る（spike PF-013）。気にするか、残さない方法を探すか
- U-25：モデルの置き場所（`%USERPROFILE%\.cache\huggingface\hub`、`model.rs` の `Cache::from_env()`）を Handy と共有している。識別子を変えても分かれず、このアプリでモデルを消すと Handy が使っている同じファイルも消える。案：このアプリのモデルを `%APPDATA%\<識別子>\models\` に置くか、消す操作だけ止める
- U-27：Auto Submit を止めても、改行の入った文字で実質 Enter が押される経路が残る。貼り付けの方法が Direct のとき、enigo 0.6.1 の `text()` は `\n` を Return キーとして押す（Linux の xdotool・wtype なども同じ）。改行は LLM の後処理の出力、transcription_hook の出力（Windows では末尾に `\r` が残りうる）、背景の文字起こしの段落の区切り（`\n\n`）から入る。Phase 1 の「ターミナル向けの改行の置き換え」で扱う
- U-26：本家の更新を取り込んで版が上がると、What's New の画面に本家のリリースノート（`src/content/release-notes/`、Handy の名前と画像）が出る。初めて取り込む前に、無効にするか自分のノートに替える

### 自分で決めるもの

使う直前のフェーズで決める。

- U-08：文字起こしの履歴の保存期間（Phase 1）
- U-21：シェルの初期値（02-architecture.md の「対象シェル」でよいか）と、エージェント内のシェル（Phase 3）
- U-22：LLM 補正に任せる範囲（句読点と表記だけか、言い直しの整理までか）（Phase 2）
- U-24：標準リストで英語表記にそろえる語と、カタカナのままにする語の好み（Phase 2）

### 実装の中で詰めるもの

- U-10：fork 内のディレクトリの構成、自作部分のモジュールの分け方（差し込む場所は spike HD-006）
- U-11：置換の誤爆を防ぐルールの詳細
- U-12：フォーカス移動の検知と、前面への切り替えを確実にする方法
- U-13：handy-keys に無変換・変換を足す方法。fork 側で持つことは決定（U-18）。見込み：handy-keys 0.3.5 のソースを fork の `src-tauri/vendor/handy-keys/` に置き、`Cargo.toml` の `[patch.crates-io]` で差し替える。変える場所は3つ：`Key` に `Convert`・`NonConvert` を足す（表示名と、名前の解析「convert／henkan／変換」「nonconvert／muhenkan／無変換」）、Windows の `vk_to_key` に 0x1C・0x1D を足す、キーの一覧（key.rs 590行目付近）に足す。ショートカットとしての登録と握りつぶしは既存の仕組みで動く見込み（spike HD-032・HD-037・HD-038）。難しい場合の代わり：F13〜F24、右 Alt、右 Ctrl（どれも今の handy-keys で使える。HD-031）。IME に届かないかは実験で確かめる（HD-039）。→ 2026-11-29 に見込みどおり足した。残りは、実機で長押し・短押しが効き、IME に届かないかの確かめ（HD-039）
- U-14：CUDA 対応ビルド、配布と自動アップデートの方法（候補）。CUDA は transcribe-cpp の `cuda` フラグで作れる見込み（spike HD-057）- カスタム単語とヒント語の関係は spike HD-020・HD-023、内蔵 GPU の判定は spike PF-012

## 判断の記録

新しいものを下に追記する。形式：`日付｜判断｜理由`。Phase 0 までの記録のうち取り込み済み・古くなったものは `docs/speakbreezy/archive/decisions-phase0.md` に移した。

- 2026-11-28｜テストセットの録音は `tests/audio/` に置き、git の管理外にする。正解文は `tests/expected.csv` でリポジトリに入れる｜自分の声をリポジトリに入れないため（AGENTS.md の「守ること」）
- 2026-11-29｜用語の正解数は、用語の文字列がそのまま出たかで数え、大文字・小文字を区別する数としない数を並べる｜回帰テスト（Phase 2）でも同じ数え方を使えるようにするため
- 2026-11-29｜fork は `t-ikehara/speakbreezy` という名前で作り、docs だけのリポジトリの履歴は持ち込まずにファイルをコピーした（古いリポジトリはローカルに残す）｜フォルダ名・仮のアプリ名とそろえるため。fork の履歴に docs のコミットを混ぜないため
- 2026-11-29｜テストセットは fork でも `tests/expected.csv`・`tests/audio/` に置く（Handy の `tests/` には `app.spec.ts` しかない）。ルートの `.gitignore` に `.env`・`tests/audio/`・`mocks/reference/` を足した｜docs のパスを変えずに済み、本家の更新で衝突しにくいため
- 2026-11-29｜`docs/speakbreezy/` を `.prettierignore` に足した｜`bun run format` が日本語の docs を書き換えないようにするため
- 2026-11-29｜開発環境：winget で Visual Studio Build Tools 2022（C++）・Rust（rustup）・Bun・CMake・Vulkan SDK を入れた。ルートの `.cargo/config.toml` に `CL = "/utf-8"` を足し（spike PF-014）、`rust-toolchain.toml` で Rust を 1.99 に固定した（spike PF-015）｜日本語の Windows で transcribe-cpp の C++ が通らないため。Rust 1.100 では本家が固定している tauri-build 2.6.3 が resources を誤った場所にコピーし、依存を上げるより変更が小さいため。本家が tauri-build 2.8.0 以上にしたら `rust-toolchain.toml` を消す
- 2026-11-29｜アプリ名を書く場所は `src-tauri/tauri.conf.json` の `productName` の1か所にした。Rust は `package_info().name`、画面は `src/speakbreezy/brand.ts` が同じ値を読む。翻訳ファイルの「Handy」は書き換えず、翻訳を読み込むときに置き換える（`src/speakbreezy/i18nBrand.ts`。表示のときに置き換えると、文に差し込むパスやエラーの詳細まで変わるため）｜29言語の翻訳を書き換えると、本家の更新を取り込むたびに衝突するため
- 2026-11-29｜インストールされる exe の名前を `speakbreezy.exe` にした（`tauri.conf.json` の `mainBinaryName`）。表示名ではなく、フォルダ名と同じプロジェクトの呼び名として扱い、アプリ名が変わっても変えなくてよい｜Cargo のパッケージ名 `handy` のままだと `handy.exe` が入り、インストーラの「動いているか」の確かめが本物の Handy を止めるおそれがあるため。Cargo のパッケージ名を変えるより本家との差が小さいため。Nix のパッケージ（`flake.nix` の `mainProgram`、`nix/hm-module.nix` の `ExecStart`）と本家の CI のパッケージの確かめ（`.github/workflows/build.yml`）は `handy` を前提にしているので動かなくなるが、この fork では使わないので直さない
- 2026-11-29｜識別子を `com.speakbreezy.desktop` にした。アプリ名が変わっても識別子は変えない｜識別子が Handy と同じだと、Handy の設定フォルダ（`%APPDATA%\com.pais.handy`）に書き込むため（「守ること」）。識別子を変えると設定フォルダが移るため
- 2026-11-29｜自動アップデートを止めた（`src-tauri/src/speakbreezy/mod.rs` の `SELF_UPDATE_ENABLED`）。更新の取得先・本家の署名コマンド・更新用の成果物の作成を設定から外した｜本家の更新の取得先のままだと Handy に置き換わるため。本家の署名の鍵がないと `tauri build` が通らないため
- 2026-11-29｜自作のコードは `src/speakbreezy/`・`src-tauri/src/speakbreezy/`・`scripts/speakbreezy/` に置く（U-10 の一部）。本家のファイルは、自作のモジュールを呼ぶ数行だけ変える｜本家の更新とぶつかる場所を少なくするため
- 2026-11-29｜ロゴは「風の線の入った吹き出し」（青）。元の SVG は `src-tauri/icons/source/`、画面の部品は `src/speakbreezy/BrandMark.tsx`。アイコンは `scripts/speakbreezy/generate-icons.ts` で作り、トレイの画像は本家と同じファイル名で上書きする。ブランドの色（`theme.css` の `logo-primary`）もピンクから青にした｜`tray.rs` を変えずに済むため。本家のブランドの色を残さないため
- 2026-11-29｜「情報」の画面から本家への寄付のボタンを外し、ソースコードのリンクをこの fork にした｜本家への寄付をこのアプリの名前で案内しないため
- 2026-11-29｜デバッグの画面（Ctrl+Shift+D）の「Handy Keys」と、アップデートを止めた理由の説明の `HANDY_DISABLE_UPDATER`、`index.html` の `<title>handy</title>`、Linux の Colored テーマの録音中・文字起こし中のトレイの画像（ピンク）は残した｜ライブラリ名・環境変数名で、ふだんの画面には出ないため。title はウィンドウのタイトルに使われないため
- 2026-11-29｜Auto Submit は `src-tauri/src/speakbreezy/mod.rs` の `AUTO_SUBMIT_ENABLED`（false）で止める。Enter を押す唯一の関数 `send_return_key` の入口、送るかの判定（`clipboard.rs` の2か所）、設定を変えるコマンド（有効にする要求を拒む）の3段で止め、詳細設定の画面から項目を外した。保存された設定の値はそのまま残す｜どの経路（通常の貼り付け、Windows・macOS の確実な貼り付け）でも Enter が出ないようにするため。設定ファイルを書き換えずに済み、本家のファイルの変更が数行で済むため。テストは切り出した関数の中の止めを確かめるので、本家を取り込むときの衝突の解消では、`change_auto_submit_setting`・`reliable_paste_auto_submit` の呼び出し・`send_return_key` の3か所が本家の形に戻っていないかを目で確かめる
- 2026-11-29｜handy-keys 0.3.5 を `src-tauri/vendor/handy-keys/` に置き、`[patch.crates-io]` で差し替えた。足したのは `Key::NonConvert`・`Key::Convert`（表示名・名前の解析・Windows の VK 0x1D・0x1C）だけ。最初のコミットで crates.io のものをそのまま置き、変更を差分で見えるようにした。`.prettierignore` に `src-tauri/vendor` を足した｜U-13・U-18 のとおり。本家の handy-keys が上がったら、差分を当て直す
- 2026-11-29｜Windows の録音のショートカットの既定を `nonconvert`（無変換）にした（`speakbreezy::DEFAULT_TRANSCRIBE_SHORTCUT`）。長押しで録音・短押しでトグルは、本家の「自動」（`HoldOrToggle`、境目 300 ミリ秒）のまま。画面の表示名は「無変換」「変換」（`keyboard.ts`）｜無変換をテキストモードのキーにする決定（U-20）のため。キーの受け取りを Tauri の実装に切り替えると無変換は使えず、既定に戻しても登録できないので、そのときは別のキーを割り当てる。「既定に戻す」は設定ファイルに保存された既定に戻す作りなので（spike HD-078）、設定を読み込むときに移行する（`speakbreezy::migrate_transcribe_shortcut`）：既定が本家の `ctrl+space` なら既定を `nonconvert` にし、今のキーも `ctrl+space` のまま（自分で変えていない）で、キーの受け取りが handy-keys なら `nonconvert` にする。自分で選んだキーと、Tauri の実装で使っているキーは残す
- 2026-11-29｜LLM へ送るヘッダー（`llm_client.rs` の `X-Title: Handy` など）は、Phase 2 の LLM 補正のタスクで直す｜LLM はまだ使わず、外への通信の変更はそのタスクでまとめて確認するため
- 2026-11-29｜Phase 1 に「音声を保存せず、文字の履歴だけを残す」（U-17）のタスクを足した。「画面全体の見た目」を候補から外し、録音オーバーレイのモックのタスクと合わせて「画面の見た目を考え直す」にした｜U-17 は決定済みなのにどのタスクにもなく、「守ること」（音声は標準では保存しない）に関わるため。見た目はオーバーレイと一緒に考えるほうがよいと利用者が判断したため
- 2026-11-29｜標準のモデル（Whisper Large v3 Turbo）は `src-tauri/src/speakbreezy/mod.rs` の `DEFAULT_MODEL` と `src/speakbreezy/models.ts` の `DEFAULT_MODEL_ID` に置いた。オンボーディングとモデルの画面の「おすすめ」をこのモデルにし、パッケージの「速い」のおすすめは残し、「最良」「高精度」のおすすめ（日本語では Fun-ASR Nano）は外した。モデルが選ばれていないときの自動選択でも先頭になるよう、並び順でこのモデルを本家の順位より前にした。既に別のモデルを選んでいる設定は変えない｜パッケージのおすすめは一般の日本語の誤り率で選ぶが、Phase 0 では技術用語の多い文で Turbo が上だったため（spike HD-064）。本家の `HANDY_RANKING` を書き換えると本家の更新とぶつかるため
- 2026-11-29｜オンボーディングの始めに選ぶモデルは、設定で選んでいたモデルがディスクにあればそれ、なければ標準のモデル（ディスクになければダウンロードしてもらう）にした。本家は、ディスクにあるほかのモデルから始める｜モデルの置き場所を Handy と共有している（U-25）ので、Handy で落とした別のモデルが初回起動で使われてしまうため

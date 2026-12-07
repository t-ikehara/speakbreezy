# API の価格・規約・クレジット

調べた環境：設計メモ v3 の時点（2026-11-28）。価格・規約は変わりやすいので、使う前に確かめ直す。

## Anthropic

- Max プラン（月100ドル）には月100ドル分、Ultra プラン（月200ドル）には月200ドル分の API クレジットが付く。Claude Code には使えず、繰り越しもない。使い切っても課金はされず、リクエストが止まるだけ。加入から7日以降に Console の組織とひも付けて申請する（[公式](https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers)）〔AP-001 公式・仮〕
- サブスクの OAuth トークンを自作アプリで使うのは規約違反〔AP-002 公式・仮〕
- Haiku 5.5 の価格は、100万トークンあたり入力 0.10 ドル・出力 0.50 ドル〔AP-003 公式・仮〕
- Haiku 5.5 のモデル名は `claude-haiku-5-5`（日付の付かない固定の名前）。プロンプトが 10万トークンを超えると 0.50 ドル・2.50 ドルになる。キャッシュの読み出しは入力の 0.1 倍、5分のキャッシュの書き込みは 1.25 倍（Claude API のスキル、2026-11-03 時点の資料）〔AP-004 公式・仮〕
- Haiku 5.5 は、`thinking` を送らないと考える処理（adaptive）が動き、返事の先頭に `thinking` のブロックが来ることがある（中身は既定で空）。考える処理も `max_tokens` に数えられる。切るには `thinking: {"type": "disabled"}` を送る。effort が `low`・`medium`・`high` なら受け付け、`xhigh`・`max` では 400。effort の既定は `medium`。資料は「切るより effort を下げる」を勧めるが、切ることはできる（同上）〔AP-005 公式・仮〕
- Haiku 5.5 は、`temperature`・`top_p`・`top_k` に既定と違う値を送ると 400（API の版 `2023-06-01` では `temperature` は 1 だけ）。最後を assistant にする先出し（prefill）も 400。返事の形をそろえるのは、構造化出力（`output_config.format`）か指示で行う（同上）〔AP-006 公式・仮〕
- キャッシュは前から一致した部分だけが効き、Haiku 5.5 で効く最小の長さは 512 トークン（資料に「使う前に公式の文書で確かめる」とある）。短いと印を付けても効かず、エラーも出ない（`cache_creation_input_tokens` が 0）。保持の時間は既定5分。効いたかは返事の `usage.cache_read_input_tokens` で見る。考える処理と effort を変えると、メッセージのキャッシュが無効になる（同上）〔AP-007 公式・仮〕
- Haiku 5.5 は、安全の分類器が断ることがあり（HTTP 200 で `stop_reason: "refusal"`）、サーバー側の代わりのモデル（fallbacks）はない。`content` を読む前に `stop_reason` を見る（同上）〔AP-008 公式・仮〕

参考の試算（事実ではない）：1回あたり入力500・出力100トークン、1日100回なら、AP-003 の価格で月0.3ドル前後。

## そのほか

- Groq の音声認識は、1回あたり最低10秒分が課金される〔AP-010 公式・仮〕
- Superwhisper は年 84.99 ドル、買い切り 249.99 ドル〔AP-020 公式・仮〕
- Spokenly の Windows 版（1.4.0 で追加）にスマホからの音声入力機能（Mobile Dictation）がある。無料版は1回限りの試用枠で、使い放題には Local+（39ドルの買い切り）か Pro が必要〔AP-021 公式・仮〕

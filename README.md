# hkbus-tui

香港巴士到站預報，喺終端睇。支援九巴（KMB）、龍運（LWB）同城巴（CTB）。
Hong Kong bus next-arrival board in your terminal — KMB, LWB and CTB.

```
$ hkbus 1A 12
1A  中秀茂坪 → 尖沙咀碼頭
牛頭角下邨 · KMB
────────────────────────────────
   12 分  23:58
         最後班次
更新於 23:45 · KMB
```

## 快速開始 / Quick start

```sh
cargo install --git https://github.com/yyorkchan/hkbus-tui      # 由原始碼安裝
# 或者由 GitHub Releases 下載 hkbus-aarch64-apple-darwin.tar.gz
```

由本機 clone 開發時，`cargo build` **唔會**將 `hkbus` 放上 `PATH`（只會留在
`target/debug/`）。要喺終端直接打 `hkbus`：

```sh
cargo install --path . --locked     # 安裝到 ~/.cargo/bin（需 ~/.cargo/bin 在 PATH）
cargo run -- 1A 12                  # 或者唔安裝，直接跑
```

```sh
hkbus 1A              # 用已記住嘅站；未記住就列出 1A 全部站
hkbus 1A 12           # 第 12 個站
hkbus 1A 黃大仙       # 用站名（中英文都可以）
hkbus watch 1A        # 每 30 秒更新，Ctrl-C 離開
hkbus stops 1A        # 列出所有站同編號
hkbus routes 黃大仙   # 搵路線
hkbus pin add 1A 12 --dir outbound   # 記住呢個站
hkbus pin ls
hkbus pin rm 1A
```

Global flags (before or after the subcommand): `--json` `--limit N` `--en`.
`watch` has its own `--every 30s|2m`.

`hkbus routes` prints at most 40 matches and says how many it hid. `--limit` applies
to board rows, not to the stop or route lists.

## Exit codes

| code | meaning                                                |
| ---: | ------------------------------------------------------ |
|    0 | 成功 / success                                         |
|    1 | 用法錯誤或本機檔案錯誤 / bad usage or local file error |
|    2 | 網絡或 API 失敗 / network or API failure               |
|    3 | 搵唔到路線或站 / unknown route or stop                 |

Board goes to stdout, human errors to stderr, so `hkbus 1A > board.txt` stays clean.

## Data & attribution

到站預報來自 [data.gov.hk](https://data.gov.hk)：九巴／龍運 `data.etabus.gov.hk`，城巴
`rt.data.gov.hk`。路線同車站資料同樣來自呢兩個 API。

Arrival predictions come straight from the operators' open-data APIs. Stop-name and
route-shape conventions were learned from [hkbus/hk-bus-crawling](https://github.com/hkbus/hk-bus-crawling)
and [hkbus/hk-bus-eta](https://github.com/hkbus/hk-bus-eta) (GPL-3.0). No code from
either is used here; this project is MIT-licensed. An earlier `hkbus-cli` (npm, 2022,
repository since deleted) is credited as prior art.

## Honesty rules

- **預報唔會 cache。** An arrival time is never cached, replayed, or inferred — a stale
  ETA is a wrong answer. Only reference data (routes, stop names) is cached, for 7–30
  days, under `$XDG_CACHE_HOME/hkbus` (or `~/.cache/hkbus`).
- **冇預報就話冇預報。** When an operator publishes nothing we say 「沒有預報」 and print
  the fetch time. We never guess "last bus departed".
- **LWB 顯示為 KMB.** 龍運同九巴共用同一個 API 同站點編號空間，所以龍運路線
  （例如 E33）嘅預報會標示為 KMB。呢個係顯示問題，唔影響數據。
- **唔會估你位置。** No geolocation: the stop is the one you pinned. See
  [docs/adr/0003](./docs/adr/0003-no-geolocation-and-eta-is-never-cached.md).

## Config

One human-editable file at `$XDG_CONFIG_HOME/hkbus/config.json` (or
`~/.config/hkbus/config.json`). Override with `HKBUS_CONFIG`, `HKBUS_CONFIG_DIR`,
`HKBUS_CACHE_DIR`.

## Contributing

[GLOSSARY.md](./GLOSSARY.md) defines Route / Direction / Service type / Stop / Seq / ETA
— read it before naming anything. [docs/adr](./docs/adr) records the decisions that are
expensive to reverse. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
and `cargo test` must pass; behaviour changes start with a failing test.

## Licence

MIT. See [LICENSE](./LICENSE).

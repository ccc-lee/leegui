# leegui：Lee 的桌面 GUI

[English](README.md) | [繁體中文](README.tw.md)

用 [Lee](https://github.com/ccc-lee/lee) 開原生桌面視窗。視窗外殼是 Rust／[Tauri](https://tauri.app/)，使用作業系統內建的
WebView（macOS 上是 WebKit）；頁面內容與所有應用邏輯都由 Lee 負責。設計仿照 leanai 的 `util/gui` 模組（Lean 版）。

## 快速開始

macOS，需要 Command Line Tools、Rust 與 `lee`（1.4.14 以上；已用 1.4.16、2.0.0、2.1.0 與 2.15.0 測試）：

```bash
sh native/build.sh                # 只需一次：Rust（Tauri）靜態函式庫與 dylib
lee run examples/Hello.lee        # 在 VM 上執行
```

或建成原生程式：

```bash
lee build -o build/Hello examples/Hello.lee && ./build/Hello
```

`lee build` 與 `lee run` 會自己從 `lee.toml` 的 `[ffi]` 區段找到原生函式庫；依賴 leegui 的專案也一樣（`lee add leegui --path …`
之後直接 `lee build`）。

視窗裡有一個計數器（−1、+1、reset：每次點擊都由 Lee 計算），以及由 Lee 透過 `GUI.eval` 寫進頁面的問候。關閉視窗後，程式印出最後的計數並結束。

## 範例

在 repository 根目錄以 `lee run examples/NAME.lee` 執行任一個，或以 `lee build -o build/NAME examples/NAME.lee` 建置。範例集參考
[Tauri 的範例](https://github.com/tauri-apps/tauri/tree/dev/examples)，挑單一視窗做得到的。

| 範例 | 示範 | 對應的 Tauri 範例 |
|---|---|---|
| `Hello` | 計數器與問候：`leeCall`、`GUI.eval`、視窗關閉後繼續執行 | helloworld、run-return |
| `Progress` | 背景工作：分段計算質數、進度條與取消，頁面始終可操作 | streaming |
| `Todo` | 狀態放在 Lee、JSON 協定（`runJson`、`leeJson`、`jsonError`） | state、commands |
| `Assets` | 由資源目錄裡的檔案（HTML、CSS、JS、SVG）組成的頁面；Lee 讀取的資源檔 | resources |
| `Clock` | Lee 以計時器推送更新（`runWith` 回傳 `some ms`）：UTC 時鐘與碼表 | 後端事件 |
| `Notes` | 筆記編輯器：Lee 讀寫、列出、刪除檔案，並檢查每個收到的檔名 | 檔案系統（fs plugin） |
| `Window` | 視窗控制：`GUI.setTitle`、`GUI.setSize`、`GUI.close` | api（視窗） |
| `Splash` | 啟動畫面：Lee 分段建好表格後換成真正的頁面 | splashscreen |

## 測試

```bash
sh tests/examples.sh            # 所有範例的原生程式，由 tests/ui/NAME.js 操作
sh tests/examples.sh --vm       # 同上，在 VM 上（lee run）
sh tests/examples.sh Todo Notes # 只跑其中幾個
```

每個範例建置（或以 `lee run`）後以 `LEEGUI_TEST_JS` 設為 `tests/ui/NAME.js` 啟動。原生層在頁面載入後執行這段腳本；腳本像使用者一樣點擊、
輸入，最後呼叫 `leeguiTestDone(text)`，印出 `test: text` 並關閉視窗。印出的行與 `tests/ui/NAME.expect` 相同就通過。
需要桌面環境（視窗會真的開啟）。

## API

```lean
import GUI

def main : IO Unit := do
  let counter ← IO.mkRef (0 : Nat)
  GUI.run { title := "我的視窗", html := "<html>…</html>" } fun cmd arg => do
    match cmd with
    | "inc" =>
      counter.modify (· + 1)
      return toString (← counter.get)
    | "greet" =>
      GUI.eval s!"document.getElementById('msg').textContent = {GUI.jsString ("你好，" ++ arg)}"
      return "ok"
    | _ => return "unknown"
```

| 名稱 | 說明 |
|---|---|
| `GUI.run window handler` | 開啟視窗，以 `handler cmd arg : IO String` 回答頁面送來的每個命令，視窗關閉後回傳。每個程式一個視窗 |
| `GUI.runWith window handler step` | 同 `run`，另有 `step : IO GUI.Wait` 在命令之間工作：視窗開啟後、每個命令之後、以及它要求的等待時間到時被呼叫（`none`：等到下一個命令；`some ms`；`some 0`：立刻） |
| `GUI.runJson window handler` | JSON 版的 `run`：`handler cmd arg : IO Json`，頁面用 `leeJson(cmd, arg)` |
| `GUI.runJsonWith window handler step` | JSON 版的 `runWith` |
| `GUI.runView window handler onView step` | 有網頁 view 的 `runWith`：view 裡發生的事交給 `onView kind text` |
| `GUI.viewPlace x y w h`、`GUI.viewOpen url` | 在視窗的一部分用獨立的 view 開一個網址（http、https、file）。裡面的網頁有完整的網頁功能，但沒有 `leeCall`，也沒有 Tauri 的 IPC |
| `GUI.viewEval js`、`GUI.viewUrl` | 在 view 的網頁裡執行 JavaScript；那個網頁的網址 |
| `GUI.viewBack`、`GUI.viewForward`、`GUI.viewReload`、`GUI.viewClose` | view 自己的歷史（`false`：沒有可去的）、關掉 view |
| `GUI.jsonError msg` | `{"error": msg}` |
| `GUI.Window` | `title`、`html`（完整的 HTML 文件）、`assets`（與頁面一起提供的目錄，`""` 表示沒有） |
| `GUI.eval js` | 在頁面裡執行 JavaScript |
| `GUI.close` | 關閉視窗（`run` 隨後回傳） |
| `GUI.setTitle s`、`GUI.setSize w h` | 視窗標題、內部大小（邏輯像素） |
| `GUI.jsString s` | 把 `s` 變成 JavaScript 字串常值（跳脫引號、反斜線、換行與 `<`） |
| `GUI.leeCallScript` | 頁面端的 `leeCall(cmd, arg)`；放進 `<script>` |
| `GUI.leeJsonScript` | `leeJson(cmd, arg)`（含 `leeCall`） |
| `GUI.parseMessage msg` | 協定：`"cmd\targ"` → `(cmd, arg)` |
| `GUI.Native.*` | C 函數（`openWindow`、`next`、`poll`、`reply`、`evalJs`、`setTitle`、`setSize`、`close`） |

頁面裡：

```javascript
document.getElementById('inc').onclick = async () => {
  document.getElementById('count').textContent = await leeCall('inc');
};
```

## 背景工作

Lee 沒有可以交付工作的作業系統執行緒，所以長時間的工作在 Lee 的執行緒上**分段**執行（見 `examples/Progress.lee`）：

```lean
let step : IO GUI.Wait := do
  match ← job.get with
  | none => return none                      -- 閒置：等下一個命令
  | some j =>
    let j' := work j                         -- 一段，幾毫秒
    GUI.eval s!"setProgress({percent j'})"   -- 把進度推給頁面
    job.set (if finished j' then none else some j')
    return if finished j' then none else some 0   -- some 0：立刻再呼叫我
GUI.runWith window handler step
```

兩段之間 `runWith` 會回答等待中的命令，所以「取消」按鈕有效；頁面也從不阻塞：WebView 有自己的執行緒。計時器就是回傳
`some ms` 的 step（`examples/Clock.lee`）。

## 運作方式

- `native/` 是 Rust crate `leegui_native`，編成靜態函式庫，提供 C 函數 `leegui_open`、`leegui_next`、`leegui_poll`、
  `leegui_reply`、`leegui_eval`、`leegui_set_title`、`leegui_set_size`、`leegui_close` 與 Lee 的主執行緒掛鉤 `lee_platform_main`；也編成 dylib 給 `lee run` 用。`src/GUI.lee` 以 `@[extern_c]` 宣告它們（字串雙向傳遞）。
- **執行緒。** macOS 的視窗事件迴圈必須在行程的主執行緒。Lee（1.4.14 起）在主執行緒呼叫函式庫的
  `lee_platform_main(argc, argv, run_lee)`，原生程式與 VM 都一樣：leegui 的版本在另一條執行緒執行 Lee 程式（`run_lee`），
  主執行緒留給 Tauri，等到 Lee 呼叫 `GUI.run` 才開視窗。Lee 的 `main` 回傳時事件迴圈結束，行程正常結束。
- **不需要回呼。** Lee 主動拉取事件：`GUI.run` 反覆呼叫 `leegui_next`（`runWith` 用有時限的 `leegui_poll`），它阻塞到 JavaScript 送來命令（`leeCall` →
  Tauri 命令 `lee_call`）或視窗關閉；`leegui_reply` 以 handler 的字串完成 `leeCall` 的 promise。handler 與它的狀態都是
  `main` 裡普通的 Lee 值。
- 頁面以 `leegui://localhost/` 提供；其他路徑是資源目錄裡的檔案（不接受 `..` 與絕對路徑）。

leegui 對 Lee 的需求與處理情形（主執行緒掛鉤、`lee run` 支援、`lee.toml` 的 `[ffi]` 已在 1.4.14 完成）列在
[doc/lee-requests.md](doc/lee-requests.md)。

## 目錄

```
src/GUI.lee              Lee API：Window、run、runWith、runJson、eval、setTitle、setSize、close、輔助函數、Native
examples/                Hello、Progress、Todo、Assets（+ assets/）、Clock、Notes、Window、Splash
tests/examples.sh        以 tests/ui/NAME.js 執行每個範例，比對 tests/ui/NAME.expect
lee.toml                 套件，以及 [ffi]：lee build／lee run 用的原生函式庫
native/
  Cargo.toml, build.rs   Rust crate `leegui_native`（staticlib）
  tauri.conf.json        Tauri 設定（withGlobalTauri）
  src/lib.rs             視窗、leegui:// scheme、JS → Lee 命令佇列、C ABI、lee_platform_main、測試掛鉤
  build.sh               建置靜態函式庫、dylib 與 target/release/link-flags.txt
  dist/, icons/          Tauri 的前端目錄與圖示
doc/lee-requests.md      對 Lee 的需求
```

## 限制

- 目前只支援 macOS（Linux 需要 WebKitGTK 與它自己的 `[ffi]` 函式庫）。
- 每個程式一個視窗；尚無原生選單、檔案對話框與通知。
- handler 與 step 在 Lee 的執行緒上逐一執行：長時間的工作必須分段（見「背景工作」），否則會延遲下一個命令（頁面本身仍可回應）。
- JavaScript 可以送任何命令字串：handler 必須檢查輸入。CSP 為 `null`；只提供本機的 `leegui://` 內容。
- `icons/icon.png` 只是佔位圖示。

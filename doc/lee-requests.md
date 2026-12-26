# 對 Lee 的需求

leegui 開發中遇到、需要 Lee（語言、編譯器、執行時期、標準函式庫、工具鏈）提供或修正的事項。leegui 不修改 Lee 的
repository，先以 workaround 處理，Lee 改好後再移除。

| # | 需求 | 目前的 workaround | 狀態 |
|---|---|---|---|
| 1 | 讓程式的 `main` 能在行程的主執行緒上執行。macOS 的視窗事件迴圈（AppKit／Tauri）只能在主執行緒跑，但原生執行時期的 `lee_main`（`runtime/lee.c`）用 `pthread_create` 開一條 1 GiB stack 的執行緒跑 `main`，主執行緒只做 `pthread_join`。希望有一個掛鉤，例如：執行時期若找到 weak 符號 `lee_platform_main(int argc, char **argv, void (*run_lee)(void))` 就交給它（它自己決定在哪條執行緒呼叫 `run_lee`、主執行緒做什麼），或 `lee build --main-thread`／`lee.toml` 的選項讓 `main` 直接在主執行緒跑（stack 用系統的 8 MB） | 不再需要：`native/src/lib.rs` 定義 `lee_platform_main`，在另一條執行緒呼叫 `run_lee`，主執行緒跑 Tauri；`main` 結束時事件迴圈結束、hook 回傳（`codegen-units = 1` 並以 `-Wl,-u,_lee_platform_main` 確保連入）。`-Wl,-e,_leegui_entry` 已拿掉 | 已解決（Lee 1.4.14；leegui 0.3.0 改用） |
| 2 | `lee run`（VM）同樣在另開的執行緒（256 MiB stack）跑 `main`，且 `--ffi` 的共享函式庫在那條執行緒上載入，GUI 因此不能用 `lee run` 開視窗。希望 VM 也有 #1 的選項（例如 `lee run --main-thread`：主執行緒跑 VM，或把主執行緒交給 FFI 函式庫的某個入口） | 不再需要：crate 也編成 dylib，由 `[ffi] run` 載入；`lee run examples/X.lee` 能開視窗，`sh tests/examples.sh --vm` 八個範例都通過 | 已解決（Lee 1.4.14；leegui 0.3.0 改用） |
| 3 | `lee.toml` 能列出 `--ffi` 的連結參數（靜態函式庫、`-framework`、`-Wl,…`），讓 `lee build`／`lee run`／`lee test` 在專案裡不必每次手寫。例如 `[ffi]` 區段的 `build = ["native/target/release/libleegui_native.a", "-framework", "WebKit"]`，最好能讓依賴這個套件的專案也自動帶上（`lee add leegui` 之後直接 `lee build`） | 不再需要：`lee.toml` 的 `[ffi]` 列出靜態函式庫、frameworks 與 dylib；`scripts/build.sh` 已刪除，直接 `lee build`／`lee run` | 已解決（Lee 1.4.14；leegui 0.3.0 改用） |
| 4 | （非必要）`@[export_c]` 的參數與結果能是 `String`，以及能把 Lee 的閉包交給 C（例如 `Ptr` 形式的回呼控制代碼），讓 C 能直接呼叫 Lee 的 handler。leegui 目前改用 Lee 主動等待事件（`leegui_next` 阻塞、`leegui_reply` 回答）的設計，不需要回呼 | 不需要：事件迴圈由 Lee 拉取 | 已解決（Lee 2.15.0）；leegui 不採用：`export_c` 只在 `lee build` 有效（leegui 要同時支援 `lee run`），閉包回呼只能收發數字，而拉取式的 `leegui_next`／`leegui_reply` 讓 handler 與它的狀態留在 `main` 裡，已經足夠 |
| 5 | 作業系統執行緒上的背景工作（像 Lean 的 `IO.asTask (prio := .dedicated)`，或 `Std.Thread` 能把一個 `IO` 動作放到真正的執行緒，完成時以 channel 通知）。GUI 程式需要在不阻塞事件處理的情況下做長時間計算；`Std.Thread` 是單一作業系統執行緒上的協作式執行緒，遇到阻塞的 FFI 呼叫（`leegui_next`）就全部停住 | 工作切成小段，由 `GUI.runWith` 的 step 在兩個命令之間執行（`examples/Progress.lee`、`Splash.lee`） | 評估中（Lee 的參考計數不是 atomic，跨執行緒傳值需另外設計） |

Lee 2.0.0（2026-12-26）：`rw` 只在 reducible 透明度下以 `rfl` 收尾、移除 `Std.Tensor`／`TensorAD`／`Nn`。leegui 沒有證明也沒用到這些模組，`LEE_FIXRW` 沒有記錄任何地方；`sh tests/examples.sh` 與 `--vm` 在 2.0.0 下八個範例都通過，不需要遷移。

Lee 2.1.0（2026-12-26）：`variable` 改依 Lean 的規則。leegui 沒有 `variable` 也沒有定理，不受影響；八個範例在原生與 VM 下都通過。

Lee 2.15.0（2026-12-26）：解決 #4（`@[export_c]` 收發 `String`、`@[extern_c]` 接受 Lee 閉包作為 C 回呼）。leegui 不需改動；八個範例在原生與 VM 下都通過。

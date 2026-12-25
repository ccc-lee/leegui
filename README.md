# leegui: desktop GUI for Lee

[English](README.md) | [繁體中文](README.tw.md)

Native desktop windows from [Lee](https://github.com/ccc-lee/lee). The window shell is Rust/[Tauri](https://tauri.app/)
over the OS's own WebView (WebKit on macOS); Lee owns the page and all application logic. The design follows the
`util/gui` module of leanai (the Lean version).

## Quick start

macOS, with the Command Line Tools, Rust and `lee` (1.4.12 or later) installed:

```bash
sh native/build.sh                                  # once: the Rust (Tauri) static library
sh scripts/build.sh examples/Hello.lee && ./build/Hello
```

The window shows a counter (−1, +1, reset: each click is computed in Lee) and a greeting that Lee writes into the page
with `GUI.eval`. When the window closes, the program prints the final count and exits.

## Test

```bash
sh tests/smoke.sh    # opens a window that clicks its own buttons; checks the counter and the eval'd greeting
```

## API

```lean
import GUI

def main : IO Unit := do
  let counter ← IO.mkRef (0 : Nat)
  GUI.run { title := "My window", html := "<html>…</html>" } fun cmd arg => do
    match cmd with
    | "inc" =>
      counter.modify (· + 1)
      return toString (← counter.get)
    | "greet" =>
      GUI.eval s!"document.getElementById('msg').textContent = {GUI.jsString ("hello, " ++ arg)}"
      return "ok"
    | _ => return "unknown"
```

| Name | Description |
|---|---|
| `GUI.run window handler` | opens the window, answers each command from the page with `handler cmd arg : IO String`, returns when the window closes. One window per program |
| `GUI.Window` | `title`, `html` (a whole HTML document), `assets` (a directory served next to the page, `""` for none) |
| `GUI.eval js` | runs JavaScript in the page |
| `GUI.close` | closes the window (`run` then returns) |
| `GUI.jsString s` | a JavaScript string literal for `s` (escapes quotes, backslashes, line breaks and `<`) |
| `GUI.leeCallScript` | the page-side helper `leeCall(cmd, arg)`; put it in a `<script>` |
| `GUI.parseMessage msg` | the protocol: `"cmd\targ"` → `(cmd, arg)` |
| `GUI.Native.*` | the C functions (`openWindow`, `next`, `reply`, `evalJs`, `close`) |

In the page:

```javascript
document.getElementById('inc').onclick = async () => {
  document.getElementById('count').textContent = await leeCall('inc');
};
```

## How it works

- `native/` is the Rust crate `leegui_native`, built as a static library with C functions: `leegui_open`,
  `leegui_next`, `leegui_reply`, `leegui_eval`, `leegui_close`, and the entry point `leegui_entry`.
  `src/GUI.lee` declares them with `@[extern_c]` (strings in and out).
- **Threads.** On macOS the window's event loop must run on the process's main thread, but a Lee program runs `main` on
  a second thread. So `scripts/build.sh` links the program with `-Wl,-e,_leegui_entry`: `leegui_entry` starts the
  program's C `main` on a new thread and keeps the main thread for Tauri, which waits until Lee calls `GUI.run`. The
  process exits when the Lee `main` returns.
- **No callbacks.** Lee pulls events instead of being called back: `GUI.run` loops on `leegui_next`, which blocks
  until JavaScript sends a command (`leeCall` → the Tauri command `lee_call`) or the window closes; `leegui_reply`
  resolves the `leeCall` promise with the handler's string. The handler and its state are ordinary Lee values in
  `main`.
- The page is served as `leegui://localhost/`; other paths are files of the assets directory (no `..`, no
  absolute paths).

What Lee itself would need to make this simpler (a main-thread hook, `lee run` support, link flags in `lee.toml`) is in
[doc/lee-requests.md](doc/lee-requests.md).

## Layout

```
src/GUI.lee              the Lee API: Window, run, eval, close, jsString, leeCallScript, parseMessage, Native
examples/Hello.lee       counter + greeting
tests/Smoke.lee, smoke.sh  a self-driving window: JS → Lee → JS round trip, eval, close
scripts/build.sh         builds a Lee program with the static library and the entry point
native/
  Cargo.toml, build.rs   Rust crate `leegui_native` (staticlib)
  tauri.conf.json        Tauri config (withGlobalTauri)
  src/lib.rs             window, leegui:// scheme, JS → Lee command queue, C ABI, leegui_entry
  build.sh               builds the library and target/release/link-flags.txt
  dist/, icons/          Tauri's frontend directory and icon
doc/lee-requests.md      requests to Lee
```

## Limitations

- macOS only for now (Linux would need WebKitGTK and a portable replacement for `-e`).
- Native builds only: `lee run` (the VM) cannot open a window (see `doc/lee-requests.md` #2).
- One window per program; no native menus, file dialogs or notifications yet.
- Handlers run on the Lee thread one at a time; a slow handler delays the next command (the UI itself stays responsive).
- JavaScript can send any command string: handlers must validate their input. CSP is `null`; only local `leegui://`
  content is served.
- `icons/icon.png` is a placeholder.

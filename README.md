# leegui: desktop GUI for Lee

[English](README.md) | [繁體中文](README.tw.md)

Native desktop windows from [Lee](https://github.com/ccc-lee/lee). The window shell is Rust/[Tauri](https://tauri.app/)
over the OS's own WebView (WebKit on macOS); Lee owns the page and all application logic. The design follows the
`util/gui` module of leanai (the Lean version).

## Quick start

macOS, with the Command Line Tools, Rust and `lee` (1.4.14 or later; tested with 1.4.16, 2.0.0, 2.1.0 and 2.15.0) installed:

```bash
sh native/build.sh                # once: the Rust (Tauri) static library and dylib
lee run examples/Hello.lee        # on the VM
```

or as a native program:

```bash
lee build -o build/Hello examples/Hello.lee && ./build/Hello
```

`lee build` and `lee run` pick up the native library by themselves from the `[ffi]` section of `lee.toml`, and so does a
project that depends on leegui (`lee add leegui --path …`, then `lee build`).

The window shows a counter (−1, +1, reset: each click is computed in Lee) and a greeting that Lee writes into the page
with `GUI.eval`. When the window closes, the program prints the final count and exits.

## Examples

Run any of them from the repository root with `lee run examples/NAME.lee`, or build it with
`lee build -o build/NAME examples/NAME.lee`. The set
follows the [Tauri examples](https://github.com/tauri-apps/tauri/tree/dev/examples) where a single window allows it.

| Example | Shows | Tauri counterpart |
|---|---|---|
| `Hello` | counter and greeting: `leeCall`, `GUI.eval`, code after the window closes | helloworld, run-return |
| `Progress` | background work: counting primes in slices with a progress bar and Cancel, the page stays live | streaming |
| `Todo` | application state in Lee, the JSON protocol (`runJson`, `leeJson`, `jsonError`) | state, commands |
| `Assets` | a page made of files (HTML, CSS, JS, SVG) in an assets directory; a resource read by Lee | resources |
| `Clock` | Lee pushes updates on a timer (`runWith` returning `some ms`): a UTC clock and a stopwatch | backend events |
| `Notes` | a note editor: Lee reads, writes, lists and deletes files and checks every name it gets | file system (fs plugin) |
| `Window` | window controls: `GUI.setTitle`, `GUI.setSize`, `GUI.close` | api (window) |
| `Splash` | a splash screen while Lee builds a table in slices, then the real page | splashscreen |

## Tests

```bash
sh tests/examples.sh            # every example as a native program, driven by tests/ui/NAME.js
sh tests/examples.sh --vm       # the same on the VM (lee run)
sh tests/examples.sh Todo Notes # some of them
```

Each example is built (or run with `lee run`) and started with `LEEGUI_TEST_JS` set to `tests/ui/NAME.js`. The native layer runs that script
in the page once it has loaded; the script clicks and types like a user, then calls `leeguiTestDone(text)`, which
prints `test: text` and closes the window. The test passes when the printed lines match `tests/ui/NAME.expect`. A
desktop session is needed (the windows really open).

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
| `GUI.runWith window handler step` | as `run`, with `step : IO GUI.Wait` for work between commands: called once the window is open, after every command, and when the wait it asked for runs out (`none`: until the next command; `some ms`; `some 0`: at once) |
| `GUI.runJson window handler` | `run` with JSON: `handler cmd arg : IO Json`, `leeJson(cmd, arg)` in the page |
| `GUI.runJsonWith window handler step` | `runWith` with JSON |
| `GUI.runView window handler onView step` | `runWith` with a web view: `onView kind text` gets what happens in it |
| `GUI.viewPlace x y w h`, `GUI.viewOpen url` | shows a web address (http, https, file) in a view of its own over a part of the window. Its pages have all of the web, but no `leeCall` and no Tauri IPC |
| `GUI.viewEval js`, `GUI.viewUrl` | runs JavaScript in the view's page; the address of that page |
| `GUI.viewBack`, `GUI.viewForward`, `GUI.viewReload`, `GUI.viewClose` | the view's history (`false`: nothing to go to), and its end |
| `GUI.jsonError msg` | `{"error": msg}` |
| `GUI.Window` | `title`, `html` (a whole HTML document), `assets` (a directory served next to the page, `""` for none) |
| `GUI.eval js` | runs JavaScript in the page |
| `GUI.close` | closes the window (`run` then returns) |
| `GUI.setTitle s`, `GUI.setSize w h` | window title, inner size in logical pixels |
| `GUI.jsString s` | a JavaScript string literal for `s` (escapes quotes, backslashes, line breaks and `<`) |
| `GUI.leeCallScript` | the page-side helper `leeCall(cmd, arg)`; put it in a `<script>` |
| `GUI.leeJsonScript` | `leeJson(cmd, arg)` (includes `leeCall`) |
| `GUI.parseMessage msg` | the protocol: `"cmd\targ"` → `(cmd, arg)` |
| `GUI.Native.*` | the C functions (`openWindow`, `next`, `poll`, `reply`, `evalJs`, `setTitle`, `setSize`, `close`) |

In the page:

```javascript
document.getElementById('inc').onclick = async () => {
  document.getElementById('count').textContent = await leeCall('inc');
};
```

## Background work

Lee has no OS threads to hand work to, so long work runs **in slices** on the Lee thread (see `examples/Progress.lee`):

```lean
let step : IO GUI.Wait := do
  match ← job.get with
  | none => return none                      -- idle: wait for the next command
  | some j =>
    let j' := work j                         -- one slice, a few milliseconds
    GUI.eval s!"setProgress({percent j'})"   -- push progress to the page
    job.set (if finished j' then none else some j')
    return if finished j' then none else some 0   -- some 0: call me again at once
GUI.runWith window handler step
```

Between two slices `runWith` answers any pending command, so a Cancel button works, and the page never blocks: the
WebView has its own thread. A timer is a step that returns `some ms` (`examples/Clock.lee`).

## How it works

- `native/` is the Rust crate `leegui_native`, built as a static library with C functions: `leegui_open`,
  `leegui_next`, `leegui_poll`, `leegui_reply`, `leegui_eval`, `leegui_set_title`, `leegui_set_size`, `leegui_close`,
  and Lee's main-thread hook `lee_platform_main`; also as a dylib, for `lee run`. `src/GUI.lee` declares them with
  `@[extern_c]` (strings in and out).
- **Threads.** On macOS the window's event loop must run on the process's main thread. Lee (1.4.14 and later) calls a
  library's `lee_platform_main(argc, argv, run_lee)` on the main thread, in native programs and on the VM: leegui's
  runs the Lee program (`run_lee`) on another thread and keeps the main thread for Tauri, which waits until Lee calls
  `GUI.run`. When the Lee `main` returns, the event loop ends and the process exits normally.
- **No callbacks.** Lee pulls events instead of being called back: `GUI.run` loops on `leegui_next` (or
  `leegui_poll` with a time limit, for `runWith`), which blocks
  until JavaScript sends a command (`leeCall` → the Tauri command `lee_call`) or the window closes; `leegui_reply`
  resolves the `leeCall` promise with the handler's string. The handler and its state are ordinary Lee values in
  `main`.
- The page is served as `leegui://localhost/`; other paths are files of the assets directory (no `..`, no
  absolute paths).

What leegui asked of Lee, and what Lee has done (the main-thread hook, `lee run` support and `[ffi]` in `lee.toml` came
in 1.4.14), is in [doc/lee-requests.md](doc/lee-requests.md).

## Layout

```
src/GUI.lee              the Lee API: Window, run, runWith, runJson, eval, setTitle, setSize, close, helpers, Native
examples/                Hello, Progress, Todo, Assets (+ assets/), Clock, Notes, Window, Splash
tests/examples.sh        runs every example with its tests/ui/NAME.js and checks tests/ui/NAME.expect
lee.toml                 the package, and [ffi]: the native library for lee build / lee run
native/
  Cargo.toml, build.rs   Rust crate `leegui_native` (staticlib)
  tauri.conf.json        Tauri config (withGlobalTauri)
  src/lib.rs             window, leegui:// scheme, JS → Lee command queue, C ABI, lee_platform_main, test hook
  build.sh               builds the static library, the dylib and target/release/link-flags.txt
  dist/, icons/          Tauri's frontend directory and icon
doc/lee-requests.md      requests to Lee
```

## Limitations

- macOS only for now (Linux would need WebKitGTK and its own `[ffi]` libraries).
- One window per program; no native menus, file dialogs or notifications yet.
- Handlers and steps run on the Lee thread one at a time: long work must be cut into slices (see Background work), or
  it delays the next command (the page itself stays responsive).
- JavaScript can send any command string: handlers must validate their input. CSP is `null`; only local `leegui://`
  content is served.
- `icons/icon.png` is a placeholder.

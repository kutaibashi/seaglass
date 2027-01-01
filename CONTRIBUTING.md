# Helping with Seaglass

Reports are as welcome as code. The most useful ones are about Arabic that looks wrong: send the text itself, copied from the
terminal, together with a picture. You may write in English or Arabic.

For a new feature, please open an issue before you write it, so that no work is lost.

## Where things are

| Folder | What it holds |
|---|---|
| `crates/grid` | What a screen is: rows, cells, colours |
| `crates/term` | Runs a program, reads its output with Ghostty's engine, handles keys, mouse, copying and links |
| `crates/arabic` | Decides sides and order. Knows nothing about windows or programs |
| `crates/assistants` | Which AI works in a session, and with which profile |
| `crates/claude` | Reads what Claude Code writes down about its sessions and conversations. Never changes it |
| `crates/talks` | Reads the conversations that Codex, Antigravity and Claude Code save, also while they grow. Never changes them |
| `crates/calls` | Which conversation called which AI, from the programs that run and from what was saved |
| `crates/changes` | What changed in the files of a folder, read from Git |
| `crates/find` | How Arabic is matched, and the small file with everything that can be found |
| `crates/projects` | Projects, sessions, their order and states, and how they are saved |
| `crates/settings` | The settings file and the keys |
| `crates/voice` | Writes down speech. The models come from `tools/get-voices.cmake` |
| `crates/bridge` | Joins the Rust core to the window. `desk.rs` holds all sessions |
| `app` | The window: Qt 6, C++ and QML. Its words are in `app/i18n` |
| `shell` | What Bash tells the terminal about prompts and commands |
| `third-party` | The work of others that is built in |
| `packaging` | The icon, the entry in the menu and what the package is made of |
| `tests/features.txt` | Every feature, and the tests that prove it |

[docs/arabic.md](docs/arabic.md) explains how Arabic is shown, [docs/design-rules.md](docs/design-rules.md) how the window looks.

## Check your change

The [README](README.md#build) says how to build. Then:

```sh
cmake -P tools/get-voices.cmake             # once, if nothing was built yet
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked
cargo nextest run --workspace --locked      # the core
ctest --test-dir build -j 4                 # the window, without a screen
tools/everything.py                         # every feature, one by one: ok, FAILED or not tried
```

If you work on something special:

```sh
tools/check-package.sh                      # the package, without installing it
tools/hidden-screen.sh picture.png          # a picture from a hidden KDE screen
build/app/figures BIG-TEXT-FILE             # speed; run it on the real screen
tools/check-claude.sh FOLDER                # the real Claude Code, in a folder it already trusts
tools/check-chats.sh FOLDER                 # the real Codex and Antigravity, in a folder both already trust
tools/long-test.sh FOLDER                   # eight hours with six sessions, on a hidden screen
```

`tools/check-claude.sh` asks five short questions on the cheapest model and never approves anything.
`tools/check-chats.sh` asks each of the two one short question. These conversations stay among yours.

## What a change needs

- **A test** that fails without it, named in `tests/features.txt`. `tools/everything.py` complains about tests that no feature
  names.
- **Both languages.** Every word a person can see is in `app/i18n/terminal_ar.ts`, too, and the window works mirrored.
- **No surprises.** An advanced feature is off until somebody turns it on. Nothing runs by itself, and nothing about a person is sent anywhere.
- **No `unsafe` code** in Rust, and no `unwrap` outside of tests.

## Licence of what you send

What you contribute is under the licence of the project, the [Apache License 2.0 with the Commons Clause](LICENSE), as section 5
of the Apache License says. Please send only what is yours to give.

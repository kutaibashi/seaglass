# Changes

What is new in each version, for people who use Seaglass.

## 0.3.0, 31 December 2026

- Arabic inside a command or an English sentence has natural blanks instead of wide gaps, and a word that was cut at the edge is drawn whole in the
  next row.
- The question before a command that can't be undone no longer covers that command.
- "Add a project" and "Settings" have an icon.
- Resting the mouse on a session in the sidebar shows what it is about: its whole name, your last message and the end of
  Claude's reply, or the last lines of a shell.
- When you come back to a session after a while, a strip above it says what happened meanwhile.
- What ended while you looked elsewhere stands in bold letters in the sidebar, and `Ctrl+Shift+J` goes there, too, once
  nobody waits for you.
- The sidebar can be made wider, and the sessions of a project can be folded away.
- After a session was closed, "Undo" brings it back.
- Resting the mouse on `[Image #1]` shows that picture.
- The settings show what they do: a small picture of the window for each switch, day, night and glass to choose by their
  look, and a line of text that changes with the font and its size. Their words are shorter, and what moves glides, unless
  the desktop wants no animations.
- A package for Arch, and a PKGBUILD to build it yourself. The tasks and explanations know `pacman`.

## 0.2.2, 30 December 2026

Claude Code shows pictures in its conversation by itself: small under your message, above the box while the cursor is on
`[Image #1]`, and larger after a click. This needs Bash and Claude Code's fullscreen mode, and
`export CLAUDE_CODE_IMAGE_THUMBNAILS=0` in your `~/.bashrc` turns it off. Inside tmux and screen nothing changes.

In an Arabic sentence, `[Image #1]` and `PR #12` keep their order.

The question before commands that can't be undone looks closer:

- `cp` and `mv` ask before they replace a file that is there.
- The same commands are known in other spellings, such as `bash -c 'rm …'`, `… | xargs rm`, `{ rm …; }`, `>|`,
  `git -C folder reset --hard` or `git push origin +main`.
- Every danger in a line is named, the gravest first, and the files of all its deletions are counted together. Moving to the
  bin is offered only when nothing else in the line can be lost.
- It follows `cd`, so the number is that of the folder in which the command will run. Where the folder can't be known, it gives
  no number.
- The home folder is recognised however it is written, such as `${HOME}`, `~/.*` or `/home/name`, and so are more folders of
  the system.
- `truncate` is stopped only when it makes a file shorter, and the question names the file.
- The command box asks, too. After "Go back", your words are still in it.
- In a narrow window, the buttons stand one above the other.
- The last lesson promises a question only when that setting is on.

## 0.2.1, 30 December 2026

- Packages for Fedora 44 and 45.
- Where programs come from `dnf`, the tasks for beginners use it instead of `apt`.

## 0.2.0, 30 December 2026

Help for people who are new to the terminal. The first start asks whether you came for Claude Code, want to learn the
terminal, or know terminals already. Whoever already uses Seaglass sees nothing new; all of it is in the settings under "New to
terminals".

- A line below the session says what is going on: what each part of a command means while you type it, whether something
  still runs, what an error means and how to leave a program.
- Commands that can't be undone wait for a second word. Deleting can become moving to the bin.
- `Ctrl+C` copies what is selected and `Ctrl+V` pastes.
- What Claude Code asks permission for is put in plain words.
- Three steps lead to the first conversation with Claude Code: install it, choose a folder, start it.
- The search finds tasks in your own words, such as "unpack a zip file", and puts the command at the prompt.
- Ten small lessons in a folder with made-up files.
- Programs in `~/.local/bin` are found in every session.
- The amber bar that says who waits is as wide as its words.

## 0.1.2, 30 December 2026

- Two file names joined by «و» stand in the right order, as in «search.ts وREADME.md». The same goes for the other letters that
  Arabic writes together with the next word.
- C++ and C# keep their signs at the end inside an Arabic sentence.
- An Arabic sentence that ends with an English word or a file name has its full stop right at the word, without a gap.

## 0.1.1, 30 December 2026

- Files and text can be dropped on a session. In 0.1.0 the desktop called every drop off.
- A picture dropped on Claude Code goes into the message as a picture, a screenshot included.

## 0.1.0, 29 December 2026

The first version. The [README](README.md#all-features) lists everything it does.

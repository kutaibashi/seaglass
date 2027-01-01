# Changes

What is new in each version, for people who use Seaglass.

## 0.5.0, 2 January 2027

**Conversations with Codex and Antigravity**

- They are known like those with Claude Code. The sidebar shows the title and what was said last, `Ctrl+Shift+L` opens the
  reply as a page, `Ctrl+Shift+M` lists what you asked, `Ctrl+Shift+O` copies the last reply, and `Ctrl+Shift+G` shows what
  changed since the conversation began. All of it is there once you have sent a message.
- After a restart, `Enter` goes on with them, as with Claude.
- The search finds what was said in them, and "Earlier" lists them. What another AI or a command asked stands below your own
  conversations, with the word "call", and opens as a page.
- Their limits stand below the projects. Those of Codex are as old as its last answer, and say so. For Codex you also see how
  full the conversation is.
- `Ctrl+Shift+E` opens the box for long messages for them, too, with pictures and with your notes on changes. It sends only
  while they rest, never into a question.
- The answers below their questions can be pressed, if you have turned that on, and for people who are new to terminals, what
  they ask permission for is put in plain words.

**When Claude asks other AIs**

- When Claude Code runs Codex, Antigravity or another Claude, often in the background, you see it: the mark of each stands at
  the conversation in the sidebar, with the number of calls. It is in colour while one works.
- A press on the marks, the button above the session or `Ctrl+Shift+A` lists the calls beside the session, under the message
  they were made for. Each opens as a conversation: what Claude asked, what the other one did and said, and its answer. You
  can read along while they work, and later, also in conversations that are closed.
- "Go on with Codex yourself" takes up such a conversation where it ended. The command waits at the prompt.
- Calls from before this version are found, too, where it is certain who made them. Short ones can be missing.

**Repaired**

- "Earlier" in the sidebar could stay empty for up to a minute after the start.
- On Windows, going on with a conversation put a line at the prompt that PowerShell doesn't understand.

## 0.4.0, 1 January 2027

**Windows**

- There is an installer. It needs no administrator, puts Seaglass into the Start menu, and removes it again. Sessions that go on
  survive the installation of a newer version. The folder to unpack is still there.

**Typing by speaking**

- You can type by speaking, in English or Arabic. Turn it on in the settings under "Text and language". A microphone then stands
  at the top of each session: press it to begin and to end, or hold it while you speak. `Ctrl+Shift+Space` does the same.
- The words show while you speak, `Esc` throws them away, and the text is put where you were typing. Nothing is sent by it.
- It works without the internet, and what you say never leaves your computer. For this, the packages are about 70 MB larger.

**Everyday things**

- What you copy from Claude is whole paragraphs, without its margin and the lines broken at the edge. Tables go into a
  spreadsheet as cells. With `Alt` held while you select, you still copy exactly what you see.
- A question that nobody has looked at for three minutes is told once more. The messages can have a sound; both are in the
  settings.
- A pasted command that downloads something and runs it at once is shown first.
- The search can have your servers from `~/.ssh/config`, and a session on a server has a sign. Turn it on under "Advanced".
- Once you have done something the long way several times, a line tells you the key for it, once. This can be turned off.

## 0.3.0, 31 December 2026

**Where it runs**

- A version for Windows 11: one folder to unpack, with everything it needs. Sessions run PowerShell, whose prompts and commands
  are known as those of Bash are.
- A package for Arch, and a PKGBUILD to build it yourself. The tasks and explanations know `pacman`.

**New versions, and the program itself**

- A quiet card in the sidebar says when a newer version is out. "What's new" shows what changed, "Get it" puts the command that
  installs it at the prompt and does not run it, and "Skip" keeps quiet about it. For this, GitHub is asked once a day. Nothing
  about you or your sessions is sent, and `check_updates` turns it off.
- The settings have a page "About": the version, who made it, what each version changed, the guide, the license, and the licenses
  of what is inside.
- After an update, the card says once that this version is new. When another version was installed while the window is open, it
  offers a restart, and the sessions go on.
- "Report a problem" opens the form on GitHub with the version and your system filled in.
- All settings can be saved as a copy, brought back, or made as on the first day.
- The settings show what they do: a small picture of the window for each switch, day, night and glass to choose by their
  look, and a line of text that changes with the font and its size. Their words are shorter, and what moves glides, unless
  the desktop wants no animations.

**The sidebar**

- A chat that is done keeps its check mark until it has something new to do, also when it ended while you looked at it.
- The sidebar says what goes on in each session: the last words of Claude, what it does right now, or what it asks you.
- The ring beside a session turns as long as it works.
- The mark of an AI is in colour while it works, waits for you or has something new, and grey at rest.
- Every session tells how long ago something happened there.
- The branch stands once beside the project. A session on another branch still names its own.
- Below the projects stand the last conversations that are not open. A press goes on with one, and "All conversations" finds
  the others.
- The menu and the close button of a session are on its row under the mouse.
- A session that runs a server shows its address, such as `localhost:4321`. A press opens it.
- The mouse shows a hand over everything that can be pressed, and an arrow over panels.
- What lies under the mouse answers softly everywhere, and signs give a little under a press, unless the desktop wants no
  animations.
- `row_lines` gives each session one, two or three lines. It replaces `row_details`, which still counts as three.
- Resting the mouse on a session in the sidebar shows what it is about: its whole name, your last message and the end of
  Claude's reply, or the last lines of a shell.
- When you come back to a session after a while, a strip above it says what happened meanwhile.
- What ended while you looked elsewhere stands in bold letters in the sidebar, and `Ctrl+Shift+J` goes there, too, once
  nobody waits for you.
- The sidebar can be made wider, and the sessions of a project can be folded away.
- After a session was closed, "Undo" brings it back.

**The search**

- The search opens in its own field at the top. Before you type, it offers who needs you, then the session you came from, so
  `Enter` goes back.
- Beside the list of the search stands what the chosen one is: the last words of a conversation, how a command ended, the
  beginning of a file. Below it is a button for each thing you can do.
- The search finds the files of the project and the settings, too. A setting changes right there.
- `Tab` goes through the kinds in the search, each with its number.
- Where the search finds nothing, Claude can begin with your words. They wait in the box until you send them.
- What you often choose in the search comes first. That is kept on this computer only.
- A conversation that is open stands once in the search, and days are named: "yesterday", "28 Dec".

**A session and its conversation**

- `Ctrl+Shift+M` lists what you asked in a conversation. A press opens that place in the reading page.
- The head of a session shows how full its conversation is, and has buttons for your messages, the reply as a page, what
  changed, finding and the menu.
- The limits stand there only once 75% of them are used, or while the sidebar is hidden.
- `easy_width` keeps the text of a wide session to about 100 letters a line.
- The warning that a conversation is nearly full comes in time for models with a lot of room, too.
- The question before a command that can't be undone no longer covers that command.
- Resting the mouse on `[Image #1]` shows that picture.

**Arabic**

- Arabic inside a command or an English sentence has natural blanks instead of wide gaps, and a word that was cut at the edge is drawn whole in the
  next row.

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

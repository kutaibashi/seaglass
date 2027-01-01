# Using Seaglass

[What it is and how to install it](../README.md) is in the README. This page is for everyday use.

`seaglass FOLDER` opens a session in a folder; if the window is open already, the session opens there. `seaglass -e COMMAND` runs
a command in a session of its own, which closes if it went well and stays if it failed.

`sudo apt remove seaglass` (`sudo dnf remove seaglass` on Fedora, `sudo pacman -R seaglass` on Arch) takes the program away and leaves your settings and sessions
where they are.

On Windows, remove Seaglass in the settings of Windows, under the installed apps. Your settings and sessions stay in
`%LOCALAPPDATA%\seaglass`. The installer of a newer version replaces the older one: close the window first, and sessions that go on
are there again afterwards. If you use the folder without the installer, unpack a newer version into a new folder beside the old
one, because sessions that go on still use the old one; to remove the program, delete the folder.

Where this guide names a file below `~/.config/seaglass` or `~/.local/share/seaglass`, look in `%LOCALAPPDATA%\seaglass` on Windows. Sessions
run PowerShell there.

## Make it the default terminal

In KDE, choose it in System Settings under Default Applications. `Ctrl+Alt+T` is set there too, under Shortcuts. Some programs
on Ubuntu ask the system instead:

```sh
sudo update-alternatives --install /usr/bin/x-terminal-emulator x-terminal-emulator /usr/bin/seaglass 50
```

## Projects and sessions

A project is a folder: add one with "Add a project" at the bottom of the sidebar. A session belongs to the project it was
started in. Drag sessions and projects to put them in order, or drag a session onto the stage to see it beside another. A
right click offers the rest. There, a project also gets its own Claude account, if you have several (`~/.claude`,
`~/.claude-work`): `claude` then uses it in every session of the project, also in those that are open already.

While no session is open, the page shows what you can go on with: the last conversations and your projects. Typing there is a
search. `Ctrl+Shift+1` to `9` go to the first nine sessions; hold `Ctrl+Shift` to see their numbers.

Below the name of a session stands what was said there last, what the AI does right now, or what it asks you. The ring beside
it turns as long as it works, and the mark of the AI is grey while it rests. Press an address such as `localhost:4321` to
open it. The settings give each session one, two or three lines (`row_lines`). Below the projects are the last conversations
that are not open: press one to go on with it, or "All conversations" to find an older one. Once there are some with Codex or
Antigravity among them, each has the mark of its AI.

Rest the mouse on a session in the sidebar to see what it is about without going there: its whole name, your last message and
the end of the reply, or the last lines of a shell. A click on the name of a project folds its sessions away; it then says
how many there are and whether one needs you. Drag the edge of the sidebar to make it wider, and double-click it to have the
usual width again. After you closed a session, "Undo" brings it back.

The icon of a session says which AI works in it: Claude Code, Codex, Antigravity, Gemini, Copilot, OpenCode, Cursor or Qwen,
or none. The word below its name is the profile, if you have several of Claude (`~/.claude-work` is "work") or for Codex
(`codex -p work`, or its `CODEX_HOME`).

Every session shows how it stands: one that needs you says so in amber words, one that works, failed or is done has a sign,
and a quiet one has nothing. When one needs you and you are not looking at it, the search bar at the top turns amber and says
which one; "Go there" takes you to it. If the window is out of sight, the desktop tells you, too. What ended where you did not
look stands in bold letters until you have seen it.

When you come back to a session after a minute or more, a strip above it says what happened there: how it ended, how many files
were changed, and the last words. It goes when you begin to type. The settings turn it off, under "Claude".

Closing the window stops nothing: sessions go on without it, also when it crashes, and are there again as they were when you
open it. While Claude or a command works, the program stays without a window, so that the desktop can tell you how it ends.
Closing a session ends it, and "Stop everything and close" in the search ends them all. Logging out ends them, too.

After a restart of the computer everything is where it was, with the old output dimmed above the new prompt. A conversation
with Claude Code, Codex or Antigravity waits for `Enter` to go on, in the same account and folder. Other commands are only offered. Old output is
kept for 14 days and can be turned off for each project. Closing asks first when something would stop. A closed session can
come back, with its output, until the window closes.

## While an AI works

The computer does not go to sleep by itself during a reply. Below the projects stands how much of your limits is used, the
five hours and the week, for each account in use; rest on it to see when they begin anew, click it to ask again. The head of a
session shows how full its conversation is. From 80% on it is marked, before Claude Code shortens the conversation by
itself. For both, the window asks Claude Code itself every five minutes while it runs. That reaches no model and costs
nothing. Antigravity is asked in the same way. Codex notes its limits with each answer, so they are as old as the last one; rest
on them to see from when they are. How full a conversation is can be seen for Claude Code and Codex.

What you said to Claude stands on a band of its own, so that your place in a long conversation is easy to find.
`Ctrl+Shift+M` lists everything you asked, the newest first; a press opens that place in the reading page.

The head of a session has buttons for that list, the reply as a page, what changed with its numbers, the AIs that were called,
finding, and the menu.
The limits stand there, too, once 75% of them are used or while the sidebar is hidden. On a wide screen, "Lines that are easy
to read" in the settings keeps the text to about 100 letters a line, in the middle.

## Arabic in a session

An Arabic paragraph is set from the right with the blanks and full stops of its own font. A word that a program or a narrow
window cuts at the edge is drawn whole, as long as the row has room, and the next line starts below the text and not below its
bullet. Only the picture changes: what you copy, click and search are the letters the program sent. The row of the cursor
stays as it is typed.

## Writing, reading, finding

**Long messages:** `Ctrl+Shift+E` opens a real text box under Claude Code, Codex or Antigravity. `Enter` is a new line, `Ctrl+Enter` sends. It
sends only while the AI rests, never into a question, and looks whether the text arrived before it presses `Enter`. The
draft stays when the box is closed, even over a restart. Pictures can be pasted or dropped into it and go with the message.
`Ctrl+Shift+V` gives a copied picture straight to the AI. Pictures without a file of their own are kept for 14 days,
readable only by you.

**Pictures in the conversation:** Claude Code shows a picture you sent under your message, and a click makes it larger. While
the cursor is on `[Image #1]` in its box, the picture stands above it. Resting the mouse on `[Image #1]` anywhere shows the
picture, once it was sent. This works in Claude Code's fullscreen mode
(`/tui fullscreen`), and Seaglass switches it on for a `claude` started in Bash or PowerShell. If you don't want it, put
`export CLAUDE_CODE_IMAGE_THUMBNAILS=0` into your `~/.bashrc`, or `$env:CLAUDE_CODE_IMAGE_THUMBNAILS = '0'` into your `$PROFILE`. In Zsh or Fish, start Claude Code with
`env CLAUDE_CODE_IMAGE_THUMBNAILS=1 CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1 claude`. Inside tmux and screen it stays off, because
often only empty boxes would come through.

**Speaking instead of typing:** turn it on in the settings, under "Text and language". A microphone then stands at the top of
each session, and in the boxes for long messages and commands. Press it to begin and once more when you are done, or hold it while you
speak. `Ctrl+Shift+Space` does the same. The words show while you speak, `Esc` throws them away, and the text is put where you
were typing. You read it there, and `Enter` stays yours: nothing is sent by it. It understands English and Arabic and finds out
which one you speak. Arabic is best in فصحى; a dialect gives more mistakes, and so do both languages in one sentence. Names it keeps
getting wrong go into the settings, such as `Itqan, red me = README`. It all happens on this computer: what you say is neither
sent nor kept. It ends by itself after 30 seconds without words, and after 10 minutes in all.

**Long replies:** `Ctrl+Shift+L` shows the newest reply of Claude Code, Codex or Antigravity as a page beside the session: every
paragraph from its own side, real tables, code with a copy button. `Alt+Left` and `Alt+Right` go through the replies. Links show
where they lead. With Codex and Antigravity this begins after your first message, because only then it is known which
conversation runs there.

**Plans and notes:** a Markdown file opens as such a page, too: `Ctrl` and a click on its name, or "Read a Markdown file" in
the search. It follows the file as it changes. The pencil opens it in your editor.

**What changed:** `Ctrl+Shift+G` shows the files that changed around the session, with their new and old lines, since the
last commit or since the conversation began. Changed lines have the colours of their language. It uses Git,
which only reads and runs nothing of the project. Click a line, or drag over several, and write what you think of them. "Put
into the message" takes all your notes into the writing box, each with its file and lines; you read them there and send
them. Until then they are kept, like a draft.

**Calls to other AIs:** Claude can ask Codex, Antigravity or another Claude, often in the background. The sidebar shows the mark
of each with the number of calls, in colour while one works. Press the marks, the button above the session or `Ctrl+Shift+A`
for the list: each call stands under your message it was made for. `Enter` opens one. You see what Claude asked, what the other
one did and said, and the answer, and it grows while they work. `Esc` leads back. What a person wants to ask further goes
through "Go on with Codex yourself": it opens a session with the command at the prompt, and you press `Enter`. Under "Claude" in
the settings, all of this can be turned off. Your own questions stand there as "You asked", and the list keeps the answer that
Claude got.

**Saved text:** a message or a command you need again is saved from the writing box or the search, for all projects or for
one. `{{name}}` in a command is a blank that is asked for. A message goes into the box and is never sent, a command goes to
the prompt and is never run.

**Everything else:** `Ctrl+Shift+P` opens the search. Before you type, it offers who needs you and the session you came from,
so `Enter` goes back. Typing finds sessions, projects, actions, settings, what was said in every saved conversation, the
commands you ran, and the files of the project. `Tab` goes through these kinds. Beside the list stands what the chosen one
is, with a button for each thing you can do:

- A conversation goes on where it was, or opens only for reading. The mark says with which AI it was. What another AI or a
  command asked stands below the others with the word "call", and `Enter` opens it for reading.
- A command is put at the prompt and never run.
- A setting changes right there.
- A file opens in your editor, or its path goes into the message.
- Where nothing fits, Claude can begin with your words. They wait in the box, and you send them.

What you choose often comes first. That is kept on this computer only, and clearing the search forgets it. أحمد is found by
احمد, too. `Ctrl+Shift+F` finds in the session alone,
also with patterns, and says which other sessions have it.

**Output:** a command that failed has a sign beside it and in the scroll bar; rest on it to see when it ran and how long.
`Alt` and a drag select a rectangle. The search saves all of a session's text in a file or opens it in your editor.

## Keys

| Keys | Action |
|---|---|
| `Ctrl+Shift+T` / `D` / `W` | New session / split / close |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous session |
| `Ctrl+Alt` and an arrow | The session on that side |
| `Ctrl+Shift+Enter` | Give the session the whole place, or show the others again |
| `Ctrl+Shift+Z` | Bring back the session closed last |
| `Ctrl+Shift+J` | The session that has waited longest for you, then those that are done and not seen yet |
| `Ctrl+Shift+B` | Show or hide the sidebar |
| `Ctrl+Shift+P` | Search or run anything |
| `Ctrl+Shift+K` | Go to a session or project |
| `Ctrl+Shift+F` | Find in the session |
| `Ctrl+Shift+E` | Write a long message to Claude, Codex or Antigravity |
| `Ctrl+Shift+Space` | Type by speaking, when it is turned on: held, or pressed once and once more |
| `Ctrl+Shift+L` | Read the last reply as a page |
| `Ctrl+Shift+G` | Show what changed in the files |
| `Ctrl+Shift+A` | The calls to other AIs in this conversation |
| `Ctrl+Shift+M` | Your messages in this conversation |
| `Ctrl+Shift+,` | Settings |
| `F2` in the sidebar | Rename the session |
| `Ctrl+Shift+C` / `V` | Copy / paste |
| `Ctrl+Shift+O` | Copy the last output, or the last reply |
| `Ctrl+Shift+Up` / `Down` | The command before / after |
| `Ctrl+Shift+X` | Move the paragraph under the mouse or cursor to the other side |
| `Ctrl` and a click | Open a link or a file; a Markdown file opens as a page |
| `Shift` and a drag | Select, even in a program that uses the mouse |
| `Alt` and a drag | Select a rectangle |
| `Ctrl+Plus` / `Minus` / `0` | Bigger / smaller / normal text |

A click in the command you are typing puts the cursor there. The middle button pastes what you selected last, the right one
opens a menu. Drop a file on a session to get its path. Rest on a link to see where it leads. Drag the gap between two
sessions to give one of them more room; two clicks make them equal again.

What you copy from Claude comes as whole paragraphs, without the margin and the lines broken at the edge of the window, and a
table goes into a spreadsheet as cells. With `Alt` held while you select, you copy exactly what you see. A code line that Claude
Code itself has cut off with "…" stays cut off.

A command that downloads something and runs it at once, such as `curl … | sh`, is shown before it is pasted. "Paste anyway" puts
it at the prompt, where it waits for your `Enter`.

Once you have done something the long way several times, such as pasting with the menu, a line says once that there is a key for
it. "Tell me of shorter ways" in the settings turns that off.

The keys work with the Arabic layout too. The strip at the top moves the window, its edges resize it, and a double
click makes it fill the screen.

## Settings

`Ctrl+Shift+,` or "Settings" in the sidebar opens the panel, in groups and with a search of its own: language, day or night,
the colour of the glass (smoke, blue or teal), text size, fonts, the space between lines, the colours of sessions (also
those of Konsole), solid panels, alerts, staying awake, the limits, calls to other AIs, sessions that go on, how many lines are kept, saved
output and every shortcut. Everything counts at once.

**New to terminals** helps people who have not used one before. The first start asks once and turns on what fits:

| Setting | What it does |
|---|---|
| `guide` | A line below the session says what a command means, what happened and what to do next |
| `careful` | Many commands that can't be undone wait for a second word. It doesn't know all of them |
| `easy_copy` | `Ctrl+C` copies what is selected and stops a program otherwise; `Ctrl+V` pastes |
| `tasks` | The search finds tasks in plain words and puts the command at the prompt |

"Practise" opens ten small lessons in `~/seaglass-practice`. "First steps with Claude Code" shows how to install and start it.
What you have used five times is no longer explained; "Begin again" forgets that.

**About** says which version you have and what each one changed. It opens this guide, and a form for problems where the version
and your system are filled in; you see all of it before you send it. Once a day Seaglass asks GitHub whether a newer version is
out, unless `check_updates` is off. A card in the sidebar then says so. "Get it" puts the command that installs it at the prompt,
where it waits for your `Enter`; where there is no package for your system, it opens the page of the version. "Skip" keeps quiet
until the version after that. Once another version is installed, "Restart" opens it, and your sessions go on.

**Advanced** is a part of its own, and all of it is off until you turn it on:

| Setting | What it does |
|---|---|
| `copy_on_select` | What you select is copied at once |
| `command_on_top` | The command stays above its long output |
| `fold_output` | `Ctrl+Shift+Y` folds the output by commands and shows only lines with your words |
| `hints` | `Ctrl+Shift+H` puts letters on paths and links: a letter copies one, with `Shift` it opens |
| `tray` | A sign beside the clock says who waits |
| `alert_sound` | A message about a session can be heard. It stands with the alerts |
| `servers` | The search has the servers from `~/.ssh/config` and puts `ssh NAME` at the prompt. A session on a server has a sign |
| `more_windows` | A session can have a window of its own |
| `drop_down` | One key brings a session down from the upper edge. The desktop asks you for the key |
| `fixes` | After a common mistake, a line below the prompt says what helps. `Tab` puts it there |
| `sessions_from_inside` | Claude, or any program in a session, can open a session, show a page or tell you something |
| `command_box` | Commands are written in a box with suggestions while Bash waits. `Esc` goes on in Bash |
| `press_answers` | The answers below a question of Claude, Codex or Antigravity become rows. A press types the number, and nothing more. It stands with the settings for Claude |
| `ai` | A helper explains the last command or finds one |

The helper asks the Claude API with your own key, which costs money for each question, or a model on this computer. A Claude
subscription doesn't work there. The key is in the wallet of the desktop. You see and can change everything before it is
sent, and nothing it says runs by itself.

The panel writes `~/.config/seaglass/settings.toml`, which has every setting explained in it. The program that opens files
is changed there. It counts as soon as it is saved. The panel changes only the line it has to and keeps the rest of the file
as you wrote it. At the end of "Advanced" you can save a copy of it, bring one back, or have everything as on the first day; the
last two can be undone for a few seconds. A line that can't be used is named in the window and costs nothing else. Projects, sessions and old output
are in `~/.local/share/seaglass`, readable only by you.

## Screen readers

A session can be read by a screen reader such as Orca: in reading order, with the cursor, and of new output only what is new.
This is there as soon as the desktop says that a reader runs.

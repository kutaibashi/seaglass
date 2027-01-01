<p align="center">
  <img src="packaging/logo/seaglass.svg" width="112" alt="The Seaglass icon: a prompt cut into a piece of sea glass">
</p>

<h1 align="center">Seaglass</h1>

<p align="center">
  A terminal for Linux and Windows with native Arabic, and a home for Claude Code and other AI agents.
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#native-arabic-support">Native Arabic</a> ·
  <a href="#all-features">All features</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="#licence">Licence</a>
</p>

![Seaglass at night: projects and sessions on the left, a session with Claude Code in the middle that waits for an answer, and Claude's last reply as a page on the right](docs/pictures/reading.webp)

Seaglass keeps your sessions in projects and shows which one is working, which one failed and which one is waiting for you.
Sessions go on when you close the window, and after a restart everything is back where it was. It also draws Arabic the way
it is read, in every program, without a plugin or a setting. And you can [type by speaking](#type-by-speaking), in English or
Arabic, without the internet.

It is written in Rust, C++ and QML, and uses the engine of [Ghostty](https://ghostty.org) to understand what
programs print. There are no accounts and no telemetry.

## Install

Seaglass is made for **KDE Plasma 6 on Wayland** and for **Windows 11**, on 64-bit Intel and AMD computers. Download the file for your system from the
[latest release](https://github.com/kutaibashi/seaglass/releases/latest), then:

**Ubuntu 26.04**

```sh
sudo apt install ./seaglass_0.5.0_amd64.deb
```

**Fedora 44 or 45**

```sh
sudo dnf install ./seaglass-0.5.0-1.fc45.x86_64.rpm       # or fc44
```

**Arch**

```sh
sudo pacman -U ./seaglass-0.5.0-1-x86_64.pkg.tar.zst
```

Arch renews its libraries all the time. If Seaglass no longer starts after an update, build it again: put
[PKGBUILD](packaging/arch/PKGBUILD) into an empty folder and run `makepkg -si` there.

**Windows 11**

Open `Seaglass-0.5.0-Windows-Setup.exe`. It installs Seaglass for you alone, without an administrator, and puts it into the Start
menu. The program is not signed, so Windows may warn you the first time: "More info", then "Run anyway". The Windows version is new
and has been tried on few computers.

`Seaglass-0.5.0-Windows.zip` is the same without an installer: unpack it where it can stay and open `seaglass.exe`.

On Linux it is then in the menu as "Seaglass". The [guide](docs/guide.md) explains how to make it your default terminal, and
[Build](#build) how to make the package yourself.

## Native Arabic support

A terminal is a grid that is filled from left to right, one letter in each box. Arabic joins its letters and runs the other
way, and all five terminals we compared either break its words apart or put its sentences in the wrong order. These are the
same lines in two of them and in Seaglass:

| Terminal | What it shows |
|---|---|
| **Ghostty** 1.4.0 | ![Ghostty: the letters stand apart and the words run backwards](docs/pictures/arabic-ghostty.webp) |
| **Konsole** 25.12.3 | ![Konsole: the letters join, but the parts of the sentences are in the wrong order](docs/pictures/arabic-konsole.webp) |
| **Seaglass** | ![Seaglass: joined letters, and sentences that begin on the right](docs/pictures/arabic-seaglass.webp) |

<sub>Default settings with IBM Plex Mono, 28 and 29 December 2026. You can try the [whole file](docs/pictures/arabic-sample.txt) yourself; [kitty, WezTerm and Rio](docs/arabic.md#how-other-terminals-show-the-same-file) were compared, too.</sub>

- **Sides.** Arabic sentences begin on the right, while commands, code, file lists, logs and diffs stay on the left. Seaglass
  looks at the whole sentence, so one that starts with an English word still goes to the right.
- **Mixed text.** File names, paths, links and numbers keep their order inside an Arabic sentence, and Arabic inside a command
  or in quotes stays in one piece.
- **Letters.** They join even where the colour changes in the middle of a word, and vowel marks sit where they belong. You can
  choose between IBM Plex Sans Arabic and Noto Naskh Arabic.
- **Tables.** Borders and columns never move, and each cell has its own side.
- **Editing.** The cursor stands where the next letter will appear, the arrow keys follow what you see, and a click puts the
  cursor into the middle of an Arabic word.
- **Shortcuts.** All of them work while the keyboard is set to Arabic, `Ctrl+C` included.
- **Copying.** You get the original text, letter for letter, and a warning if hidden signs in it turn text around.
- **Searching.** Typing احمد also finds أحمد, and vowel marks make no difference.
- **Programs.** Claude Code's messages, lists, tables and questions read correctly. So does Arabic in Vim, which sends its
  letters in a form that has to be put together again first.
- **Speaking.** You can [speak instead of typing](#type-by-speaking), in standard Arabic, without the internet.
- **Interface.** The window itself can be in Arabic, with everything mirrored. It follows the language of your desktop.

When Seaglass puts a paragraph on the wrong side, `Ctrl+Shift+X` moves it to the other one. [How Seaglass shows
Arabic](docs/arabic.md) has the exact rules, which may also help people who work on other terminals.

![The window in Arabic, mirrored, while a long Arabic message is written](docs/pictures/writing-ar.webp)

<div dir="rtl">

### بالعربية

تعرض Seaglass العربية كما تُقرأ: تتصل الحروف، وتبدأ الجمل من اليمين، وتبقى الأوامر والكود على اليسار. وإذا بدأت جملة عربية بكلمة إنكليزية مثل Claude أو Git ظهرت من اليمين أيضًا، لأن الجهة تتحدد من الجملة كلها.

تحافظ أسماء الملفات والمسارات والأرقام على ترتيبها داخل الجملة، ولا تتحرك حدود الجداول ولا أعمدتها. انقر وسط كلمة عربية فينتقل المؤشر إليها، واكتب «احمد» في البحث فتجد «أحمد» أيضًا. والنص الذي تنسخه هو النص الأصلي حرفًا حرفًا، مهما كان شكله على الشاشة.

ويمكنك أن تتكلم بدل أن تكتب: شغّل «الكتابة بالكلام» من الإعدادات، ثم اضغط زر الميكروفون وتكلم بالفصحى، فيظهر كلامك نصًا حيث كنت تكتب. يعمل ذلك على جهازك من دون إنترنت، ولا يُحفظ صوتك.

الواجهة نفسها متاحة بالعربية ومن اليمين إلى اليسار، وتتبع لغة سطح المكتب، والاختصارات كلها تعمل حين تكون لوحة المفاتيح على العربية. وإذا ظهرت فقرة في الجهة الخطأ، فاضغط `Ctrl+Shift+X` لتنقلها إلى الجهة الأخرى.

إن وجدت خطأً في عرض العربية، [فأخبرنا به](https://github.com/kutaibashi/seaglass/issues/new/choose) وأرفق النص نفسه مع صورة. ولك أن تكتب بالعربية.

</div>

## A closer look

### Sessions that need you

Each session shows the icon of the AI that works in it, the account it uses and its state. When one of them needs an answer
while you are looking elsewhere, the bar at the top turns amber, and a click takes you there. Seaglass recognises Claude Code,
Codex, Antigravity, Gemini, Copilot, OpenCode, Cursor and Qwen. It can also read the conversations of Claude Code, Codex and
Antigravity; the others show what they report to the terminal.

### Type by speaking

Press the microphone at the top of a session, or hold `Ctrl+Shift+Space`, and say what you want to type. The words show while
you speak and land where you were typing. Nothing is sent until you press `Enter`.

It understands English and Arabic and finds out which one you speak. English works best; of Arabic, it understands the standard
language (فصحى) better than dialects. Everything happens on your computer, without the internet, and what you say is not kept.
You turn it on in the settings, under "Text and language". So far it has been tried with a real microphone on Ubuntu only.

![Spoken words appear in a small box over the session, and the microphone button is at the top](docs/pictures/speaking.webp)

### New to terminals

People who have never used a terminal can turn on a line that explains what they type, what happened and what to do next. Commands
that delete things wait for a second word.

![A command is explained while it is typed](docs/pictures/beginners.webp)

### Changes beside the conversation

`Ctrl+Shift+G` shows what changed in the files. You can write notes on the lines and put all of them into your next message.

![What changed in the files, beside the session with Claude Code](docs/pictures/changes.webp)

### When Claude asks other AIs

Claude Code can ask Codex, Antigravity or another Claude for help, often in the background. The sidebar shows whom each
conversation called and how often. `Ctrl+Shift+A` lists the calls beside the session, and each opens as a conversation that you
can read while they still talk, and afterwards.

![The sidebar shows how often each conversation called Codex and Antigravity, and beside the session a call is read along while Codex works](docs/pictures/calls.webp)

### One search for everything

`Ctrl+Shift+P` looks through your sessions and projects, every saved conversation with Claude, Codex or Antigravity, the
commands you ran, the files of the project, the settings, and everything the window can do.

![A search that finds actions, conversations and commands](docs/pictures/found.webp)

### Day and night

The glass comes in smoke, blue and teal, and follows the desktop between day and night.

![Two sessions side by side, by day](docs/pictures/day.webp)

## All features

The optional ones are off until you turn them on in the settings. [`tests/features.txt`](tests/features.txt) names the
tests behind each of them.

<details open>
<summary><b>Arabic</b></summary>

- Arabic sentences begin on the right; commands, code, listings and logs on the left
- A wrapped sentence stays on one side, and does not jump while it arrives
- Lists of files, Git's output, tables and line numbers stay on the left
- File names, paths, numbers and code keep their order inside Arabic
- Arabic in quotes or in a command reads as one piece
- Joined letters across colours, bold and selection
- Natural blanks and signs from the Arabic font, no word cut at the edge while there is room
- Two Arabic fonts
- Hidden signs that turn text around are shown and do nothing
- Text from Vim is joined again
- The cursor, the arrow keys, the mouse and Backspace work on Arabic as you see it
- Selecting follows the reading order, and copying gives the original text
- Every shortcut works in the Arabic layout
- A program may order its text itself
- `Ctrl+Shift+X` moves a paragraph to the other side
- Search that ignores vowel marks and the forms of alef
- The whole interface in Arabic and English, mirrored, changed at once

</details>

<details open>
<summary><b>For beginners</b></summary>

All of it is optional. The first start asks what you came for and turns on what fits.

- A line below the session says what each part of a command means while you type it
- It also says whether something still runs, what an error means, why a password stays invisible, and how to leave Vim
- Many commands that can't be undone wait for a second word, with the number of files they would delete
- Deleting can become moving to the bin
- `Ctrl+C` copies what is selected and `Ctrl+V` pastes
- What Claude Code, Codex or Antigravity asks permission for is put in plain words
- Three steps to the first conversation with Claude Code: install, choose a folder, start
- Tasks in your own words, such as "unpack a zip file", in the search; the command goes to the prompt and never runs by itself
- Ten small lessons in a folder with made-up files
- The common commands in Arabic and English, the rare ones in English; whatever you know already is no longer explained

</details>

<details open>
<summary><b>Sessions and projects</b></summary>

- Projects are folders that hold the sessions started in them, with a colour if you like
- Sessions named after what runs in them, or by you
- The icon of the AI in each session, and its account or profile
- What ran, since when, and on which Git branch, below each name
- Up to four sessions side by side, with a line you can drag
- One session can take the whole place and give it back
- Drag to order, or drag a session onto another to see both
- Go to a session by its number, by direction, or in order; the numbers show while you hold the keys
- The sidebar hides by key, and by itself in small windows
- A closed session comes back with its place, output and draft
- A Claude account for each project
- Other programs can run a command in it (`seaglass -e COMMAND`), so it can be the default terminal
- A second start uses the open window
- Your servers from `~/.ssh/config` in the search, and a sign on each session that is on one *(optional)*
- The last printed line below each session *(optional)*
- A session in a window of its own *(optional)*
- A session that comes down from the upper edge with one key *(optional)*
- Programs in a session can open another one, show a page or tell you something *(optional)*

</details>

<details open>
<summary><b>States and alerts</b></summary>

- Every session shows whether it needs you, works, failed or finished
- The bar at the top turns amber and leads to the one that waits
- The desktop tells you about sessions out of sight, once, and takes the message back
- A question that nobody has looked at for three minutes is told once more, with a sound if you like
- The progress that a program reports, in the sidebar and above its session
- Messages from any program, if you can't see it and not too often
- A sign beside the clock that says who waits *(optional)*

</details>

<details open>
<summary><b>Nothing gets lost</b></summary>

- Sessions go on when the window closes or crashes
- Projects, sessions, places, names, drafts and the window come back after a restart
- Old output stands dimmed above the new prompt, for 14 days; it can be turned off for a project
- A conversation with Claude, Codex or Antigravity goes on with `Enter`, in its account and folder
- Other commands are offered again and never run by themselves
- Closing asks when something would stop, and names it
- Everything can be stopped at once
- Damaged data is put aside, and the window opens all the same
- Only you can read what is saved

</details>

<details open>
<summary><b>Claude Code</b></summary>

- A real text box for long messages (`Ctrl+Shift+E`), with drafts that stay
- Nothing is ever sent into a question, or while Claude works
- Pictures pasted or dropped into a message, and shown in the conversation
- Replies as a page (`Ctrl+Shift+L`) with real tables, and a copy button on code
- What you said stands on a band of its own
- What changed in the files (`Ctrl+Shift+G`), since the last commit or since the conversation began
- Changed code has the colours of its language, and looking at it runs nothing of the project
- Whom Claude called, such as Codex or Antigravity, and what they said to each other, live and later (`Ctrl+Shift+A`)
- Notes on changed lines that go into your message
- How much of the five-hour and weekly limits is used, for each account
- How full each conversation is, before Claude Code shortens it
- A list of everything you asked in a conversation (`Ctrl+Shift+M`)
- The computer stays awake during a reply
- Messages saved for all projects or for one
- Old conversations are found, read, and continued in their folder and account
- The answers below a question as rows to press *(optional)*
- It runs the real Claude Code, and never changes its files, its settings or its login

</details>

<details open>
<summary><b>Codex and Antigravity</b></summary>

- The title of the conversation and what was said last, in the sidebar
- The same text box for long messages (`Ctrl+Shift+E`), with pictures; nothing is ever sent into a question, or while they work
- Replies as a page (`Ctrl+Shift+L`), and the last one copied (`Ctrl+Shift+O`)
- A list of everything you asked (`Ctrl+Shift+M`)
- What changed in the files since the conversation began (`Ctrl+Shift+G`)
- Notes on changed lines that go into your message
- How much of the limits is used; for Codex also how full the conversation is
- The answers below a question as rows to press *(optional)*
- Old conversations are found, read and continued
- The computer stays awake during a reply
- It runs the real programs, and never changes their files, their settings or their login

</details>

<details open>
<summary><b>Finding</b></summary>

- One search for sessions, projects, actions, settings, conversations, commands and files (`Ctrl+Shift+P`)
- Beside the list, what the chosen one is and what you can do with it
- Settings changed right in the search
- A quick way to any session or project (`Ctrl+Shift+K`)
- Search in a session, with the number of hits, marks in the scroll bar and patterns (`Ctrl+Shift+F`)
- It also says which other sessions have the words
- A page with what you can go on with, while nothing is open

</details>

<details open>
<summary><b>Writing, selecting, copying</b></summary>

- A click puts the cursor into the command you are typing
- Type by speaking, in English or Arabic, with a button or a key. It works without the internet, and what you say stays on
  your computer *(optional)*
- `Ctrl+Shift+O` copies the last output, or Claude's last reply
- `Alt` and a drag select a rectangle, such as a column of a table
- The middle button pastes the selection, the right one opens a menu
- What you copy from Claude is whole paragraphs, without its margin and broken lines, and its tables go into a spreadsheet
- A paste that would run at once, hides something, or downloads and runs something is shown first
- A file dropped on a session gives its path, and Claude gets a dropped picture
- `Ctrl` and a click open links and files, at their line in your editor
- A link says where it leads, also when its text says something else
- Markdown files open as pages, and lead on to others and back
- Programs may write the clipboard, and never read it
- Commands saved with blanks to fill in
- What you select is copied at once *(optional)*
- Letters on paths and links, to copy or open them without the mouse *(optional)*
- A box with suggestions for writing commands *(optional)*
- After a common mistake, a line that says what could help *(optional)*
- Once you have done something the long way several times, a line tells you the key for it, once

</details>

<details open>
<summary><b>Output</b></summary>

- From command to command with `Ctrl+Shift+Up` and `Down`
- A sign beside a command that failed, and in the scroll bar, with its time and how long it took
- All of a session's text in a file or in your editor
- As many lines kept as you choose, with a bar to scroll through them
- The command stays above its long output *(optional)*
- Output folded by commands, showing only lines with your words *(optional)*

</details>

<details open>
<summary><b>The terminal itself</b></summary>

- True colour, bold, and underlines that are double, wavy, dotted or dashed
- Pictures in the terminal, over or under the text
- The arrows and borders of prompts and tables are drawn without gaps
- Every colour of every program is made readable on its background
- The mouse, the alternate screen and all keys for programs that use them
- 40 MB of output pass while typing beside it stays fast; a key is on the screen in under 8 ms (measured on the author's computer)
- Prompts, commands and results are known in Bash, without a change to your files

</details>

<details open>
<summary><b>Look and settings</b></summary>

- One piece of glass with the desktop's blur behind it, or solid if you prefer
- Smoke, blue and teal, by night and by day
- No system frame: the window moves, resizes from every edge and fills the screen by itself
- Text made bigger and smaller with a key
- Colours for sessions: ready ones, or those you have in Konsole
- Fonts, text size and room between lines
- Every shortcut can be changed
- Settings that can be searched, and a file that explains itself and counts when saved
- A copy of all settings can be saved and brought back, and everything can be as on the first day again
- A quiet card in the sidebar says when a newer version is out, and what is new in it. The command that installs it waits at
  the prompt for you
- After an update, the window restarts with one press, and your sessions go on
- The guide opens inside the program, and a problem is reported with the version and system filled in
- A screen reader such as Orca reads sessions in reading order

</details>

<details open>
<summary><b>AI helper</b></summary>

- Explains the last command or finds one for you *(optional)*
- It uses a model on your own computer, or the Claude API with your own key, which costs money for each question
- You see and can change what is sent. Nothing it says runs by itself

</details>

## Privacy

What Seaglass saves stays on your computer, readable only by you, in `~/.local/share/seaglass`
(`%LOCALAPPDATA%\seaglass` on Windows). Once a day it asks GitHub
whether there is a newer version. GitHub sees your internet address then, as with any page you open, and nothing about you or
your sessions. One switch turns that off, and nothing is ever installed by itself. Seaglass reports nothing. It reads what Claude Code, Codex and Antigravity save about their conversations, and never changes it. Claude Code and Antigravity themselves are asked how much of your limits is used, which can be turned off. Speech is understood on
your computer and never saved, and the microphone is on only from your press until you end it. The helper is the only
part that sends text anywhere, and only after you turned it on and pressed send.

## Build

```sh
sudo apt install build-essential cmake ninja-build qt6-base-dev qt6-declarative-dev qt6-l10n-tools \
    libkf6windowsystem-dev qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-shapes \
    qml6-module-qtquick-templates qml6-module-qtquick-layouts qml6-module-qtquick-dialogs \
    qml6-module-org-kde-layershell fonts-ibm-plex
```

Rust comes from [rustup](https://rustup.rs). Then, in the project's folder:

```sh
rustup toolchain install                    # once: the version named in rust-toolchain.toml
tools/get-zig.sh                            # once: the compiler for Ghostty's engine
cmake -B build -G Ninja                     # the first time, it also fetches what understands speech, 70 MB
cmake --build build
build/app/seaglass                          # try it without installing
cmake --build build --target package        # build/seaglass_0.5.0_amd64.deb
```

On Windows, `tools\windows\get.ps1 zig conpty fonts` and then `tools\windows\build.ps1 -Qt FOLDER-OF-QT` make the whole folder,
and the installer if Inno Setup 6 is there. It needs Visual Studio's C++ tools, Rust and Qt 6.10; [the workflow](.github/workflows/windows.yml) shows each step.

On Fedora, [the workflow](.github/workflows/fedora.yml) names the packages it is built with. The rest is the same, and the last
step makes an `.rpm`. On Arch, `makepkg -si` with [PKGBUILD](packaging/arch/PKGBUILD) does all of it.

[CONTRIBUTING.md](CONTRIBUTING.md) says how the code is laid out and how it is tested.

## Known limits

- It is used every day on Ubuntu 26.04 with KDE Plasma 6 on Wayland. On Fedora 44 and 45 and on Arch all tests pass and the window
  opens, but so far only on computers without a screen. Other Linux systems have not been tried.
- The Windows version is built and tested on Windows Server 2025, and has been used on Windows 11 only for a short time. The clear glass
  needs Windows 11 22H2 or newer. Windows 10 has not been tried.
- Prompts and commands are recognised in Bash, and in PowerShell on Windows. Zsh and Fish run, without the features that need this.
- The writing box and the answers to press are for Claude Code, Codex and Antigravity. They read the screen of these programs, which
  an update can change; then nothing is sent, and the box says so. A command that isn't shown whole is not explained. Gemini,
  Copilot, OpenCode, Cursor and Qwen only show what they report to the terminal, and that was tested with stand-ins.
- Conversations with Codex and Antigravity were tried with Codex 0.180 and Antigravity 1.6 on Linux. Both may change how they save
  them. Which one runs in a session is known after your first message; where it is not certain, Seaglass shows none. Codex in a
  folder of its own (`CODEX_HOME`) is known in its session, but the search does not look there.
- Calls to other AIs are found by looking at running programs every two seconds. Shorter ones, and those made while Seaglass was
  closed, are looked for in what the programs saved, and only counted where it is certain who made them. So the numbers can be
  too low. A helper that stays and works for several conversations is only counted for what it is asked right after its start.
- Pictures in a message to Codex or Antigravity were tried on Linux only.
- On Windows, a call to Codex or Antigravity is seen while it runs only once that program runs a command itself. Others are found
  later. This was tested there with stand-ins only.
- Seaglass is young. Please [report](https://github.com/kutaibashi/seaglass/issues) what goes wrong, especially with Arabic.

## Licence

You may use Seaglass for anything, at work too. You may change it, fork it and give it to others, under two conditions:

- **It may not be sold.** That includes a changed version, and any product or service whose value comes mainly from Seaglass.
- **Its author must be credited.** Every copy and fork keeps the [NOTICE](NOTICE) with this line:
  *Based on Seaglass by Kutaiba Shikhani, https://github.com/kutaibashi/seaglass*

This is the [Apache License 2.0 with the Commons Clause](LICENSE). The source is public and free to change, but because
selling is not allowed, it is called "source-available" and not "open source" in the sense of the Open Source Initiative.

## Thanks

To [Ghostty](https://ghostty.org) for its engine, to IBM for [Plex](https://github.com/IBM/plex) with its Arabic, to
[KDE](https://kde.org) and [Qt](https://www.qt.io), to [Lobe Icons](https://github.com/lobehub/lobe-icons),
and to [TinyASR](https://github.com/dkaraush/tinyasr), which understands speech.

Seaglass is made by [Kutaiba Shikhani](https://github.com/kutaibashi). It is not connected to Anthropic, OpenAI, Google or
the other companies whose programs it shows.

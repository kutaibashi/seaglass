# How Seaglass shows Arabic

A terminal is a grid of boxes, filled from left to right. Arabic runs from right to left, joins its letters, and is full of
English words and file names when people talk about computers. This page says how Seaglass decides what goes where. The code is
in [`crates/arabic`](../crates/arabic), which knows nothing about windows or programs and can be read on its own.

The most important rule: **only the drawing changes.** What a program sent is kept as it came. Copying, searching and clicking
use those letters. The one exception is Vim, which sends Arabic in fixed shapes; they are turned back into ordinary letters.

## 1. First the places, then the letters

Before it looks at letters, Seaglass splits the screen into regions, and lines and borders never move:

- A cell of a table or a box with drawn borders is a region. So is a cell between the `|` of a Markdown or MySQL table.
- Line numbers, the `+` and `-` of a diff, and the lines of a tree stay at the left.
- Two or more blanks between texts separate columns.
- Signs that begin a paragraph, such as `●`, `❯`, `-` or `1.`, belong to it and go to the right with it.

This is done in full-screen programs, too, because Claude Code is one.

## 2. Paragraphs, not lines

Rows that wrapped are one paragraph and stand on one side. If the program wrapped the text itself, rows in the same region
are joined when the first word of the lower one would not have fitted above it.

While text still arrives, a paragraph does not jump back and forth.

## 3. Which side

Words are counted, not letters. Signs, numbers, file names, paths, links and code in backticks are left out, or one long path
would push an Arabic sentence to the left.

1. **Left**, whatever the words: commands, code, lists of files, logs and diffs. Also a line whose only Arabic is in quotes,
   such as `title = "الملف قديم"`, or in a comment at its end.
2. **Right**, when the first counted word is Arabic and at least a quarter of them are.
3. **Right**, when at least two words, and at least 40% of them, are Arabic. So *Claude أصلح الملفين* is on the right.
4. **Left** for all the rest.

`Ctrl+Shift+X` moves the paragraph under the mouse to the other side when this guesses wrong.

## 4. Inside a line

- In a line on the left, each piece of Arabic is kept together, and quoted text is one piece.
- In a line on the right, file names, paths, links, commands in backticks and numbers keep their order.
- Hidden signs that turn text around (as in "Trojan Source") are shown as small badges and do nothing.

On Windows, Claude Code turns Arabic around itself, because the terminals there show letters in the order they come. Seaglass
turns it back first. A few short lines that mix one or two Arabic and Latin words look the same in both orders; there it goes by
the cursor while you type, and by the longer part otherwise.

## 5. Drawing

- Whole words are shaped at once, so a new colour in the middle of a word does not break it.
- Sentences flow with the natural blanks of the Arabic font instead of one letter in each box. If a line would be too long,
  the blanks become narrower first. If that isn't enough, it goes back onto the grid.
- A word that a program or a narrow window cut at the edge is drawn whole while the row has room.
- In a command you type, Arabic has its natural blanks as well, and what stands behind it moves closer. If a word of such a
  command is cut at the edge, all of it is drawn in the next row, as in any text. This needs a shell that marks its prompt, as
  Seaglass has Bash and PowerShell do. In lines that a program printed it is the same up to the
  next column: two blanks, a bar or a border. Where a compiler points at a letter from the row below, every letter keeps its box.
- Borders are drawn by Seaglass, so that they meet without gaps.

## 6. Keyboard, mouse and copying

- The left and right keys are swapped at a prompt when the paragraph begins on the right, so that they follow what you see. A
  setting turns this off.
- Shortcuts go by the place of the key, not by the letter it writes.
- A click, a selection and the cursor use the very layout that was drawn, so they never disagree with it.
- A selection follows the order of reading. It may look split on the screen, and is one piece of text.

## 7. Programs that do it themselves

A program that orders its own Arabic sends `CSI 8 l`, from the
[proposal of freedesktop.org's terminal group](https://terminal-wg.pages.freedesktop.org/bidi/). Its session is then drawn as
it comes. `CSI 8 h` turns the help on again.

## How other terminals show the same file

[`arabic-sample.txt`](pictures/arabic-sample.txt) was shown in each of them on 28 December 2026, in its default settings (in
WezTerm with `bidi_enabled`), with IBM Plex Mono and without a graphics card. A newer version may do better, so please try it
yourself.

| Terminal | What came out |
|---|---|
| Konsole 25.12.3 | Letters join. Mixed sentences are in the wrong order, lam-alef splits, brackets face the wrong way |
| kitty 0.51.1 | Letters join. The words run backwards |
| WezTerm (nightly) | The order is mostly right. Letters vanish in words with vowel marks |
| Ghostty 1.4.0 | The words run backwards, with gaps inside them |
| Rio 0.6.0 | The words run backwards, and letters don't join |

Seaglass uses Ghostty's engine to understand what programs send, and does the drawing itself.

## If you find a mistake

Please [open an issue](https://github.com/kutaibashi/seaglass/issues/new/choose) with **the text itself**, copied from the
terminal, and a picture. The text matters most: it becomes a test, and the mistake can't come back. The tests are in
[`crates/arabic/tests`](../crates/arabic/tests), and 64 of them were written before the first line of code.

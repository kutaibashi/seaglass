// A window in the middle of a working day, for pictures: projects, sessions in
// every state, and Arabic text. Run by tools/hidden-screen.sh with -p.
//
//   scene [english] [first] [split] [small] [question] [menu] [palette] [found] [writing] [reading]
//         [calls] [call] [peek] [away] [folded] [moving] [group0 to group7] [newer] [fresh] [messages] [servers]
//         [type=WORDS] [tab=TIMES] [down=TIMES] [grab=PICTURE]

#include <QGuiApplication>
#include <QProcess>
#include <QTimer>

#include "desk.h"
#include "recording.h"
#include "scene_calls.h"
#include "interface.h"

namespace {

/// Each session that begins plays the next part.
constexpr const char *Play = R"(case ${0##*/} in claude|codex|agy) n=$1 ;; ssh) printf 'me@web:~$ '; sleep 600 ;; esac
if [ -z "$n" ]; then
    n=$(($(cat "$SCENE/turn" 2>/dev/null || echo 0) + 1))
    echo $n > "$SCENE/turn"
    # Claude Code is found by its name and by the file it keeps.
    case $n in 1|4) ai=claude account=.claude ;; 3) ai=claude account=.claude-work ;; 6) ai=codex ;; 7) ai=agy ;; esac
    if [ -n "$ai" ]; then
        cp "$0" "$SCENE/$ai"
        printf '\033]133;C;cmdline_url=%s\033\\' $ai
        CLAUDE_CONFIG_DIR=$SCENE/$account exec "$SCENE/$ai" $n
    fi
fi
say() { printf '\033]7501;state=%s:app=claude-code\033\\' "$1"; }
claude() {
    mkdir -p "$CLAUDE_CONFIG_DIR/sessions"
    began=$(cut -d ' ' -f 22 /proc/$$/stat)
    printf '{"sessionId":"00000000-0000-4000-8000-0000000000a%s","cwd":"%s","procStart":"%s","status":"%s"}' \
        "$n" "$PWD" "$began" "$2" > "$CLAUDE_CONFIG_DIR/sessions/$$.json"
    printf '\033]2;✳ %s\033\\' "$1"
}
# What the person said, as Claude Code shows it.
own() { printf '\033[48;2;50;50;50;38;2;168;168;168m❯ \033[38;2;255;255;255m%s\033[K\033[m\n\n' "$1"; }
stty -echo
case $n in
1) claude 'الأسماء المقلوبة' waiting
   own 'أسماء الملفات تظهر مقلوبة داخل الفقرات العربية. أصلحها من فضلك.'
   printf '● \033[1mRead\033[0m(src/components/ArticleBody.astro)\n  ⎿  Read 96 lines\n\n'
   printf '● وجدت السبب. المكوّن ArticleBody.astro يضع اسم الملف داخل الفقرة من دون أن يعزل اتجاهه، فتنتقل النقطة والشرطة إلى غير موضعهما.\n\n'
   printf '● \033[1mUpdate\033[0m(src/components/ArticleBody.astro)\n'
   printf '\033[48;2;122;41;54m  42 - <code>{file.name}</code>          \033[0m\n\033[48;2;34;92;43m  42 + <code dir="ltr">{file.name}</code>\033[0m\n\n'
   printf 'Do you want to make this edit to \033[1mArticleBody.astro\033[0m?\n\033[36m❯ 1. Yes\033[0m\n  2. Yes, allow all edits during this session\n  3. No\n'
   sleep 2; say blocked ;;
2) printf '\033]133;A\033\\$ \033]133;B\033\\ssh staging\n\033]133;C\033\\ssh: connect to host staging port 22: Connection timed out\n\033]133;D;255\033\\\033]133;A\033\\$ \033]133;B\033\\' ;;
3) claude 'CSV export for the tide report' busy
   own 'add CSV export to the tide report'
   printf '● \033[1mBash\033[0m(cargo test export)\n  ⎿  Compiling harbor v0.9.2\n     Running 14 tests\n\n\033[36m✻ Checking column order… (6m 12s)\033[0m\n'
   say working ;;
4) claude 'ملاحظات الإصدار 0.9' idle; say working; sleep "${LATER:-1}"; say done
   printf '● أصلحت الملفين، ونجحت الاختبارات كلها.\n\n❯ ' ;;
6) printf '\033]2;⠹ Notes\033\\' ;;
7) printf '\033]2;Antigravity\033\\' ;;
*) printf '$ '
   if [ -e "$SCENE/.ssh/config" ]; then
       cp "$0" "$SCENE/ssh"
       printf '\033]133;C;cmdline_url=ssh%%20web\033\\'
       exec "$SCENE/ssh"
   fi ;;
esac
# In a group of its own, so that closing the window asks about it.
[ -z "$BUSY" ] || set -m
sleep 600
)";

/// Answers how much of the limits is used.
constexpr const char *Limits = R"sh(#!/bin/sh
[ "$2" = /usage ] || exit 0
case $CLAUDE_CONFIG_DIR in
    *-work) five=31 week=62 ;;
    *) five=43 week=71 ;;
esac
echo "Current session: $five% used · resets Dec 29, 8pm (Asia/Damascus)"
echo "Current week (all models): $week% used · resets Jan 2, 8pm (Asia/Damascus)"
)sh";

/// A reply with everything a page can hold.
constexpr const char *Reply = R"(## ما الذي تغيّر

أصلحت أسماء الملفات في `ArticleBody.astro`، ونجحت الاختبارات كلها (14 اختبارًا). الشرح في [دليل اتجاه النص](https://www.w3.org/International/articles/inline-bidi-markup/).

| الملف | التغيير | الحال |
|---|---|---:|
| `src/components/ArticleBody.astro` | عزل اتجاه الاسم | **تم** |
| `src/styles/article.css` | حذف قاعدة قديمة | تم |

```diff
- <code>{file.name}</code>
+ <code dir="ltr">{file.name}</code>
```

- شغّلت `npm test` قبل التعديل وبعده.
- بقي أمر واحد:
  1. مراجعة العناوين في الصفحة الرئيسية.
  2. حذف الملف `old.css`.

> The heading component still needs the same fix.

Everything else stayed as it was.)";

/// The same day in English.
constexpr const char *EnglishReply = R"(## What changed

File names stay on one line in `ArticleBody.astro`, and all 14 tests pass. The [guide to line breaks](https://www.w3.org/International/articles/typography/linebreak) explains why.

| File | Change | State |
|---|---|---:|
| `src/components/ArticleBody.astro` | A class for names | **done** |
| `src/styles/article.css` | An old rule removed | done |

```diff
- <code>{file.name}</code>
+ <code class="name">{file.name}</code>
```

- I ran `npm test` before and after.
- One thing is left:
  1. Look at the headings on the front page.
  2. Delete `old.css`.

> The heading component still needs the same fix.

Everything else stayed as it was.)";

QByteArray inEnglish(QByteArray text)
{
    // What contains another one stands before it.
    constexpr std::pair<const char *, const char *> Words[] = {
        {Reply, EnglishReply},
        {"أسماء الملفات تظهر مقلوبة داخل الفقرات العربية. أصلحها من فضلك.", "Some file names break in two. Please fix that."},
        {"وجدت السبب. المكوّن ArticleBody.astro يضع اسم الملف داخل الفقرة من دون أن يعزل اتجاهه، فتنتقل النقطة والشرطة إلى غير موضعهما.",
         "Found it. ArticleBody.astro treats the name like\n  any other word, so a browser may break it at a\n  hyphen."},
        {"أسماء الملفات تظهر مقلوبة في المقالات", "File names break in two"},
        {"عزلت اسم الملف عن الفقرة العربية، فعادت النقطة إلى موضعها.", "The name of a file stays on one line now."},
        {"Astro يبني الصفحات ببطء", "Astro builds the pages slowly"},
        {"السبب ضغط الصور. نقلته إلى خطوة مستقلة، وحُفظت الملفات الناتجة.", "The pictures took the time. They have a step of their own now, and each file is kept."},
        {"أضفت الملف CHANGELOG.md إلى المستودع.", "I added the file CHANGELOG.md."},
        {"أصلحت الملفين، ونجحت الاختبارات كلها.", "Both files are fixed, and all tests pass."},
        {"أسماء الملفات تبقى من اليسار", "Names of files stay on one line"},
        {"الأسماء المقلوبة", "Broken file names"},
        {"ملاحظات الإصدار 0.9", "Release notes 0.9"},
        {"mv تقرير.pdf ملفات/", "mv report.pdf files/"},
        {"</code>          ", "</code>             "},
        {"dir=\"ltr\"", "class=\"name\""},
        {"'\\u2068' + name + '\\u2069'; // both ends", "name.replaceAll('-', '\\u2011'); // no break"},
        {"موقعي", "Website"},
        {"ملف", "file"},
    };
    for (const auto &[arabic, english] : Words)
        text.replace(arabic, english);
    return text;
}

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    prepareInterface(app, QLocale::system());
    QFile chosen(qEnvironmentVariable("XDG_CONFIG_HOME") + QStringLiteral("/seaglass/settings.toml"));
    const QByteArray settings = chosen.open(QFile::ReadOnly) ? chosen.readAll() : QByteArray();
    const QStringList wishes = QGuiApplication::arguments();
    const auto told = [english = wishes.contains(QStringLiteral("english"))](const QByteArray &text) {
        return english ? inEnglish(text) : text;
    };
    const Home home(told(Play).constData());
    home.write("config/seaglass/settings.toml", settings);
    qputenv("SCENE", home.path("home").toUtf8());
    home.write("home/bin/claude", Limits);
    QFile::setPermissions(home.path("home/bin/claude"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    if (wishes.contains(QStringLiteral("question")))
        qputenv("BUSY", "1");
    // One goes on until nobody looks at it.
    if (wishes.contains(QStringLiteral("away"))) {
        qputenv("SEAGLASS_TEST_AWAY", "1500");
        qputenv("LATER", "3");
    }
    const auto talk = [&](char number, const char *folder, const char *asked, const char *said) {
        const QByteArray id = QByteArray("00000000-0000-4000-8000-00000000000") + number;
        saveTalk(home, number % 2 == 0 ? ".claude" : ".claude-work", id.constData(), told(folder), told(asked), told(said));
    };
    talk('1', "/home/me/موقعي", "أسماء الملفات تظهر مقلوبة في المقالات", "عزلت اسم الملف عن الفقرة العربية، فعادت النقطة إلى موضعها.");
    talk('2', "/home/me/Harbor", "add CSV export to the tide report", "The export has one row for each page.");
    talk('3', "/home/me/موقعي", "Astro يبني الصفحات ببطء", "السبب ضغط الصور. نقلته إلى خطوة مستقلة، وحُفظت الملفات الناتجة.");
    talk('4', "/home/me/Notes", "write the release notes", "أضفت الملف CHANGELOG.md إلى المستودع.");
    home.write("home/.bash_history", told("git push --follow-tags\ncargo test export\nnpm run build\nmv تقرير.pdf ملفات/\n"));
    const QByteArray site = told("موقعي");
    // What was said in those that are open, and what is done or asked now.
    const auto open = [&](char number, const char *account, const char *asked, const char *said, const char *step) {
        const QByteArray id = QByteArray("00000000-0000-4000-8000-0000000000a") + number;
        saveTalk(home, account, id.constData(), "/home/me", told(asked), told(said));
        const QByteArray name = QByteArray("home/") + account + "/projects/x/" + id + ".jsonl";
        const QByteArray begun = step ? QByteArray(R"({"type":"assistant","message":{"content":[{"type":"tool_use","id":"s",)") + step + "}]}}\n" : QByteArray();
        home.write(name.constData(), home.read(name.constData()) + begun);
    };
    open('1', ".claude", "أسماء الملفات تظهر مقلوبة داخل الفقرات العربية. أصلحها من فضلك.", "وجدت السبب.",
         R"("name":"Edit","input":{"file_path":"/home/me/ArticleBody.astro"})");
    open('3', ".claude-work", "add CSV export to the tide report", "The columns come first.",
         R"("name":"Bash","input":{"command":"cargo test export","description":"Checking column order"})");
    open('4', ".claude", "write the release notes", "أصلحت الملفين، ونجحت الاختبارات كلها.", nullptr);
    if (!wishes.contains(QStringLiteral("palette")) && !wishes.contains(QStringLiteral("found"))) {
        // Those that are not open belong to the projects here.
        talk('1', home.path(site.constData()).toUtf8(), "أسماء الملفات تظهر مقلوبة في المقالات", "عزلت اسم الملف عن الفقرة العربية، فعادت النقطة إلى موضعها.");
        talk('2', home.path("Harbor").toUtf8(), "add CSV export to the tide report", "The export has one row for each page.");
        talk('3', home.path(site.constData()).toUtf8(), "Astro يبني الصفحات ببطء", "السبب ضغط الصور. نقلته إلى خطوة مستقلة، وحُفظت الملفات الناتجة.");
        talk('4', home.path("Notes").toUtf8(), "write the release notes", "أضفت الملف CHANGELOG.md إلى المستودع.");
    }
    if (wishes.contains(QStringLiteral("servers")))
        home.write("home/.ssh/config", "Host web\n  HostName web.example.org\n  User me\nHost staging\n  HostName staging.example.org\nHost backup\n  HostName 10.0.0.7\n  User root\n");
    if (wishes.contains(QStringLiteral("moving")))
        home.write("config/kdeglobals", "[KDE]\nAnimationDurationFactor=1\n");
    // As if GitHub had told it this morning.
    if (wishes.contains(QStringLiteral("newer")))
        home.write("data/seaglass/updates.json", "{\"seen\":\"" APP_VERSION "\",\"asked\":" + QByteArray::number(QDateTime::currentSecsSinceEpoch() - 7200)
                       + ",\"newest\":\"0.6.0\",\"news\":\"- Tides\"}");
    if (wishes.contains(QStringLiteral("fresh")))
        home.write("data/seaglass/updates.json", "{\"seen\":\"0.2.2\"}");
    if (wishes.contains(QStringLiteral("calls")) || wishes.contains(QStringLiteral("call")))
        SceneCalls(home, wishes.contains(QStringLiteral("english"))).save();
    if (wishes.contains(QStringLiteral("others")))
        SceneCalls(home, wishes.contains(QStringLiteral("english"))).chats();
    if (wishes.contains(QStringLiteral("own")))
        SceneCalls(home, wishes.contains(QStringLiteral("english"))).goOn();
    const Desk desk;
    if (wishes.contains(QStringLiteral("small")) || wishes.contains(QStringLiteral("narrow")))
        desk.window->resize(1000, 700);
    else if (wishes.join(u' ').contains(QStringLiteral("grab=")))
        desk.window->resize(1720, 1000);
    else
        desk.window->showMaximized();
    Workspace &work = *desk.workspace;
    const int stray = work.focused();
    const auto add = [&](const QByteArray &name, const char *branch) {
        const QString folder = home.folder(name);
        QProcess::execute(QStringLiteral("git"), {QStringLiteral("init"), QStringLiteral("-q"), QStringLiteral("-b"), QString::fromLatin1(branch), folder});
        work.addProject(QUrl::fromLocalFile(folder));
        QTest::qWait(400);
        return work.focused();
    };
    // Files that are committed and then changed, as Claude would.
    const auto keep = [&](const QByteArray &name, const QByteArray &before, const QByteArray &after) {
        const QString folder = home.folder(name);
        const auto git = [&](const QStringList &words) {
            QProcess::execute(QStringLiteral("git"), QStringList{QStringLiteral("-C"), folder, QStringLiteral("-c"), QStringLiteral("user.name=me"), QStringLiteral("-c"), QStringLiteral("user.email=me@example.org")} + words);
        };
        QFile page(folder + QStringLiteral("/ArticleBody.astro"));
        const auto write = [&](const QByteArray &text) {
            if (page.open(QFile::WriteOnly))
                page.write(text);
            page.close();
        };
        git({QStringLiteral("init"), QStringLiteral("-q")});
        write(before);
        git({QStringLiteral("add"), QStringLiteral("-A")});
        git({QStringLiteral("commit"), QStringLiteral("-qm"), QStringLiteral("x")});
        write(after);
    };
    // The first one began by itself; it goes, and its part is played again.
    work.close(stray);
    home.write("home/turn", "0");
    keep(site, "<p>\n<code>{file.name}</code>\n</p>\n", told("<p>\n<code dir=\"ltr\">{file.name}</code>\n</p>\n"));
    if (wishes.contains(QStringLiteral("changes"))) {
        home.write(site + "/src/names.ts", told("// أسماء الملفات تبقى من اليسار\nexport const LONGEST = 96;\n\n"
                                         "export function isolated(name: string): string {\n    if (name.length > LONGEST)\n"
                                         "        return `${name.slice(0, LONGEST)}...`;\n    return '\\u2068' + name + '\\u2069'; // both ends\n}\n"));
        home.write(site + "/tools/check.py", "import sys\n\nfor line in sys.stdin:\n    print(line.strip(), 42)\n");
    }
    const int claude = add(site, "fix/names");
    const auto again = [&] {
        for (const RowsModel::Row &row : work.rows()->rows()) {
            if (row.id == work.focused() && row.kind == RowsModel::Kind::Session)
                return work.openIn(row.project);
        }
    };
    again();
    QTest::qWait(400);
    add("Harbor", "csv-export");
    again();
    QTest::qWait(1500);
    const int last = work.focused();
    add("Notes", "main");
    again();
    QTest::qWait(400);
    again();
    QTest::qWait(400);
    for (int colour = 5; const RowsModel::Row &row : std::vector(work.rows()->rows())) {
        if (row.kind == RowsModel::Kind::Project)
            work.setColour(row.id, colour--);
    }
    work.showAlone(claude);
    work.show(claude);
    // What was said in the one that is done.
    constexpr const char *Done = "00000000-0000-4000-8000-0000000000a4";
    if (wishes.contains(QStringLiteral("away")) || wishes.contains(QStringLiteral("peek"))) {
        QTest::qWait(1500);
        saveTalk(home, ".claude", Done, "/home/me/Harbor", told("اكتب ملاحظات الإصدار 0.9 من آخر التعديلات في المستودع"),
                 told("أصلحت الملفين، ونجحت الاختبارات كلها.\\n\\nهل أنشر الإصدار الآن، أم تراجع الملاحظات أولًا؟"));
        const QByteArray name = QByteArray("home/.claude/projects/x/") + Done + ".jsonl";
        QByteArray lines = home.read(name.constData());
        for (const char *file : {"CHANGELOG.md", "README.md"})
            lines += QByteArray(R"({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"/home/me/)") + file + "\"}}]}}\n";
        home.write(name.constData(), lines);
    }
    if (wishes.contains(QStringLiteral("folded"))) {
        for (const RowsModel::Row &row : std::vector(work.rows()->rows())) {
            if (row.kind == RowsModel::Kind::Project && row.id != work.projectNumberOf(last))
                work.setFolded(row.id, true);
        }
        work.setSidebarWidth(330);
        work.show(last);
    }
    if (wishes.contains(QStringLiteral("away")))
        work.show(last);
    if (wishes.contains(QStringLiteral("peek")))
        QTest::mouseMove(desk.window, Desk::centre(desk.row(last)));
    if (wishes.contains(QStringLiteral("split")))
        work.showBeside(last, claude);
    if (wishes.contains(QStringLiteral("three")))
        work.act(Workspace::Act::Split);
    if (wishes.contains(QStringLiteral("small")))
        desk.press(KeyB, Both);
    if (wishes.contains(QStringLiteral("question")))
        desk.window->close();
    if (wishes.contains(QStringLiteral("reading"))) {
        const QByteArray reply = told(Reply).replace('"', "\\\"").replace('\n', "\\n");
        const char *id = "00000000-0000-4000-8000-000000000009";
        saveTalk(home, ".claude", id, home.path("home").toUtf8(), told("أسماء الملفات تظهر مقلوبة داخل الفقرات العربية. أصلحها من فضلك."), reply);
        QMetaObject::invokeMethod(desk.item("reading"), "showTalk", 0,
                                  Talk{QStringLiteral("claude"), home.path("home/.claude"), QString::fromLatin1(id), home.path("home")});
    }
    if (wishes.contains(QStringLiteral("calls")) || wishes.contains(QStringLiteral("call"))) {
        desk.press(30, Both);
        QTest::qWait(500);
        if (wishes.contains(QStringLiteral("call")))
            desk.click(desk.all("callRow").value(wishes.contains(QStringLiteral("own")) ? 2 : wishes.contains(QStringLiteral("failed")) ? 1 : 0));
        QTest::qWait(300);
    }
    if (wishes.contains(QStringLiteral("first"))) {
        while (work.focused() > 0)
            work.close(work.focused());
    }
    if (wishes.contains(QStringLiteral("narrow")))
        desk.window->resize(640, 900);
    if (wishes.contains(QStringLiteral("settings")))
        desk.press(51, Both);
    if (wishes.contains(QStringLiteral("advanced")))
        desk.click(desk.withId("groupName", 5));
    if (wishes.contains(QStringLiteral("shortcuts")))
        desk.click(desk.withId("groupName", 6));
    for (int group = 0; group < 8; ++group) {
        if (!wishes.contains(QStringLiteral("group%1").arg(group)))
            continue;
        desk.press(51, Both);
        desk.click(desk.withId("groupName", group));
    }
    if (wishes.contains(QStringLiteral("menu")))
        desk.click(desk.row(last), Qt::RightButton);
    if (wishes.contains(QStringLiteral("palette")) || wishes.contains(QStringLiteral("found")))
        desk.press(25, Both);
    if (wishes.contains(QStringLiteral("changes")))
        desk.press(34, Both);
    if (wishes.contains(QStringLiteral("find")))
        desk.press(33, Both);
    if (wishes.contains(QStringLiteral("writing"))) {
        desk.press(18, Both);
        const QString text = QStringLiteral("راجع الملف src/components/ArticleBody.astro من فضلك، فأسماء الملفات ما زالت تظهر مقلوبة في العناوين.\n\n"
                                            "Qt تعرض النص صحيحًا، فالمشكلة في الصفحة نفسها.\nnpm run build -- --verbose\nثم شغّل الاختبارات.");
        for (const QChar letter : text)
            desk.press(letter == u'\n' ? KeyEnter : 0, {}, letter == u'\n' ? Qt::Key_Return : Qt::Key_unknown, letter == u'\n' ? QStringLiteral("\r") : QString(letter));
    }
    if (wishes.contains(QStringLiteral("found")) || wishes.contains(QStringLiteral("find"))) {
        for (const QChar letter : QString::fromUtf8(told("ملف")))
            desk.press(0, {}, Qt::Key_unknown, letter);
    }
    if (wishes.contains(QStringLiteral("messages")))
        desk.press(50, Both);
    // What is done in the search, one after the other.
    for (const QString &wish : wishes) {
        const QString word = wish.section(u'=', 1);
        if (wish.startsWith(QStringLiteral("type="))) {
            for (const QChar letter : word)
                desk.press(0, {}, Qt::Key_unknown, letter == u'_' ? QStringLiteral(" ") : QString(letter));
            QTest::qWait(700);
        }
        for (int time = 0; wish.startsWith(QStringLiteral("tab=")) && time < word.toInt(); ++time)
            desk.press(23, {}, Qt::Key_Tab);
        for (int time = 0; wish.startsWith(QStringLiteral("down=")) && time < word.toInt(); ++time)
            desk.press(116, {}, Qt::Key_Down);
    }
    // What is said here comes from a recording.
    for (const char *language : {"english", "arabic"}) {
        if (!wishes.contains(QStringLiteral("speak=") + QLatin1StringView(language)))
            continue;
        Voice::source = [sound = recorded((QByteArray(language) + ".wav").constData())] { return std::make_unique<Recording>(sound); };
        desk.press(57, Both, Qt::Key_Space);
    }
    // The window alone, where no desktop can be photographed.
    for (const QString &wish : wishes) {
        if (!wish.startsWith(QStringLiteral("grab=")))
            continue;
        QTest::qWait(1500);
        return desk.window->grabWindow().save(wish.section(u'=', 1)) ? 0 : 1;
    }
    return QGuiApplication::exec();
}

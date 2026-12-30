#include "inside.h"

#include "one_window.h"
#include "workspace.h"

namespace {

QString name()
{
    return OneWindow::name() + QStringLiteral(".Inside");
}

const QString WishKey = QStringLiteral("wish");
const QString TextKey = QStringLiteral("text");
const QString LineKey = QStringLiteral("line");
const QString AnswerKey = QStringLiteral("answer");

} // namespace

Inside::Inside(QObject *parent)
    : QObject(parent)
    , m_pipe(name(), [this](const QJsonObject &question, uint process) {
        const Answer said = answer(question.value(WishKey).toInt(-1), question.value(TextKey).toString(),
                                   question.value(LineKey).toString(), process);
        return QJsonObject{{AnswerKey, static_cast<int>(said)}};
    })
{
    m_pipe.listen();
}

Inside::Answer Inside::ask(Wish wish, const QString &text, const QString &line)
{
    const auto answer = Pipe::ask(name(), {{WishKey, static_cast<int>(wish)}, {TextKey, text}, {LineKey, line}}, false);
    const int number = answer ? answer->value(AnswerKey).toInt(-1) : -1;
    const bool known = number >= 0 && number < static_cast<int>(Answer::Nobody);
    return known ? static_cast<Answer>(number) : Answer::Nobody;
}

Inside::Answer Inside::answer(int wish, const QString &text, const QString &line, uint process)
{
    if (!m_workspace || wish < 0 || wish > static_cast<int>(Wish::Say))
        return Answer::Wrong;
    // Whoever asks waits meanwhile, so the number can't be another program's.
    return m_workspace->askedFromInside(process, static_cast<Wish>(wish), text, line);
}

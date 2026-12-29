#include "interface.h"

#include <QFont>
#include <QGuiApplication>
#include <QTranslator>

namespace {

struct Speech
{
    QLocale system;
    /// Nothing before the first words are loaded.
    std::optional<QLocale::Language> now;
    /// Without them it is English, which is what stands in the code.
    QTranslator *arabic = nullptr;
};

Speech &speech()
{
    static Speech speech;
    return speech;
}

} // namespace

void prepareInterface(QGuiApplication &app, const QLocale &system)
{
    QFont font;
    font.setFamilies(QStringList(QStringLiteral("IBM Plex Sans")) + arabicFamilies(false));
    font.setPixelSize(17);
    QGuiApplication::setFont(font);

    prepareWords(app, system);
}

void prepareWords(QCoreApplication &app, const QLocale &system)
{
    if (!speech().arabic) {
        speech().arabic = new QTranslator(&app);
        if (!speech().arabic->load(QStringLiteral(":/words/terminal_ar.qm")))
            qWarning("The Arabic words are missing.");
    }
    speech().system = system;
    speak({});
}

bool speak(std::optional<QLocale::Language> chosen)
{
    auto &[system, now, arabic] = speech();
    if (!arabic)
        return false;
    const QLocale::Language language = chosen ? *chosen : firstKnown(system.uiLanguages());
    if (language == now)
        return false;
    now = language;
    if (language == QLocale::Arabic)
        QCoreApplication::installTranslator(arabic);
    else
        QCoreApplication::removeTranslator(arabic);
    // Without a window there are words, but no sides.
    if (qobject_cast<QGuiApplication *>(QCoreApplication::instance()))
        QGuiApplication::setLayoutDirection(language == QLocale::Arabic ? Qt::RightToLeft : Qt::LeftToRight);
    return true;
}

QLocale::Language firstKnown(const QStringList &languages)
{
    for (const QString &name : languages) {
        const QLocale::Language language = QLocale(name).language();
        if (language == QLocale::Arabic || language == QLocale::English)
            return language;
    }
    return QLocale::English;
}

QString inArabic(const char *context, const char *words)
{
    return speech().arabic ? speech().arabic->translate(context, words) : QString();
}

QStringList arabicFamilies(bool naskh)
{
    QStringList names{QStringLiteral("IBM Plex Sans Arabic"), QStringLiteral("Noto Naskh Arabic")};
    if (naskh)
        names.move(1, 0);
    return names;
}

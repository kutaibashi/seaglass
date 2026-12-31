#include "updates.h"

#include <QDesktopServices>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QNetworkReply>
#include <QProcess>
#include <QRegularExpression>
#include <QSaveFile>
#include <QStandardPaths>
#include <QSysInfo>
#include <QTimeZone>
#include <QTimer>
#include <QTimerEvent>

#include <utility>

namespace {

constexpr qint64 Day = 24 * 60 * 60;
constexpr qint64 HalfHour = 30 * 60;
/// More than this is no answer about a version.
constexpr qint64 Most = 1024 * 1024;
constexpr qsizetype MostNews = 64 * 1024;

QString home() { return QStringLiteral("https://github.com/kutaibashi/seaglass"); }

/// A version and nothing else, because it goes into a command.
QVersionNumber versionIn(const QString &text)
{
    static const QRegularExpression whole(QStringLiteral("^v?([0-9]{1,4}(?:\\.[0-9]{1,4}){1,3})\\z"));
    const QRegularExpressionMatch found = whole.match(text);
    return found.hasMatch() ? QVersionNumber::fromString(found.captured(1)) : QVersionNumber();
}

QVersionNumber own() { return QVersionNumber::fromString(Updates::version()); }

QString dataFolder() { return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/seaglass"); }
QString memory() { return dataFolder() + QStringLiteral("/updates.json"); }

QByteArray contentOf(const QString &file, qint64 most = Most)
{
    QFile from(file);
    return from.open(QFile::ReadOnly) ? from.read(most) : QByteArray();
}

/// Writes a page where the reading panel can read it.
QUrl pageOf(const QString &name, const QByteArray &text)
{
    const QString folder = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + QStringLiteral("/seaglass");
    const QString file = folder + u'/' + name + QStringLiteral(".md");
    if (text.isEmpty() || !QDir().mkpath(folder))
        return {};
    QSaveFile to(file);
    if (!to.open(QFile::WriteOnly) || to.write(text) != text.size() || !to.commit())
        return {};
    return QUrl::fromLocalFile(file);
}

/// One word of the file with which a system names itself.
QString systemWord(const QString &root, const QByteArray &name)
{
    for (const QByteArray &line : contentOf(root + QStringLiteral("etc/os-release")).split('\n')) {
        if (line.startsWith(name + '='))
            return QString::fromUtf8(line.mid(name.size() + 1)).remove(u'"').trimmed();
    }
    return {};
}

} // namespace

QString Updates::version() { return QStringLiteral(APP_VERSION); }

void Updates::prepare() { wasThere = QFileInfo::exists(dataFolder() + QStringLiteral("/layout.json")); }

Updates::Updates(QObject *parent)
    : QObject(parent)
    , m_self(stampOf(program))
{
    m_network.setTransferTimeout(20'000);
    read();
    if (m_seen.isNull() ? wasThere : m_seen < own())
        m_fresh = true;
    if (m_seen != own() && !m_fresh) {
        // The first one here is no news, nor one that is older again. The folder
        // is made by whoever opens what was saved.
        m_seen = own();
        QTimer::singleShot(0, this, &Updates::save);
    }
    m_timer.start(soon, this);
}

void Updates::setWanted(bool wanted)
{
    if (m_wanted == wanted)
        return;
    m_wanted = wanted;
    Q_EMIT changed();
}

QString Updates::newest() const { return m_newest > own() ? m_newest.toString() : QString(); }

QUrl Updates::page() const { return QUrl(home() + (newest().isEmpty() ? QStringLiteral("/releases/latest") : QStringLiteral("/releases/tag/v") + newest())); }

void Updates::timerEvent(QTimerEvent *event)
{
    if (event->timerId() != m_timer.timerId()) {
        QObject::timerEvent(event);
        return;
    }
    m_timer.start(often, this);
    lookAtProgram();
    const auto isOver = [now = QDateTime::currentDateTimeUtc()](const QDateTime &at, qint64 seconds) {
        // A clock that was set back must not stop it for years.
        return !at.isValid() || at > now || at.secsTo(now) >= seconds;
    };
    if (m_wanted && isOver(m_asked, Day) && isOver(m_tried, HalfHour))
        send(false);
}

void Updates::ask() { send(true); }

void Updates::send(bool byPerson)
{
    if (m_asking || place.isEmpty())
        return;
    m_asking = true;
    m_tried = QDateTime::currentDateTimeUtc();
    if (byPerson)
        m_problem.clear();
    QNetworkRequest request(place);
    // Nothing here tells one person from another.
    request.setRawHeader("User-Agent", "Seaglass");
    request.setRawHeader("Accept", "application/vnd.github+json");
    request.setRawHeader("Accept-Language", "en");
    request.setAttribute(QNetworkRequest::CookieLoadControlAttribute, QNetworkRequest::Manual);
    request.setAttribute(QNetworkRequest::CookieSaveControlAttribute, QNetworkRequest::Manual);
    QNetworkReply *reply = m_network.get(request);
    connect(reply, &QNetworkReply::downloadProgress, reply, [reply](qint64 got) {
        if (got > Most)
            reply->abort();
    });
    connect(reply, &QNetworkReply::finished, this, [this, reply, byPerson] {
        reply->deleteLater();
        m_asking = false;
        const int status = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        take(reply->error() == QNetworkReply::NoError ? status : -status, reply->readAll(), byPerson);
        Q_EMIT changed();
    });
    Q_EMIT changed();
}

void Updates::take(int status, const QByteArray &answer, bool byPerson)
{
    if (status == 200) {
        const QJsonObject said = QJsonDocument::fromJson(answer).object();
        const QVersionNumber newest = versionIn(said.value(QStringLiteral("tag_name")).toString());
        if (!newest.isNull()) {
            m_problem.clear();
            m_asked = QDateTime::currentDateTimeUtc();
            m_newest = newest;
            m_news = said.value(QStringLiteral("body")).toString().left(MostNews);
            m_files.clear();
            for (const QJsonValue &file : said.value(QStringLiteral("assets")).toArray())
                m_files += file.toObject().value(QStringLiteral("name")).toString();
            save();
            return;
        }
    }
    // Whoever didn't ask needn't know.
    if (byPerson)
        m_problem = status == 0 ? tr("GitHub could not be reached. Are you online?") : tr("GitHub gave no answer that helps. Try again later.");
}

void Updates::skip()
{
    m_skipped = m_newest;
    save();
    Q_EMIT changed();
}

void Updates::seen()
{
    m_fresh = false;
    m_seen = own();
    save();
    Q_EMIT changed();
}

void Updates::later()
{
    m_replaced = false;
    Q_EMIT changed();
}

QString Updates::command() const
{
    const QString version = newest();
    if (version.isEmpty() || !program.startsWith(QStringLiteral("/usr/")))
        return {};
    QString name;
    QString line;
    if (QFileInfo::exists(root + QStringLiteral("var/lib/dpkg/info/seaglass.list"))) {
        name = QStringLiteral("seaglass_%1_amd64.deb").arg(version);
        // In a folder where nobody else can put another file of this name.
        QDir::home().mkpath(QStringLiteral(".cache/seaglass"));
        line = QStringLiteral("wget -O ~/.cache/seaglass/%2 %1 && sudo apt install ~/.cache/seaglass/%2");
    } else if (systemWord(root, "ID") == QStringLiteral("fedora")) {
        name = QStringLiteral("seaglass-%1-1.fc%2.x86_64.rpm").arg(version, QString::number(systemWord(root, "VERSION_ID").toInt()));
        line = QStringLiteral("sudo dnf install %1");
    } else if (!QDir(root + QStringLiteral("var/lib/pacman/local")).entryList({QStringLiteral("seaglass-*")}, QDir::Dirs).isEmpty()) {
        name = QStringLiteral("seaglass-%1-1-x86_64.pkg.tar.zst").arg(version);
        line = QStringLiteral("sudo pacman -U %1");
    }
    // Not every version has a file for every system.
    if (name.isEmpty() || !m_files.contains(name))
        return {};
    const QString file = home() + QStringLiteral("/releases/download/v%1/%2").arg(version, name);
    return line.contains(QStringLiteral("%2")) ? line.arg(file, name) : line.arg(file);
}

QUrl Updates::news() const
{
    if (newest().isEmpty() || m_news.isEmpty())
        return changes();
    return pageOf(tr("What's new"), QStringLiteral("# Seaglass %1\n\n%2\n").arg(newest(), m_news).toUtf8());
}

QUrl Updates::changes() const { return pageOf(tr("What's new"), contentOf(QStringLiteral(":/about/CHANGELOG.md"))); }

QUrl Updates::guide() const
{
    // The other pages are not here, but on GitHub.
    QByteArray text = contentOf(QStringLiteral(":/about/guide.md"));
    text.replace("](../", "](" + home().toUtf8() + "/blob/main/");
    return pageOf(tr("Guide"), text);
}

QUrl Updates::form() const
{
    QStringList system{QSysInfo::prettyProductName(), qEnvironmentVariable("XDG_CURRENT_DESKTOP").replace(u':', u' '),
                       QGuiApplication::platformName(), QStringLiteral("Qt ") + QString::fromLatin1(qVersion())};
    system.removeAll(QString());
    const auto part = [](const QString &text) { return QString::fromLatin1(QUrl::toPercentEncoding(text)); };
    return QUrl(home() + QStringLiteral("/issues/new?template=bug.yml&version=") + part(QStringLiteral("seaglass ") + version())
                    + QStringLiteral("&system=") + part(system.join(QStringLiteral(", "))),
                QUrl::StrictMode);
}

QString Updates::notices()
{
    const QDir here(QFileInfo(program).absolutePath());
    for (const char *place : {"../share/doc/seaglass/copyright", "../share/licenses/seaglass/copyright", "OTHERS.txt"}) {
        const QFileInfo found(here.filePath(QLatin1StringView(place)));
        if (!program.isEmpty() && found.exists())
            return QDir::cleanPath(found.absoluteFilePath());
    }
    return {};
}

void Updates::openNotices() const { QDesktopServices::openUrl(QUrl::fromLocalFile(notices())); }

Updates::Stamp Updates::stampOf(const QString &file)
{
    const QFileInfo about(file);
    return file.isEmpty() || !about.isFile() ? Stamp{} : Stamp{about.lastModified(), about.size()};
}

void Updates::lookAtProgram()
{
    const Stamp now = stampOf(program);
    if (now.size < 0 || m_self.size < 0 || now == m_told)
        return;
    if (now == m_self) {
        // The one that runs is back.
        if (std::exchange(m_replaced, false))
            Q_EMIT changed();
        m_told = {};
        return;
    }
    // It may still be written, or miss what comes with it.
    if (std::exchange(m_other, now) != now)
        return;
    m_told = now;
    auto *asks = new QProcess(this);
    const auto done = [this, asks](bool answered) {
        static const QRegularExpression said(QStringLiteral("^seaglass ([0-9.]+)\\s*\\z"));
        const QRegularExpressionMatch found = answered ? said.match(QString::fromUtf8(asks->readAllStandardOutput())) : QRegularExpressionMatch();
        const QVersionNumber version = found.hasMatch() ? versionIn(found.captured(1)) : QVersionNumber();
        m_installed = version.isNull() || version == own() ? QString() : version.toString();
        m_replaced = true;
        asks->deleteLater();
        Q_EMIT changed();
    };
    connect(asks, &QProcess::finished, this, [done] { done(true); });
    connect(asks, &QProcess::errorOccurred, this, [done](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart)
            done(false);
    });
    asks->start(program, {QStringLiteral("--version")});
}

void Updates::read()
{
    const QJsonObject said = QJsonDocument::fromJson(contentOf(memory())).object();
    const auto version = [&](const char *name) { return versionIn(said.value(QLatin1StringView(name)).toString()); };
    if (const qint64 at = said.value(QStringLiteral("asked")).toInteger(); at > 0)
        m_asked = QDateTime::fromSecsSinceEpoch(at, QTimeZone::UTC);
    m_newest = version("newest");
    m_skipped = version("skipped");
    m_seen = version("seen");
    m_news = said.value(QStringLiteral("news")).toString();
    for (const QJsonValue &file : said.value(QStringLiteral("files")).toArray())
        m_files += file.toString();
}

void Updates::save() const
{
    const QJsonObject said{{QStringLiteral("asked"), m_asked.isValid() ? m_asked.toSecsSinceEpoch() : 0},
                           {QStringLiteral("newest"), m_newest.toString()},
                           {QStringLiteral("skipped"), m_skipped.toString()},
                           {QStringLiteral("seen"), m_seen.toString()},
                           {QStringLiteral("news"), m_news},
                           {QStringLiteral("files"), QJsonArray::fromStringList(m_files)}};
    // Lost, it is only asked or said once more.
    QDir().mkpath(dataFolder());
    QSaveFile file(memory());
    if (!file.open(QFile::WriteOnly))
        return;
    file.setPermissions(QFile::ReadOwner | QFile::WriteOwner);
    file.write(QJsonDocument(said).toJson());
    file.commit();
}

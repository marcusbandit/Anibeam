#include "art.h"

#include <algorithm>
#include <cstring>
#include <memory>
#include <vector>

#include <QtCore/QCoreApplication>
#include <QtCore/QCryptographicHash>
#include <QtCore/QDateTime>
#include <QtCore/QDir>
#include <QtCore/QDirIterator>
#include <QtCore/QFile>
#include <QtCore/QFileInfo>
#include <QtCore/QMutex>
#include <QtCore/QMutexLocker>
#include <QtCore/QRunnable>
#include <QtCore/QThread>
#include <QtCore/QThreadPool>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QImage>
#include <QtGui/QImageReader>
#include <QtQml/QQmlApplicationEngine>
#include <QtQuick/QQuickAsyncImageProvider>
#include <QtQuick/QQuickImageProvider>

#ifdef Q_OS_UNIX
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

#include "devtools.h"

namespace {

// Kept pictures over this many bytes go at launch, the longest unused first
constexpr qint64 CAP = 512LL * 1024 * 1024;
// A picture larger than this is decoded each time: a full width banner on a 4K screen is
// about 20 MB of pixels, and only one is ever on screen
constexpr qint64 LARGEST = 12LL * 1024 * 1024;
// How stale a kept picture's own time may get before a use renews it
constexpr qint64 RENEW_SECS = 24 * 60 * 60;

// Set once before the engine loads, read from every thread after
QString g_dir;

struct Head {
    char magic[8];
    qint32 width, height, stride, format;
    qint32 sourceWidth, sourceHeight;
    char spare[32];
};
static_assert(sizeof(Head) == 64);
constexpr char MAGIC[8] = {'a', 'n', 'i', 'a', 'r', 't', '0', '1'};

// One picture at one size, as its url carries it
struct Ask {
    QString path;
    QSize box;
    bool crop = true;
    qint64 changed = 0, bytes = 0;

    QString id() const
    {
        const QByteArray name = path.toUtf8().toBase64(QByteArray::Base64UrlEncoding | QByteArray::OmitTrailingEquals);
        return QStringLiteral("%1/%2/%3/%4/%5/%6")
            .arg(box.width()).arg(box.height()).arg(crop ? 1 : 0).arg(changed).arg(bytes)
            .arg(QString::fromLatin1(name));
    }
    static Ask of(const QString &id)
    {
        Ask a;
        const QStringList p = id.split(QLatin1Char('/'));
        if (p.size() != 6)
            return a;
        a.box = QSize(p[0].toInt(), p[1].toInt());
        a.crop = p[2] == QLatin1String("1");
        a.changed = p[3].toLongLong();
        a.bytes = p[4].toLongLong();
        a.path = QString::fromUtf8(QByteArray::fromBase64(p[5].toLatin1(), QByteArray::Base64UrlEncoding | QByteArray::OmitTrailingEquals));
        return a;
    }
    // Where its pixels are kept
    QString kept() const
    {
        const QByteArray hash = QCryptographicHash::hash(id().toUtf8(), QCryptographicHash::Sha1).toHex();
        return g_dir + QLatin1Char('/') + QString::fromLatin1(hash.left(2)) + QLatin1Char('/') + QString::fromLatin1(hash.mid(2));
    }
};

// The size Image decodes to for the same box: the aspect kept, covering or fitting
QSize decodeSize(const QSize &src, const QSize &box, bool crop)
{
    if (src.isEmpty() || (box.width() <= 0 && box.height() <= 0))
        return src;
    const double w = double(box.width()) / src.width(), h = double(box.height()) / src.height();
    double ratio = w > 0 ? w : h;
    if (w > 0 && h > 0)
        ratio = crop ? std::max(w, h) : std::min(w, h);
    return QSize(std::max(1, qRound(src.width() * ratio)), std::max(1, qRound(src.height() * ratio)));
}

bool sane(const Head &h, qint64 size)
{
    return std::memcmp(h.magic, MAGIC, sizeof MAGIC) == 0 && h.width > 0 && h.height > 0 && h.stride >= h.width * 4
        && (h.format == QImage::Format_RGB32 || h.format == QImage::Format_ARGB32_Premultiplied)
        && size == qint64(sizeof(Head)) + qint64(h.stride) * h.height;
}

// The kept pixels, mapped rather than read where the system can: they stay the page cache's,
// which takes them back when memory is short. Null when there are none.
QImage readKept(const QString &file, QSize *source)
{
#ifdef Q_OS_UNIX
    const int fd = ::open(QFile::encodeName(file).constData(), O_RDONLY | O_CLOEXEC);
    if (fd < 0)
        return QImage();
    struct stat st {};
    if (::fstat(fd, &st) != 0 || st.st_size <= qint64(sizeof(Head))) {
        ::close(fd);
        return QImage();
    }
    const size_t size = size_t(st.st_size);
    void *at = ::mmap(nullptr, size, PROT_READ, MAP_PRIVATE, fd, 0);
    ::close(fd);
    if (at == MAP_FAILED)
        return QImage();
    Head h;
    std::memcpy(&h, at, sizeof h);
    if (!sane(h, qint64(size))) {
        ::munmap(at, size);
        return QImage();
    }
    ::madvise(at, size, MADV_WILLNEED);
    struct Mapped {
        void *at;
        size_t size;
    };
    auto *m = new Mapped{at, size};
    if (source)
        *source = QSize(h.sourceWidth, h.sourceHeight);
    return QImage(static_cast<const uchar *>(at) + sizeof(Head), h.width, h.height, h.stride, QImage::Format(h.format),
                  [](void *p) {
                      auto *m = static_cast<Mapped *>(p);
                      ::munmap(m->at, m->size);
                      delete m;
                  },
                  m);
#else
    QFile f(file);
    if (!f.open(QIODevice::ReadOnly))
        return QImage();
    Head h;
    if (f.read(reinterpret_cast<char *>(&h), sizeof h) != sizeof h || !sane(h, f.size()))
        return QImage();
    QImage image(h.width, h.height, QImage::Format(h.format));
    if (image.isNull() || image.bytesPerLine() != h.stride
        || f.read(reinterpret_cast<char *>(image.bits()), image.sizeInBytes()) != image.sizeInBytes())
        return QImage();
    if (source)
        *source = QSize(h.sourceWidth, h.sourceHeight);
    return image;
#endif
}

// Written under another name and moved into place, so a reader never sees half a picture
void keep(const QString &file, const QImage &image, const QSize &source)
{
    if (image.isNull() || image.sizeInBytes() > LARGEST)
        return;
    Head h{};
    std::memcpy(h.magic, MAGIC, sizeof MAGIC);
    h.width = image.width();
    h.height = image.height();
    h.stride = qint32(image.bytesPerLine());
    h.format = image.format();
    h.sourceWidth = source.width();
    h.sourceHeight = source.height();
    QDir().mkpath(QFileInfo(file).path());
    const QString half = file + QStringLiteral(".%1.%2").arg(QCoreApplication::applicationPid()).arg(quintptr(QThread::currentThreadId()));
    QFile f(half);
    if (!f.open(QIODevice::WriteOnly))
        return;
    const bool whole = f.write(reinterpret_cast<const char *>(&h), sizeof h) == sizeof h
        && f.write(reinterpret_cast<const char *>(image.constBits()), image.sizeInBytes()) == image.sizeInBytes()
        && f.flush();
    f.close();
    if (!whole || (!QFile::rename(half, file) && !QFile::exists(file)))
        QFile::remove(half);
    else if (QFile::exists(half))
        QFile::remove(half);
}

QImage decode(const Ask &ask, QSize *source, QString *error)
{
    const double at = dev_now_ms();
    QImageReader reader(ask.path);
    reader.setAutoTransform(true);
    const QSize src = reader.size();
    const QSize out = decodeSize(src, ask.box, ask.crop);
    if (out.isValid() && out != src)
        reader.setScaledSize(out);
    QImage image = reader.read();
    if (image.isNull()) {
        if (error)
            *error = reader.errorString();
        return image;
    }
    // The two formats the scene graph uploads as they are
    const QImage::Format want = image.hasAlphaChannel() ? QImage::Format_ARGB32_Premultiplied : QImage::Format_RGB32;
    if (image.format() != want)
        image.convertTo(want);
    *source = src.isValid() ? src : image.size();
    dev_record_decode(at, ask.path, *source, image);
    return image;
}

// Asked for from the Qt thread and Qt's picture reader alike, so it has no parent; what it
// runs is waited for as the app quits
QThreadPool &pool()
{
    static QThreadPool *p = [] {
        auto *made = new QThreadPool;
        made->setObjectName(QStringLiteral("art"));
        // One thread is left for the page being built and one for the frame being drawn
        made->setMaxThreadCount(std::clamp(QThread::idealThreadCount() - 2, 2, 8));
        return made;
    }();
    return *p;
}

class ReadyProvider : public QQuickImageProvider
{
public:
    ReadyProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &) override
    {
        const Ask ask = Ask::of(id);
        QSize source;
        QImage image = readKept(ask.kept(), &source);
        // Swept or damaged since the url was made
        if (image.isNull())
            image = decode(ask, &source, nullptr);
        if (size)
            *size = source;
        return image;
    }
};

class ArtResponse : public QQuickImageResponse
{
public:
    // Shared with the job, which may still be keeping the picture when the Image is gone
    struct Shared {
        QMutex lock;
        ArtResponse *owner = nullptr;
        bool cancelled = false;
    };

    explicit ArtResponse(const Ask &ask) : m_shared(std::make_shared<Shared>())
    {
        m_shared->owner = this;
        auto shared = m_shared;
        pool().start([ask, shared] {
            {
                QMutexLocker held(&shared->lock);
                if (shared->cancelled && shared->owner) {
                    say(shared->owner);
                    return;
                }
                if (!shared->owner)
                    return;
            }
            const QString file = ask.kept();
            QSize source;
            QString error;
            QImage image = readKept(file, &source);
            const bool fresh = image.isNull();
            if (fresh)
                image = decode(ask, &source, &error);
            {
                QMutexLocker held(&shared->lock);
                if (shared->owner) {
                    shared->owner->m_image = image;
                    shared->owner->m_error = image.isNull() ? (error.isEmpty() ? QStringLiteral("no picture") : error) : QString();
                    say(shared->owner);
                }
            }
            if (fresh)
                keep(file, image, source);
        }, 1);
    }
    ~ArtResponse() override
    {
        QMutexLocker held(&m_shared->lock);
        m_shared->owner = nullptr;
    }
    QQuickTextureFactory *textureFactory() const override { return QQuickTextureFactory::textureFactoryForImage(m_image); }
    QString errorString() const override { return m_error; }
    // The Image left before its turn came: a page flicked past costs nothing
    void cancel() override
    {
        QMutexLocker held(&m_shared->lock);
        m_shared->cancelled = true;
    }

private:
    // Through the thread the response lives on, which only gets there once it is listening
    static void say(ArtResponse *r) { QMetaObject::invokeMethod(r, &QQuickImageResponse::finished, Qt::QueuedConnection); }

    std::shared_ptr<Shared> m_shared;
    QImage m_image;
    QString m_error;
};

class ArtProvider : public QQuickAsyncImageProvider
{
public:
    QQuickImageResponse *requestImageResponse(const QString &id, const QSize &) override { return new ArtResponse(Ask::of(id)); }
};

// Halves a crash left, then the longest unused until the rest fits the cap
void sweep(const QString &dir)
{
    struct Kept {
        QString path;
        qint64 bytes;
        qint64 used;
    };
    std::vector<Kept> all;
    qint64 total = 0;
    QDirIterator it(dir, QDir::Files, QDirIterator::Subdirectories);
    while (it.hasNext()) {
        const QFileInfo info = it.nextFileInfo();
        if (info.fileName().contains(QLatin1Char('.'))) {
            if (info.lastModified().secsTo(QDateTime::currentDateTime()) > 60)
                QFile::remove(info.filePath());
            continue;
        }
        total += info.size();
        all.push_back({info.filePath(), info.size(), info.lastModified().toSecsSinceEpoch()});
    }
    if (total <= CAP)
        return;
    std::sort(all.begin(), all.end(), [](const Kept &a, const Kept &b) { return a.used < b.used; });
    for (const Kept &k : all) {
        if (total <= CAP)
            break;
        if (QFile::remove(k.path))
            total -= k.bytes;
    }
}

QString localPath(const QString &file)
{
    if (file.startsWith(QLatin1Char('/')))
        return file;
    const QUrl url(file);
    if (url.isLocalFile())
        return url.toLocalFile();
    // A bare Windows path, whose drive letter reads as a scheme
    return url.scheme().size() == 1 ? file : QString();
}

bool askFor(const QString &file, int width, int height, bool crop, Ask *ask)
{
    const QString path = localPath(file);
    if (path.isEmpty() || path.endsWith(QLatin1String(".svg"), Qt::CaseInsensitive) || path.endsWith(QLatin1String(".gif"), Qt::CaseInsensitive))
        return false;
    const QFileInfo info(path);
    if (!info.isFile())
        return false;
    ask->path = path;
    ask->box = QSize(std::max(0, width), std::max(0, height));
    ask->crop = crop;
    ask->changed = info.lastModified().toMSecsSinceEpoch();
    ask->bytes = info.size();
    return true;
}

} // namespace

QString Art::url(const QString &file, int width, int height, bool crop) const
{
    if (file.isEmpty())
        return QString();
    Ask ask;
    if (g_dir.isEmpty() || !askFor(file, width, height, crop, &ask)) {
        // Shown as it is. A path has to say it is a file: beside QML compiled into the app a
        // bare one reads as a resource
        const QString path = localPath(file);
        return path.isEmpty() ? file : QString::fromLatin1(QUrl::fromLocalFile(path).toEncoded());
    }
    if (!dev_image_wanted())
        return QStringLiteral("image://dev/off");
    const QFileInfo kept(ask.kept());
    if (!kept.isFile())
        return QStringLiteral("image://art/") + ask.id();
    // Its time says when it was last used, which is what the sweep goes by
    if (kept.lastModified().secsTo(QDateTime::currentDateTime()) > RENEW_SECS) {
        QFile f(kept.filePath());
        if (f.open(QIODevice::ReadWrite | QIODevice::ExistingOnly))
            f.setFileTime(QDateTime::currentDateTime(), QFileDevice::FileModificationTime);
    }
    return QStringLiteral("image://ready/") + ask.id();
}

void Art::warm(const QStringList &files, int width, int height, bool crop) const
{
    if (g_dir.isEmpty())
        return;
    for (const QString &file : files) {
        pool().start([file, width, height, crop] {
            Ask ask;
            if (!askFor(file, width, height, crop, &ask) || QFile::exists(ask.kept()))
                return;
            QSize source;
            const QImage image = decode(ask, &source, nullptr);
            keep(ask.kept(), image, source);
        }, 0);
    }
}

void Art::clear() const
{
    if (!g_dir.isEmpty())
        pool().start([dir = g_dir] { QDir(dir).removeRecursively(); }, 0);
}

void install_art(QQmlApplicationEngine &engine, const QString &dir)
{
    g_dir = dir;
    engine.addImageProvider(QStringLiteral("ready"), new ReadyProvider);
    engine.addImageProvider(QStringLiteral("art"), new ArtProvider);
    QCoreApplication *app = QCoreApplication::instance();
    // Long after the first page: nothing waits for it
    QTimer::singleShot(20000, app, [dir] { pool().start([dir] { sweep(dir); }, -1); });
    // No decode outlives the app: what waits is dropped, what runs is waited for
    QObject::connect(app, &QCoreApplication::aboutToQuit, app, [] {
        pool().clear();
        pool().waitForDone();
    });
}

#include "helpers.h"
#include <QtCore/QLocale>
#include <QtCore/QByteArray>
#include <QtCore/qglobal.h>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QPalette>
#include <QtGui/QSurfaceFormat>
#include <QtGui/QWindow>
#include <QtQuick/QQuickWindow>
#include <QtCore/QElapsedTimer>
#include <QtCore/QPointF>
#include <QtCore/QPoint>
#include <QtGui/QCursor>
#include <QtCore/QProcess>
#include <QtCore/QDir>
#ifdef Q_OS_WIN
#include <QtGui/QDesktopServices>
#endif
#include <QtCore/QUrl>
#include <QtCore/QFileInfo>
#include <QtCore/QMutex>
#include <QtCore/QThreadPool>
#include <QtGui/QFontDatabase>
#ifdef Q_OS_LINUX
#include <dlfcn.h>
#endif
#include <QtCore/QMutexLocker>
#include <QtCore/QPointer>
#include <QtCore/QSet>
#include <QtQml/QQmlAbstractUrlInterceptor>
#include <QtQml/QQmlApplicationEngine>
#include <QtGui/QWheelEvent>
#include <QtGui/QPointingDevice>

// Exported by QtGui for QtTest's benefit and declared nowhere else public; the declarations
// are QtTest's own (qtestmouse.h, qtestkeyboard.h, qtestwheel.h). Using them rather than
// QGuiApplication::sendEvent is what makes a synthetic key reach the shortcut map and a
// second press become a double click, and links nothing beyond QtGui.
QT_BEGIN_NAMESPACE
Q_GUI_EXPORT void qt_handleMouseEvent(QWindow *window, const QPointF &local, const QPointF &global,
                                      Qt::MouseButtons state, Qt::MouseButton button, QEvent::Type type,
                                      Qt::KeyboardModifiers mods, int timestamp);
Q_GUI_EXPORT void qt_handleKeyEvent(QWindow *w, QEvent::Type t, int k, Qt::KeyboardModifiers mods,
                                    const QString &text, bool autorep, ushort count);
Q_GUI_EXPORT void qt_handleWheelEvent(QWindow *window, const QPointF &local, const QPointF &global,
                                      QPoint pixelDelta, QPoint angleDelta, Qt::KeyboardModifiers mods,
                                      Qt::ScrollPhase phase);
QT_END_NAMESPACE

void warm_up()
{
#ifdef Q_OS_LINUX
    // Asking for the client extensions makes the EGL loader open every vendor's driver, and
    // makes no display. The library stays open: Qt is about to use it.
    QThreadPool::globalInstance()->start([] {
        void *egl = dlopen("libEGL.so.1", RTLD_LAZY);
        if (!egl)
            return;
        using QueryString = const char *(*)(void *, int);
        if (const auto query = reinterpret_cast<QueryString>(dlsym(egl, "eglQueryString")))
            query(nullptr, 0x3055 /* EGL_EXTENSIONS */);
    });
    // Qt reads the system's fonts once, behind a lock, for whichever thread asks first
    QThreadPool::globalInstance()->start([] { QFontDatabase::families(); });
#endif
}

void use_opengl_scene_graph()
{
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
#ifdef Q_OS_MACOS
    // A Mac hands out a legacy 2.1 context unless a core profile is asked for, and asking
    // has to happen before the QGuiApplication exists. 4.1 is the newest macOS has.
    QSurfaceFormat format = QSurfaceFormat::defaultFormat();
    format.setVersion(4, 1);
    format.setProfile(QSurfaceFormat::CoreProfile);
    QSurfaceFormat::setDefaultFormat(format);
#endif
}

void set_desktop_file_name(const QString &name)
{
    QGuiApplication::setDesktopFileName(name);
}

void set_window_icon(const QString &path)
{
    QGuiApplication::setWindowIcon(QIcon(path));
}

void set_render_loop_env()
{
#ifndef Q_OS_MACOS
    // Not on a Mac: AppKit traps when an NSOpenGLContext is attached off the main thread
    // ("-[NSOpenGLContext setView:] must be called from the main thread"), which is where
    // the threaded loop creates it. Qt's own choice for OpenGL there is the basic loop.
    if (qgetenv("QSG_RENDER_LOOP").isEmpty())
        qputenv("QSG_RENDER_LOOP", QByteArrayLiteral("threaded"));
#endif
    if (qgetenv("QT_XCB_GL_INTEGRATION").isEmpty())
        qputenv("QT_XCB_GL_INTEGRATION", QByteArrayLiteral("xcb_egl"));
#ifdef Q_OS_LINUX
    // QtQuick.Dialogs falls back to its built-in Fusion QML picker when
    // QT_QPA_PLATFORMTHEME is unset (common on tiling WMs like Hyprland/Sway)
    // or set to qt6ct/qt5ct, neither of which implements a native dialog helper
    // for Qt Quick. Anibeam renders its own QML theme, so steering those cases
    // to xdgdesktopportal (falling back to gtk3) opens the native OS file/folder
    // picker everywhere without touching KDE, GNOME, or offscreen runs.
    if (qgetenv("QT_QPA_PLATFORM").trimmed() != "offscreen") {
        const QByteArray theme = qgetenv("QT_QPA_PLATFORMTHEME").trimmed();
        if (theme.isEmpty() || theme == "qt6ct" || theme == "qt5ct")
            qputenv("QT_QPA_PLATFORMTHEME", QByteArrayLiteral("xdgdesktopportal"));
    }
#endif
}

void delete_deferred()
{
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

void raise_window(QObject *window, const QString &token)
{
    auto *w = qobject_cast<QWindow *>(window);
    if (!w)
        return;
    // The only setenv in the shell that runs with other threads alive, and it runs there
    // because Qt's Wayland plugin reads the xdg-activation token from the environment and
    // offers no API to hand it one. The plugin takes the value and unsets it as part of
    // requestActivate, so the window is the only reader and the variable is gone by the
    // time this returns. On xcb nothing reads it and the value lingers, harmlessly: an
    // xdg-activation token means nothing to an X11 server. Everything else that sets the
    // environment does so in main, before the core's runtime exists.
    if (!token.isEmpty())
        qputenv("XDG_ACTIVATION_TOKEN", token.toUtf8());
    w->show();
    w->raise();
    w->requestActivate();
}

void set_app_palette(const QColor &window, const QColor &text, const QColor &base, const QColor &highlight,
                     const QColor &highlightedText, const QColor &button, const QColor &buttonText)
{
    QPalette p = QGuiApplication::palette();
    p.setColor(QPalette::Window, window);
    p.setColor(QPalette::WindowText, text);
    p.setColor(QPalette::Base, base);
    p.setColor(QPalette::Text, text);
    p.setColor(QPalette::Highlight, highlight);
    p.setColor(QPalette::HighlightedText, highlightedText);
    p.setColor(QPalette::Button, button);
    p.setColor(QPalette::ButtonText, buttonText);
    p.setColor(QPalette::Accent, highlight);
    QGuiApplication::setPalette(p);
}

namespace {
// The driver's mouse clock: real elapsed time, kept strictly increasing, plus a skew that
// jumps past the double-click interval after each finished click. QtTest does the same.
int driveTimestamp(int skewAfter = 0)
{
    static QElapsedTimer clock;
    static qint64 skew = 0;
    static int last = 0;
    if (!clock.isValid())
        clock.start();
    int now = int(clock.elapsed() + skew);
    if (now <= last)
        now = last + 1;
    last = now;
    skew += skewAfter;
    return now;
}
Qt::MouseButtons driveButtons;
}

void drive_mouse(QObject *window, int kind, double x, double y, int button, int modifiers)
{
    auto *w = qobject_cast<QWindow *>(window);
    if (!w)
        return;
    const QPointF local(x, y);
    const QPointF global = w->mapToGlobal(local);
    const auto mods = Qt::KeyboardModifiers(modifiers) & Qt::KeyboardModifierMask;
    const auto b = Qt::MouseButton(button);
    switch (kind) {
    case 1:
        driveButtons.setFlag(b, true);
        qt_handleMouseEvent(w, local, global, driveButtons, b, QEvent::MouseButtonPress, mods, driveTimestamp());
        break;
    case 2:
    case 3:
        driveButtons.setFlag(b, false);
        qt_handleMouseEvent(w, local, global, driveButtons, b, QEvent::MouseButtonRelease, mods,
                            driveTimestamp(kind == 3 ? 1000 : 0));
        break;
    default:
        qt_handleMouseEvent(w, local, global, driveButtons, Qt::NoButton, QEvent::MouseMove, mods, driveTimestamp());
        break;
    }
}

void drive_wheel(QObject *window, double x, double y, int dx, int dy, int modifiers)
{
    auto *w = qobject_cast<QWindow *>(window);
    if (!w)
        return;
    const QPointF local(x, y);
    // Shaped like a notch from Qt's Wayland plugin, which is what the shell runs on: a device
    // typed as a touchpad, libinput's 15 px beside the 120 angle, and no phase
    // The id is one no platform hands out, so it never stands in for the real core pointer
    static QPointingDevice wayland(QStringLiteral("drive wheel"), 0x7d17e, QInputDevice::DeviceType::TouchPad,
                                   QPointingDevice::PointerType::Generic,
                                   QInputDevice::Capability::Position | QInputDevice::Capability::Scroll |
                                       QInputDevice::Capability::PixelScroll,
                                   1, 0);
    QWheelEvent e(local, w->mapToGlobal(local), QPoint(dx, dy) / 8, QPoint(dx, dy), Qt::NoButton,
                  Qt::KeyboardModifiers(modifiers) & Qt::KeyboardModifierMask, Qt::NoScrollPhase, false,
                  Qt::MouseEventNotSynthesized, &wayland);
    e.setTimestamp(driveTimestamp());
    QGuiApplication::sendEvent(w, &e);
}

void drive_key(QObject *window, bool press, int key, int modifiers, const QString &text)
{
    auto *w = qobject_cast<QWindow *>(window);
    if (!w)
        return;
    qt_handleKeyEvent(w, press ? QEvent::KeyPress : QEvent::KeyRelease, key,
                      Qt::KeyboardModifiers(modifiers) & Qt::KeyboardModifierMask, text, false, 1);
}

void set_cursor_hidden(bool hidden)
{
    static bool overridden = false;
    if (hidden && !overridden) {
        QGuiApplication::setOverrideCursor(QCursor(Qt::BlankCursor));
        overridden = true;
    } else if (!hidden && overridden) {
        QGuiApplication::restoreOverrideCursor();
        overridden = false;
    }
}

bool open_url(const QString &url)
{
    QString target = url;
    // A bare local path becomes a file URL, so xdg-open hands it to the file manager
    if (target.startsWith(QLatin1Char('/')))
        target = QUrl::fromLocalFile(target).toString();
#ifdef Q_OS_MACOS
    // open(1) is the Mac's xdg-open: Launch Services picks the handler, Finder for a folder.
    // A file URL goes in as its path, since callers build them by hand ("file://" + path)
    // and the data directory's "Application Support" puts a raw space in the URL.
    const QUrl parsed(target);
    if (parsed.isLocalFile())
        target = parsed.toLocalFile();
    return QProcess::startDetached(QStringLiteral("/usr/bin/open"), {target});
#elif defined(Q_OS_WIN)
    // A drive path (C:\ or C:/) reads as a URL with a one-letter scheme, so it is caught
    // first; the shell then picks the handler, Explorer for a folder.
    if (QDir::isAbsolutePath(target) && QUrl(target).scheme().size() <= 1)
        target = QUrl::fromLocalFile(target).toString();
    return QDesktopServices::openUrl(QUrl(target));
#else
    return QProcess::startDetached(QStringLiteral("xdg-open"), {target});
#endif
}

namespace {
// Held weakly so a live-reload call after the engine drops is a safe no-op.
QPointer<QQmlEngine> g_qml_engine;

// The module's QML files sit at qrc:/qt/qml/com/marcusrosado/Anibeam/qml/<name>.qml; the
// same name under the dev directory replaces one that exists there.
//
// QML loaded from disk resolves assets relative to itself (Qt.resolvedUrl("../../assets/..")),
// so they land on <dir>/../assets. A dev install that only carries qml/ has no assets folder
// there; a missing asset falls back to its compiled copy instead of drawing nothing.
class QmlDirInterceptor : public QQmlAbstractUrlInterceptor
{
public:
    explicit QmlDirInterceptor(QString dir)
        : m_dir(std::move(dir)), m_assets(QDir::cleanPath(m_dir + QStringLiteral("/../assets")) + QLatin1Char('/'))
    {
    }
    QUrl intercept(const QUrl &url, DataType type) override
    {
        if (type == UrlString && url.isLocalFile()) {
            const QString local = url.toLocalFile();
            if (local.startsWith(m_assets) && !QFileInfo::exists(local))
                return QUrl(QStringLiteral("qrc:/qt/qml/com/marcusrosado/Anibeam/assets/") + local.mid(m_assets.size()));
            return url;
        }
        static const QString prefix = QStringLiteral("/qt/qml/com/marcusrosado/Anibeam/qml/");
        if ((type != QmlFile && type != JavaScriptFile) || url.scheme() != QLatin1String("qrc") || !url.path().startsWith(prefix))
            return url;
        const QString name = url.path().mid(prefix.size());
        const QString file = m_dir + QLatin1Char('/') + name;
        if (QFileInfo::exists(file))
            return QUrl::fromLocalFile(file);
        // A miss falls back to the compiled copy by design (a file added to the module is not
        // on disk yet). Say so once per file, so a mixed disk and compiled load is visible.
        QMutexLocker lock(&m_mutex);
        if (!m_warned.contains(name)) {
            m_warned.insert(name);
            qWarning("anibeam: ANIBEAM_QML_DIR has no %s; using the compiled copy", qPrintable(name));
        }
        return url;
    }

private:
    QString m_dir;
    QString m_assets;
    QMutex m_mutex;
    QSet<QString> m_warned;
};
}

void install_qml_dir(QQmlApplicationEngine &engine, const QString &dir)
{
    g_qml_engine = &engine;
    engine.addUrlInterceptor(new QmlDirInterceptor(QFileInfo(dir).absoluteFilePath()));
}

void clear_qml_cache()
{
    if (!g_qml_engine)
        return;
    g_qml_engine->collectGarbage();
    g_qml_engine->clearComponentCache();
}

void set_default_locale(const QString &tag)
{
    QLocale::setDefault(QLocale(tag));
}

QString system_locale_name()
{
    // The languages the person reads, most wanted first (LANGUAGE, then LC_MESSAGES on
    // Linux), not the locale numbers and dates are formatted in
    return QLocale::system().uiLanguages().join(QLatin1Char(','));
}

#pragma once
// Pictures that are ready before the page is (posters, banners, stills, portraits).
//
// The image cache holds what a provider sent: a poster is a 200 KB JPEG or PNG several times
// larger than it is drawn, and decoding one takes about 10 ms. Image also decodes every file
// on one thread, so a page of fifty waited half a second for its last poster. Art keeps the
// result instead: the first time a picture is shown at a size, the exact pixels Image would
// have decoded are written beside the cache, and from then on they are mapped straight into
// memory, which takes about a tenth of a millisecond and no decoder. Nothing is lossy and
// nothing is a stand-in: the pixels are the ones the full decode gives.
//
// Two providers, because only an Image told to load synchronously has its picture in the
// first frame: `image://ready/` for a picture kept at that size, and `image://art/` for one
// that still has to be decoded, which a pool of threads does side by side. Picture.qml asks
// `url` which one it is.
//
// The files are pixels in this machine's own byte order and mean nothing elsewhere. They sit
// under the cache directory, are swept to a cap at launch, and are always safe to delete.
#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtQml/qqmlregistration.h>

class QQmlApplicationEngine;

class Art : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
public:
    explicit Art(QObject *parent = nullptr) : QObject(parent) {}

    // What an Image loads to show `file` (a path or a file: url) decoded for a box of
    // `width` x `height` device pixels, either of which may be 0. `crop` covers the box,
    // otherwise the picture fits in it. The answer names the file's own time and size, so a
    // file that changed is a new url. Anything that is not a local file comes back as it is.
    Q_INVOKABLE QString url(const QString &file, int width, int height, bool crop) const;
    // Decodes and keeps every one of `files` that is not kept yet, behind everything a page
    // is waiting for
    Q_INVOKABLE void warm(const QStringList &files, int width, int height, bool crop) const;
    // Forgets every kept picture
    Q_INVOKABLE void clear() const;
};

// The two providers, and where kept pictures live; before the first load. Sweeps the
// directory on a thread of its own.
void install_art(QQmlApplicationEngine &engine, const QString &dir);

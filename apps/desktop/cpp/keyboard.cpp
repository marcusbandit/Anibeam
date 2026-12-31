#include "keyboard.h"

#include <QGuiApplication>
#include <QKeyEvent>
#include <QMetaObject>
#include <QTouchEvent>
#include <QWheelEvent>
#include <QWindow>

Keyboard::Keyboard(QObject *parent) : QObject(parent)
{
    qApp->installEventFilter(this);
}

bool Keyboard::eventFilter(QObject *watched, QEvent *event)
{
    switch (event->type()) {
    // A key bound to a Shortcut, as Menu is, comes as this alone and never as a press
    case QEvent::ShortcutOverride:
        steer(static_cast<QKeyEvent *>(event)->key());
        break;
    // Ctrl's own press and release carry the state from before it; the key says it plainly
    case QEvent::KeyPress:
    case QEvent::KeyRelease: {
        auto *key = static_cast<QKeyEvent *>(event);
        // Qt Quick moves focus on Tab only without Ctrl or Alt. The press is still being
        // delivered here, so the reset waits until the event loop is back
        if (event->type() == QEvent::KeyPress && !(key->modifiers() & (Qt::ControlModifier | Qt::AltModifier))
            && (key->key() == Qt::Key_Tab || key->key() == Qt::Key_Backtab)) {
            setTab(key->key() == Qt::Key_Backtab || (key->modifiers() & Qt::ShiftModifier) ? -1 : 1);
            QMetaObject::invokeMethod(this, [this] { setTab(0); }, Qt::QueuedConnection);
        }
        if (event->type() == QEvent::KeyPress)
            steer(key->key());
        if (key->key() == Qt::Key_Control)
            set(event->type() == QEvent::KeyPress);
        else
            set(key->modifiers() & Qt::ControlModifier);
        break;
    }
    case QEvent::TouchBegin: {
        auto *touch = static_cast<QTouchEvent *>(event);
        if (watched->isWindowType() && touch->pointCount() > 0)
            emit touched(touch->point(0).scenePosition().x(), touch->point(0).scenePosition().y());
        break;
    }
    case QEvent::MouseButtonPress:
    case QEvent::Wheel:
        if (watched->isWindowType())
            hand(static_cast<QWindow *>(watched), static_cast<QSinglePointEvent *>(event));
        Q_FALLTHROUGH();
    case QEvent::MouseMove:
    case QEvent::HoverMove:
        set(static_cast<QInputEvent *>(event)->modifiers() & Qt::ControlModifier);
        break;
    // A Ctrl let go while another window had the keys never reaches this one
    case QEvent::ApplicationStateChange:
    case QEvent::FocusOut:
        set(QGuiApplication::queryKeyboardModifiers() & Qt::ControlModifier);
        break;
    default:
        break;
    }
    return QObject::eventFilter(watched, event);
}

void Keyboard::hand(QWindow *window, QSinglePointEvent *event)
{
    if (event->type() == QEvent::Wheel) {
        const auto phase = static_cast<QWheelEvent *>(event)->phase();
        m_wheelTime = double(event->timestamp());
        m_wheelScale = window->devicePixelRatio();
        if (phase == Qt::ScrollBegin)
            ++m_swipe;
        // The lift starts a glide, and the system's own momentum is no hand
        if (phase == Qt::ScrollEnd || phase == Qt::ScrollMomentum)
            return;
    }
    emit touched(event->scenePosition().x(), event->scenePosition().y());
}

void Keyboard::steer(int key)
{
    switch (key) {
    case Qt::Key_Left: case Qt::Key_Right: case Qt::Key_Up: case Qt::Key_Down:
    case Qt::Key_Tab: case Qt::Key_Backtab: case Qt::Key_Space:
    case Qt::Key_PageUp: case Qt::Key_PageDown: case Qt::Key_Home: case Qt::Key_End:
    case Qt::Key_Return: case Qt::Key_Enter: case Qt::Key_Menu: case Qt::Key_F10:
    case Qt::Key_Delete:
        emit steered();
        break;
    default:
        break;
    }
}

void Keyboard::set(bool ctrl)
{
    if (ctrl == m_ctrl)
        return;
    m_ctrl = ctrl;
    emit ctrlChanged();
}

void Keyboard::setTab(int tab)
{
    if (tab == m_tab)
        return;
    m_tab = tab;
    emit tabChanged();
}

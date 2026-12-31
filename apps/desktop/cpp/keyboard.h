// Whether Ctrl is held, app-wide, for QML that previews what a Ctrl+click would do before
// the click (the Downloads show view lights every episode a Ctrl+click picks). QML sees a
// modifier only on the event in hand, so a press with the pointer standing still would go
// unseen; this watches the keys and the pointer for the whole app instead.
//
// It also says when focus is moving because of Tab (#627): `tab` is 1 for Tab and -1 for
// Shift+Tab from the moment the press arrives until it has been handled, and 0 otherwise.
// A plain Item has no focus reason in QML, so this is how a page tells a Tab move from a
// click or a focus put back by code.
//
// And it sees each press and scroll before any item does, for WheelStep's momentum (#2019):
// `touched` says where, so a glide stops under a hand that some other item answers,
// `steered` is a key that moves the focus or the page or acts on a card, so the card stays
// put, and `wheelTime`, `swipe` and `wheelScale` are the event's own time, the swipe it
// belongs to and its window's scale, which QML's WheelEvent leaves out.
#pragma once

#include <QObject>
#include <QtQml/qqmlregistration.h>

class QSinglePointEvent;
class QWindow;

class Keyboard : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool ctrl READ ctrl NOTIFY ctrlChanged)
    Q_PROPERTY(int tab READ tab NOTIFY tabChanged)

public:
    explicit Keyboard(QObject *parent = nullptr);
    bool ctrl() const { return m_ctrl; }
    int tab() const { return m_tab; }
    Q_INVOKABLE double wheelTime() const { return m_wheelTime; }
    Q_INVOKABLE int swipe() const { return m_swipe; }
    Q_INVOKABLE double wheelScale() const { return m_wheelScale; }

signals:
    void ctrlChanged();
    void tabChanged();
    void touched(double x, double y);
    void steered();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void hand(QWindow *window, QSinglePointEvent *event);
    void steer(int key);
    void set(bool ctrl);
    void setTab(int tab);
    bool m_ctrl = false;
    int m_tab = 0;
    double m_wheelTime = 0;
    int m_swipe = 0;
    double m_wheelScale = 1;
};

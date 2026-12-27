// The iPhone's navigation (#1992): UIKit's own, laid over the Slint window, which keeps the
// pages. It has Android's layout in iOS's parts: a tab bar with Home, Schedule, Library and
// Discover, and a menu button above a place's page that opens a side menu with every place
// and Settings at its foot. build.rs compiles this folder into a static library the Rust
// executable links; src/platform/ios.rs drives it through the C functions at the bottom and
// hears taps and the bar's height through the callbacks it hands over.
import UIKit

/// A tab or a menu row was tapped: the place it opens, in the window's numbering: 0 Home,
/// 1 Schedule, 2 Library, 3 Discover, 4 Downloads, 5 Stats, 6 Activity, 7 Settings.
public typealias TabTapped = @convention(c) (Int32) -> Void
/// The bar's height above the bottom safe area, in points, which Slint's pages keep clear of.
public typealias BarHeight = @convention(c) (Double) -> Void

/// SF Symbols for the places, in their numbering.
private let symbols = [
    "house", "calendar", "books.vertical", "dot.radiowaves.left.and.right",
    "arrow.down.to.line", "chart.bar", "list.bullet", "gearshape",
]
/// The places the tab bar holds, as on Android.
private let tabbed = 4
/// Settings, at the menu's foot.
private let settingsPlace = 7

/// The symbol with its `.fill` cut for a picked place, where SF Symbols has one.
private func symbol(_ place: Int, on: Bool) -> UIImage? {
    let name = symbols[place]
    if on, let filled = UIImage(systemName: name + ".fill") { return filled }
    return UIImage(systemName: name)
}

/// Tells its owner when UIKit has laid it out, so a new height reaches Slint.
final class Bar: UITabBar {
    var laidOut: (() -> Void)?

    override func layoutSubviews() {
        super.layoutSubviews()
        laidOut?()
    }
}

/// One place in the side menu: the system's sidebar row, lit while it is the one up.
final class Row: UIControl {
    let content = UIListContentView(configuration: .sidebarCell())
    let lit = UIView()
    let dot = UIView()

    init() {
        super.init(frame: .zero)
        for v in [lit, content, dot] {
            v.isUserInteractionEnabled = false
            v.translatesAutoresizingMaskIntoConstraints = false
            addSubview(v)
        }
        lit.layer.cornerRadius = 24
        lit.layer.cornerCurve = .continuous
        dot.backgroundColor = .systemRed
        dot.layer.cornerRadius = 4.5
        dot.isHidden = true
        NSLayoutConstraint.activate([
            lit.leadingAnchor.constraint(equalTo: leadingAnchor),
            lit.trailingAnchor.constraint(equalTo: trailingAnchor),
            lit.topAnchor.constraint(equalTo: topAnchor),
            lit.bottomAnchor.constraint(equalTo: bottomAnchor),
            content.leadingAnchor.constraint(equalTo: leadingAnchor),
            content.trailingAnchor.constraint(equalTo: trailingAnchor),
            content.topAnchor.constraint(equalTo: topAnchor),
            content.bottomAnchor.constraint(equalTo: bottomAnchor),
            heightAnchor.constraint(greaterThanOrEqualToConstant: 48),
            dot.widthAnchor.constraint(equalToConstant: 9),
            dot.heightAnchor.constraint(equalToConstant: 9),
            dot.centerYAnchor.constraint(equalTo: centerYAnchor),
            dot.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -20),
        ])
        isAccessibilityElement = true
    }

    required init?(coder: NSCoder) { nil }

    func set(place: Int, title: String, on: Bool, dotted: Bool = false) {
        var c = UIListContentConfiguration.sidebarCell()
        c.text = title
        c.image = symbol(place, on: on)
        c.imageProperties.tintColor = .label
        c.imageProperties.reservedLayoutSize = CGSize(width: 28, height: 28)
        c.textProperties.font = .preferredFont(forTextStyle: on ? .headline : .body)
        c.textProperties.color = .label
        c.textProperties.numberOfLines = 1
        c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 12, leading: 16, bottom: 12, trailing: 36)
        content.configuration = c
        lit.backgroundColor = on ? UIColor.label.withAlphaComponent(0.12) : .clear
        dot.isHidden = !dotted
        accessibilityLabel = title
        accessibilityTraits = on ? [.button, .selected] : .button
    }

    override var isHighlighted: Bool {
        didSet { content.alpha = isHighlighted ? 0.5 : 1 }
    }
}

/// The side menu: a sheet from the leading edge over a dimmed page. A tap beside it, a swipe
/// back or the escape gesture closes it.
final class Menu: UIView {
    let dim = UIControl()
    let panel = UIView()
    let title = UILabel()
    var rows: [Row] = []
    let settings = Row()
    var picked: ((Int) -> Void)?
    private(set) var isOpen = false

    init() {
        super.init(frame: .zero)
        isHidden = true
        accessibilityViewIsModal = true
        autoresizingMask = [.flexibleWidth, .flexibleHeight]
        dim.backgroundColor = UIColor.black.withAlphaComponent(0.4)
        dim.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        dim.isAccessibilityElement = false
        dim.addTarget(self, action: #selector(tappedBeside), for: .touchUpInside)
        addSubview(dim)

        panel.backgroundColor = .secondarySystemBackground
        panel.layer.cornerRadius = 32
        panel.layer.cornerCurve = .continuous
        panel.layer.maskedCorners = [.layerMaxXMinYCorner, .layerMaxXMaxYCorner]
        panel.translatesAutoresizingMaskIntoConstraints = false
        addSubview(panel)

        title.font = .preferredFont(forTextStyle: .largeTitle)
        title.adjustsFontForContentSizeCategory = true
        title.accessibilityTraits = .header
        let head = UIView()
        head.addSubview(title)
        title.translatesAutoresizingMaskIntoConstraints = false

        let places = UIStackView()
        places.axis = .vertical
        places.spacing = 2
        places.translatesAutoresizingMaskIntoConstraints = false
        places.addArrangedSubview(head)
        for place in 0..<settingsPlace {
            let row = Row()
            row.tag = place
            row.addTarget(self, action: #selector(tappedRow(_:)), for: .touchUpInside)
            rows.append(row)
            places.addArrangedSubview(row)
        }
        panel.addSubview(places)

        let line = UIView()
        line.backgroundColor = .separator
        line.translatesAutoresizingMaskIntoConstraints = false
        panel.addSubview(line)
        settings.tag = settingsPlace
        settings.addTarget(self, action: #selector(tappedRow(_:)), for: .touchUpInside)
        settings.translatesAutoresizingMaskIntoConstraints = false
        panel.addSubview(settings)

        let safe = panel.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            panel.leadingAnchor.constraint(equalTo: leadingAnchor),
            panel.topAnchor.constraint(equalTo: topAnchor),
            panel.bottomAnchor.constraint(equalTo: bottomAnchor),
            panel.widthAnchor.constraint(equalTo: widthAnchor, multiplier: 0.82).withPriority(.defaultHigh),
            panel.widthAnchor.constraint(lessThanOrEqualToConstant: 340),
            head.heightAnchor.constraint(equalToConstant: 64),
            title.leadingAnchor.constraint(equalTo: head.leadingAnchor, constant: 16),
            title.trailingAnchor.constraint(lessThanOrEqualTo: head.trailingAnchor),
            title.centerYAnchor.constraint(equalTo: head.centerYAnchor),
            places.topAnchor.constraint(equalTo: safe.topAnchor, constant: 4),
            places.leadingAnchor.constraint(equalTo: panel.leadingAnchor, constant: 12),
            places.trailingAnchor.constraint(equalTo: panel.trailingAnchor, constant: -12),
            places.bottomAnchor.constraint(lessThanOrEqualTo: line.topAnchor, constant: -8),
            line.leadingAnchor.constraint(equalTo: panel.leadingAnchor),
            line.trailingAnchor.constraint(equalTo: panel.trailingAnchor),
            line.heightAnchor.constraint(equalToConstant: 0.5),
            settings.topAnchor.constraint(equalTo: line.bottomAnchor, constant: 8),
            settings.leadingAnchor.constraint(equalTo: panel.leadingAnchor, constant: 12),
            settings.trailingAnchor.constraint(equalTo: panel.trailingAnchor, constant: -12),
            settings.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -8),
        ])
        addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(swiped(_:))))
    }

    required init?(coder: NSCoder) { nil }

    func set(place: Int, titles: [String], dot: Bool) {
        guard titles.count > 8 else { return }
        title.text = titles[8]
        for row in rows {
            row.set(place: row.tag, title: titles[row.tag], on: row.tag == place)
        }
        settings.set(place: settingsPlace, title: titles[settingsPlace], on: place == settingsPlace, dotted: dot)
    }

    private var away: CGFloat { panel.bounds.width + 24 }

    func open() {
        guard !isOpen else { return }
        isOpen = true
        isHidden = false
        layoutIfNeeded()
        panel.transform = CGAffineTransform(translationX: -away, y: 0)
        dim.alpha = 0
        UIView.animate(withDuration: 0.4, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0) {
            self.panel.transform = .identity
            self.dim.alpha = 1
        }
        UIAccessibility.post(notification: .screenChanged, argument: title)
    }

    func close(animated: Bool = true) {
        guard isOpen else { return }
        isOpen = false
        let done = { (_: Bool) in
            if !self.isOpen { self.isHidden = true }
        }
        guard animated else {
            done(true)
            return
        }
        UIView.animate(withDuration: 0.3, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0, animations: {
            self.panel.transform = CGAffineTransform(translationX: -self.away, y: 0)
            self.dim.alpha = 0
        }, completion: done)
        UIAccessibility.post(notification: .screenChanged, argument: nil)
    }

    @objc private func tappedBeside() { close() }

    @objc private func tappedRow(_ row: Row) {
        close()
        picked?(row.tag)
    }

    /// Follows a finger dragging the menu back, and closes it past a third or on a flick.
    @objc private func swiped(_ pan: UIPanGestureRecognizer) {
        let dx = min(0, pan.translation(in: self).x)
        switch pan.state {
        case .changed:
            panel.transform = CGAffineTransform(translationX: dx, y: 0)
            dim.alpha = 1 + dx / away
        case .ended, .cancelled:
            if dx < -away / 3 || pan.velocity(in: self).x < -600 {
                close()
            } else {
                UIView.animate(withDuration: 0.3, delay: 0, usingSpringWithDamping: 1, initialSpringVelocity: 0) {
                    self.panel.transform = .identity
                    self.dim.alpha = 1
                }
            }
        default:
            break
        }
    }

    override func accessibilityPerformEscape() -> Bool {
        close()
        return true
    }
}

extension NSLayoutConstraint {
    fileprivate func withPriority(_ p: UILayoutPriority) -> NSLayoutConstraint {
        priority = p
        return self
    }
}

@MainActor
final class Navigation: NSObject, UITabBarDelegate {
    static let shared = Navigation()

    let bar = Bar()
    let button = UIButton(type: .system)
    let badge = UIView()
    let menu = Menu()
    var tapped: TabTapped?
    var height: BarHeight?
    var told = -1.0
    var barShown = true
    var buttonShown = true
    weak var window: UIWindow?

    /// Lays the bar, the menu button and the menu over the app's window, once winit has made
    /// it, and keeps them over the page after. False until then.
    func install() -> Bool {
        if let window, bar.superview === window {
            for v in [bar, button, menu] as [UIView] { window.bringSubviewToFront(v) }
            return true
        }
        guard
            let window = UIApplication.shared.connectedScenes
                .compactMap({ $0 as? UIWindowScene })
                .first?.windows.first
        else {
            return false
        }
        self.window = window
        if bar.items == nil {
            bar.items = (0..<tabbed).map { place in
                let item = UITabBarItem(title: nil, image: symbol(place, on: false), selectedImage: symbol(place, on: true))
                item.tag = place
                return item
            }
            bar.delegate = self
            bar.tintColor = .label
            bar.laidOut = { [weak self] in self?.tellHeight() }

            var look: UIButton.Configuration
            if #available(iOS 26.0, *) {
                look = .glass()
            } else {
                look = .gray()
                look.cornerStyle = .capsule
            }
            look.image = UIImage(systemName: "line.3.horizontal")
            look.baseForegroundColor = .label
            button.configuration = look
            button.addTarget(self, action: #selector(openMenu), for: .touchUpInside)
            badge.backgroundColor = .systemRed
            badge.layer.cornerRadius = 4.5
            badge.isUserInteractionEnabled = false
            badge.frame = CGRect(x: 32, y: 3, width: 9, height: 9)
            badge.isHidden = true
            button.addSubview(badge)

            menu.picked = { [weak self] place in self?.tapped?(Int32(place)) }
        }
        bar.translatesAutoresizingMaskIntoConstraints = false
        window.addSubview(bar)
        NSLayoutConstraint.activate([
            bar.leadingAnchor.constraint(equalTo: window.leadingAnchor),
            bar.trailingAnchor.constraint(equalTo: window.trailingAnchor),
            bar.bottomAnchor.constraint(equalTo: window.bottomAnchor),
        ])
        window.addSubview(button)
        menu.frame = window.bounds
        window.addSubview(menu)
        return true
    }

    func tellHeight() {
        guard let window else { return }
        let h = Double(bar.frame.height - window.safeAreaInsets.bottom)
        if h > 0 && abs(h - told) > 0.5 {
            told = h
            height?(h)
        }
    }

    @objc func openMenu() { menu.open() }

    func update(
        place: Int, barOn: Bool, menuOn: Bool, menuAt: CGPoint, dot: Bool, dark: Bool, titles: [String]
    ) {
        guard install() else { return }
        let style: UIUserInterfaceStyle = dark ? .dark : .light
        for v in [bar, button, menu] as [UIView] { v.overrideUserInterfaceStyle = style }

        var retitled = false
        for (item, title) in zip(bar.items ?? [], titles) where item.title != title {
            item.title = title
            retitled = true
        }
        // A tab keeps the label width it was laid out with until it is next selected, so new
        // titles cut short beside the selected one. Handing the bar its items again lays
        // every tab out afresh.
        if retitled, let items = bar.items {
            bar.setItems(nil, animated: false)
            bar.setItems(items, animated: false)
        }
        // A place the bar does not hold leaves no tab lit, as on Android.
        bar.selectedItem = bar.items?.first { $0.tag == place }
        showBar(barOn)

        button.frame = CGRect(origin: menuAt, size: CGSize(width: 44, height: 44))
        if titles.count > 9 { button.accessibilityLabel = titles[9] }
        badge.isHidden = !dot
        showButton(menuOn)

        menu.set(place: place, titles: titles, dot: dot)
        if !menuOn { menu.close(animated: false) }
    }

    /// Away at once, so a sheet rising from the bottom never slides under it; back with a
    /// short fade.
    func showBar(_ on: Bool) {
        guard on != barShown else { return }
        barShown = on
        fade(bar, on)
    }

    func showButton(_ on: Bool) {
        guard on != buttonShown else { return }
        buttonShown = on
        fade(button, on)
    }

    private func fade(_ v: UIView, _ on: Bool) {
        v.layer.removeAllAnimations()
        if on {
            v.isHidden = false
            UIView.animate(withDuration: 0.2) { v.alpha = 1 }
        } else {
            v.alpha = 0
            v.isHidden = true
        }
    }

    func tabBar(_ tabBar: UITabBar, didSelect item: UITabBarItem) {
        tapped?(Int32(item.tag))
    }
}

/// Hands over the callbacks for a tap and for the bar's height.
@_cdecl("anibeam_tabs_callbacks")
public func anibeamTabsCallbacks(_ tapped: TabTapped, _ height: BarHeight) {
    MainActor.assumeIsolated {
        Navigation.shared.tapped = tapped
        Navigation.shared.height = height
    }
}

/// What the navigation shows: the place that is up, whether the bar and the menu button
/// show, where the button sits in window points, the dot for an unseen update, light or dark,
/// and the words: the eight places' names, the app's name and the button's.
@_cdecl("anibeam_nav_update")
public func anibeamNavUpdate(
    _ place: Int32, _ bar: Bool, _ menu: Bool, _ menuX: Double, _ menuY: Double,
    _ dot: Bool, _ dark: Bool,
    _ titles: UnsafePointer<UnsafePointer<CChar>?>, _ count: Int32
) {
    let names = (0..<Int(count)).map { titles[$0].map { String(cString: $0) } ?? "" }
    MainActor.assumeIsolated {
        Navigation.shared.update(
            place: Int(place), barOn: bar, menuOn: menu, menuAt: CGPoint(x: menuX, y: menuY),
            dot: dot, dark: dark, titles: names)
    }
}

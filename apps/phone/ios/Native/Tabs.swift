// The iPhone's tab bar (#1992): UIKit's own, laid over the Slint window, which keeps the
// pages. build.rs compiles this file into a static library the Rust executable links;
// src/platform/ios.rs drives the bar through the C functions at the bottom and hears taps
// and the bar's height through the callbacks it hands over.
import UIKit

/// A tab was tapped: the page it opens, Nav.page's numbering.
public typealias TabTapped = @convention(c) (Int32) -> Void
/// The bar's height above the bottom safe area, in points, which Slint's pages keep clear of.
public typealias BarHeight = @convention(c) (Double) -> Void

/// Tells its owner when UIKit has laid it out, so a new height reaches Slint.
final class Bar: UITabBar {
    var laidOut: (() -> Void)?

    override func layoutSubviews() {
        super.layoutSubviews()
        laidOut?()
    }
}

@MainActor
final class Tabs: NSObject, UITabBarDelegate {
    static let shared = Tabs()

    /// The page each tab opens, in the bar's order: Home, Calendar, Library, Downloads, More.
    static let pages: [Int32] = [0, 4, 1, 2, 3]
    /// SF Symbols for the same tabs; the selected one takes the `.fill` variant.
    static let symbols = ["house", "calendar", "square.stack", "arrow.down.circle", "ellipsis.circle"]
    /// The tab that carries the dot for an unseen update.
    static let dotted = 4

    let bar = Bar()
    var tapped: TabTapped?
    var height: BarHeight?
    var told = -1.0
    var shown = true
    weak var window: UIWindow?

    /// Lays the bar over the app's window, once winit has made it. False until then.
    func install() -> Bool {
        if let window, bar.superview === window {
            window.bringSubviewToFront(bar)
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
            bar.items = zip(Self.pages, Self.symbols).map { page, symbol in
                let item = UITabBarItem(
                    title: nil,
                    image: UIImage(systemName: symbol),
                    selectedImage: UIImage(systemName: symbol + ".fill"))
                item.tag = Int(page)
                return item
            }
            bar.delegate = self
            bar.tintColor = .label
            bar.laidOut = { [weak self] in self?.tellHeight() }
        }
        bar.translatesAutoresizingMaskIntoConstraints = false
        window.addSubview(bar)
        NSLayoutConstraint.activate([
            bar.leadingAnchor.constraint(equalTo: window.leadingAnchor),
            bar.trailingAnchor.constraint(equalTo: window.trailingAnchor),
            bar.bottomAnchor.constraint(equalTo: window.bottomAnchor),
        ])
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

    func update(page: Int32, shown: Bool, dot: Bool, dark: Bool, titles: [String]) {
        guard install() else { return }
        bar.overrideUserInterfaceStyle = dark ? .dark : .light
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
        bar.selectedItem = bar.items?.first { $0.tag == Int(page) }
        bar.items?[Self.dotted].badgeValue = dot ? "" : nil
        show(shown)
    }

    /// Away at once, so a sheet rising from the bottom never slides under it; back with a
    /// short fade.
    func show(_ on: Bool) {
        guard on != shown else { return }
        shown = on
        bar.layer.removeAllAnimations()
        if on {
            bar.isHidden = false
            UIView.animate(withDuration: 0.2) { self.bar.alpha = 1 }
        } else {
            bar.alpha = 0
            bar.isHidden = true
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
        Tabs.shared.tapped = tapped
        Tabs.shared.height = height
    }
}

/// The bar's state: the page that is up, whether the bar shows, the More dot, light or dark,
/// and the five tab titles in the bar's order.
@_cdecl("anibeam_tabs_update")
public func anibeamTabsUpdate(
    _ page: Int32, _ shown: Bool, _ dot: Bool, _ dark: Bool,
    _ titles: UnsafePointer<UnsafePointer<CChar>?>, _ count: Int32
) {
    let names = (0..<Int(count)).map { titles[$0].map { String(cString: $0) } ?? "" }
    MainActor.assumeIsolated {
        Tabs.shared.update(page: page, shown: shown, dot: dot, dark: dark, titles: names)
    }
}

import SwiftUI
import UIKit

/// A colour as numbers, so contrast can be worked out before it reaches a view.
struct RGB: Equatable {
    var r, g, b: Double

    init(_ hex: UInt32) {
        r = Double((hex >> 16) & 255) / 255
        g = Double((hex >> 8) & 255) / 255
        b = Double(hex & 255) / 255
    }

    var color: Color { Color(red: r, green: g, blue: b) }

    private var luminance: Double {
        func lin(_ c: Double) -> Double { c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4) }
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }
    func contrast(_ o: RGB) -> Double {
        let (a, b) = (luminance, o.luminance)
        return (max(a, b) + 0.05) / (min(a, b) + 0.05)
    }
    func mixed(_ o: RGB, _ t: Double) -> RGB {
        var m = self
        m.r += (o.r - r) * t; m.g += (o.g - g) * t; m.b += (o.b - b) * t
        return m
    }
    /// This colour, moved towards `ink` only as far as it takes to read on `ground`.
    func readable(on ground: RGB, towards ink: RGB, ratio: Double) -> RGB {
        var t = 0.0
        while t < 1, mixed(ink, t).contrast(ground) < ratio { t += 0.05 }
        return mixed(ink, min(t, 1))
    }
}

/// One of the phone app's palettes, with the numbers of apps/phone/src/look.rs.
struct Palette: Identifiable {
    let id: String
    let name: String
    let dark: Bool
    let ground, text, dim, accent: RGB
    /// Red, orange, yellow, green, cyan, blue: what the accent can be moved to.
    let hues: [RGB]
    let purple: RGB

    static let all: [Palette] = [
        mk("graphite-dark", "Graphite Glass", true, 0x0e1013, 0xeef2f5, 0x9aa3ad, 0xf2f4f6,
           [0xff7a4d, 0xf0955a, 0xe0b25a, 0x8cc58a, 0x6cc4c0, 0x7fb3d4], 0xb49be0),
        mk("tokyo-night", "Tokyo Night", true, 0x1a1b26, 0xc0caf5, 0x9aa5ce, 0x7aa2f7,
           [0xf7768e, 0xff9e64, 0xe0af68, 0x9ece6a, 0x7dcfff, 0x7aa2f7], 0xbb9af7),
        mk("catppuccin-mocha", "Catppuccin Mocha", true, 0x1e1e2e, 0xcdd6f4, 0xa6adc8, 0xcba6f7,
           [0xf38ba8, 0xfab387, 0xf9e2af, 0xa6e3a1, 0x94e2d5, 0x89b4fa], 0xcba6f7),
        mk("nord", "Nord", true, 0x2e3440, 0xeceff4, 0xc1c8d6, 0x88c0d0,
           [0xbf616a, 0xd08770, 0xebcb8b, 0xa3be8c, 0x8fbcbb, 0x81a1c1], 0xb48ead),
        mk("gruvbox-dark", "Gruvbox Dark", true, 0x282828, 0xebdbb2, 0xbdae93, 0xfabd2f,
           [0xfb4934, 0xfe8019, 0xfabd2f, 0xb8bb26, 0x8ec07c, 0x83a598], 0xd3869b),
        mk("graphite-light", "Graphite Glass Light", false, 0xf4f5f7, 0x14161a, 0x5a626c, 0x1a1c20,
           [0xd4491e, 0xc9692a, 0xb07d12, 0x3f8f45, 0x1f8a86, 0x2f6fa8], 0x7a56c2),
        mk("catppuccin-latte", "Catppuccin Latte", false, 0xeff1f5, 0x4c4f69, 0x6c6f85, 0x8839ef,
           [0xd20f39, 0xfe640b, 0xdf8e1d, 0x40a02b, 0x179299, 0x1e66f5], 0x8839ef),
        mk("gruvbox-light", "Gruvbox Light", false, 0xfbf1c7, 0x3c3836, 0x665c54, 0xaf3a03,
           [0x9d0006, 0xaf3a03, 0xb57614, 0x79740e, 0x427b58, 0x076678], 0x8f3f71),
    ]

    private static func mk(_ id: String, _ name: String, _ dark: Bool, _ ground: UInt32, _ text: UInt32, _ dim: UInt32,
                           _ accent: UInt32, _ hues: [UInt32], _ purple: UInt32) -> Palette {
        Palette(id: id, name: name, dark: dark, ground: RGB(ground), text: RGB(text), dim: RGB(dim),
                accent: RGB(accent), hues: hues.map { RGB($0) }, purple: RGB(purple))
    }
}

/// What the views paint with: a palette and the accent picked over it. Inks used for words
/// are held to 4.5:1 and the marks to 3:1 on the panes they sit on.
struct Pal {
    let dark: Bool
    let ground, surface, raised, text, dim, faint: Color
    let accent, onAccent, accentInk: Color
    let ok, warn, bad, purple: Color

    init(_ p: Palette, accent pick: Int = -1) {
        dark = p.dark
        let pane = p.ground.mixed(p.text, p.dark ? 0.06 : 0.05)
        let lifted = p.ground.mixed(p.text, 0.12)
        let accent = p.hues.indices.contains(pick) ? p.hues[pick] : p.accent
        func ink(_ c: RGB, _ ratio: Double = 4.5) -> Color {
            c.readable(on: lifted, towards: p.dark ? RGB(0xffffff) : RGB(0x000000), ratio: ratio).color
        }
        ground = p.ground.color
        surface = pane.color
        raised = lifted.color
        text = ink(p.text)
        dim = ink(p.dim)
        faint = ink(p.dim, 3)
        self.accent = accent.color
        onAccent = [RGB(0xffffff), RGB(0x0e1013)].max { $0.contrast(accent) < $1.contrast(accent) }!.color
        accentInk = ink(accent)
        ok = ink(p.hues[3], 3)
        warn = ink(p.hues[2], 3)
        bad = ink(p.hues[0])
        purple = ink(p.purple, 3)
    }

    var line: Color { text.opacity(dark ? 0.12 : 0.16) }
    var track: Color { text.opacity(0.18) }
}

private struct PalKey: EnvironmentKey { static let defaultValue = Pal(Palette.all[0]) }
extension EnvironmentValues { var pal: Pal { get { self[PalKey.self] } set { self[PalKey.self] = newValue } } }

/// The Appearance choices, kept as apps/phone/src/look.rs keeps them.
struct Look {
    /// 0 dark, 1 light, 2 follow the phone.
    var mode = 0
    var darkTheme = "graphite-dark"
    var lightTheme = "graphite-light"
    /// -1 is the theme's own accent, 0 to 5 a hue of it.
    var accent = -1
    /// Smaller, Normal, Large, Larger, Largest.
    var size = 1

    mutating func pick(_ p: Palette) {
        if p.dark { darkTheme = p.id } else { lightTheme = p.id }
    }
    func palette(systemDark: Bool) -> Palette {
        let id = mode == 0 || (mode == 2 && systemDark) ? darkTheme : lightTheme
        return Palette.all.first { $0.id == id } ?? Palette.all[0]
    }
    var scheme: ColorScheme? { mode == 0 ? .dark : mode == 1 ? .light : nil }
    /// The app's text size, on top of the phone's own.
    func type(over system: DynamicTypeSize) -> DynamicTypeSize {
        let all = DynamicTypeSize.allCases
        let at = all.firstIndex(of: system)! + size - 1
        return all[min(max(at, 0), all.count - 1)]
    }
}

/// The app's faces: Archivo cuts for words, B612 for figures. Each follows Dynamic Type.
extension Font {
    static let page = custom("Archivo Display", size: 44, relativeTo: .largeTitle)
    static let section = custom("Archivo Display", size: 29, relativeTo: .title)
    static let large = custom("Archivo Display", size: 26, relativeTo: .title2)
    static let heading = custom("Archivo Title", size: 17, relativeTo: .headline)
    static let strong = custom("Archivo UI Strong", size: 15, relativeTo: .subheadline)
    static let normal = custom("Archivo UI", size: 15, relativeTo: .subheadline)
    static let input = custom("Archivo UI", size: 17, relativeTo: .body)
    static let small = custom("Archivo UI", size: 13, relativeTo: .footnote)
    static let smallStrong = custom("Archivo UI Strong", size: 13, relativeTo: .footnote)
    static let figure = custom("B612", size: 12, relativeTo: .footnote)
    static let figureLarge = custom("B612", size: 22, relativeTo: .title2)
}

func registerAppFonts() {
    for u in Bundle.main.urls(forResourcesWithExtension: "ttf", subdirectory: nil) ?? [] {
        CTFontManagerRegisterFontsForURL(u as CFURL, .process, nil)
    }
}

func setupBarFonts() {
    func scaled(_ family: String, _ size: CGFloat, _ style: UIFont.TextStyle, max: CGFloat) -> UIFont {
        let base = UIFont(descriptor: UIFontDescriptor(fontAttributes: [.family: family]), size: size)
        return UIFontMetrics(forTextStyle: style).scaledFont(for: base, maximumPointSize: max)
    }
    UINavigationBar.appearance().largeTitleTextAttributes = [.font: scaled("Archivo Display", 44, .largeTitle, max: 60)]
    UINavigationBar.appearance().titleTextAttributes = [.font: scaled("Archivo UI Strong", 17, .headline, max: 22)]
    UISegmentedControl.appearance().setTitleTextAttributes([.font: scaled("Archivo UI Strong", 13, .footnote, max: 17)], for: .normal)
}

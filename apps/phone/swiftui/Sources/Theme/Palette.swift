import SwiftUI
import UIKit

/// One of the phone app's palettes (apps/phone/src/look.rs): ground, text, dim, accent.
struct Pal {
    let id: String
    let name: String
    let dark: Bool
    let ground: Color, text: Color, dim: Color, accent: Color, ok: Color, onAccent: Color
    var line: Color { text.opacity(dark ? 0.10 : 0.14) }

    static let all: [Pal] = [
        mk("graphite-dark", "Graphite Glass", true, 0x0e1013, 0xeef2f5, 0x9aa3ad, 0xf2f4f6, 0x8cc58a, 0x0e1013),
        mk("tokyo-night", "Tokyo Night", true, 0x1a1b26, 0xc0caf5, 0x9aa5ce, 0x7aa2f7, 0x9ece6a, 0x1a1b26),
        mk("catppuccin-mocha", "Catppuccin Mocha", true, 0x1e1e2e, 0xcdd6f4, 0xa6adc8, 0xcba6f7, 0xa6e3a1, 0x1e1e2e),
        mk("nord", "Nord", true, 0x2e3440, 0xeceff4, 0xc1c8d6, 0x88c0d0, 0xa3be8c, 0x2e3440),
        mk("gruvbox-dark", "Gruvbox Dark", true, 0x282828, 0xebdbb2, 0xbdae93, 0xfabd2f, 0xb8bb26, 0x282828),
        mk("graphite-light", "Graphite Light", false, 0xf4f5f7, 0x14161a, 0x5a626c, 0x1a1c20, 0x3f8f45, 0xffffff),
        mk("catppuccin-latte", "Catppuccin Latte", false, 0xeff1f5, 0x4c4f69, 0x6c6f85, 0x8839ef, 0x40a02b, 0xffffff),
        mk("gruvbox-light", "Gruvbox Light", false, 0xfbf1c7, 0x3c3836, 0x665c54, 0xaf3a03, 0x79740e, 0xffffff),
    ]
    static let standard = all[0]
    static func named(_ id: String?) -> Pal { all.first { $0.id == id } ?? standard }

    private static func mk(_ id: String, _ n: String, _ dark: Bool, _ g: UInt32, _ t: UInt32, _ d: UInt32, _ a: UInt32, _ ok: UInt32, _ onA: UInt32) -> Pal {
        Pal(id: id, name: n, dark: dark, ground: Color(hex: g), text: Color(hex: t), dim: Color(hex: d), accent: Color(hex: a), ok: Color(hex: ok), onAccent: Color(hex: onA))
    }
}

extension Color {
    init(hex: UInt32) {
        self.init(red: Double((hex >> 16) & 255) / 255, green: Double((hex >> 8) & 255) / 255, blue: Double(hex & 255) / 255)
    }
}

private struct PalKey: EnvironmentKey { static let defaultValue = Pal.standard }
extension EnvironmentValues { var pal: Pal { get { self[PalKey.self] } set { self[PalKey.self] = newValue } } }

/// The app's faces: Archivo cuts for text, B612 for figures.
func face(_ size: CGFloat, strong: Bool = false) -> Font {
    if size >= 30 { return .custom("Archivo Display", size: size) }
    if strong && size >= 17 { return .custom("Archivo Title", size: size) }
    return .custom(strong ? "Archivo UI Strong" : "Archivo UI", size: size)
}
func figure(_ size: CGFloat) -> Font { .custom("B612", size: size * 0.95) }

func registerAppFonts() {
    for u in Bundle.main.urls(forResourcesWithExtension: "ttf", subdirectory: nil) ?? [] {
        CTFontManagerRegisterFontsForURL(u as CFURL, .process, nil)
    }
}

func setupNavAppearance() {
    func a(_ fam: String, _ size: CGFloat) -> UIFont {
        UIFont(descriptor: UIFontDescriptor(fontAttributes: [.family: fam]), size: size)
    }
    UINavigationBar.appearance().largeTitleTextAttributes = [.font: a("Archivo Display", 40)]
    UINavigationBar.appearance().titleTextAttributes = [.font: a("Archivo UI Strong", 17)]
}

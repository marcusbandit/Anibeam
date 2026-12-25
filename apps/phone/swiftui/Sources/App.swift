import SwiftUI

@main
struct SkeletonApp: App {
    @State private var store = Store(source: FakeData())

    init() {
        registerAppFonts()
        setupBarFonts()
    }

    var body: some Scene {
        WindowGroup { Dressed { RootView() }.environment(store) }
    }
}

/// Puts the picked palette and text size over everything inside.
struct Dressed<Content: View>: View {
    @Environment(Store.self) var store
    @Environment(\.colorScheme) var scheme
    @Environment(\.dynamicTypeSize) var system
    @ViewBuilder var content: Content

    var body: some View {
        let pal = Pal(store.look.palette(systemDark: scheme == .dark), accent: store.look.accent)
        content
            .environment(\.pal, pal)
            .environment(\.dynamicTypeSize, store.look.type(over: system))
            .tint(pal.accentInk)
            .background(TapOutsideEndsEditing())
            .preferredColorScheme(store.look.scheme)
    }
}

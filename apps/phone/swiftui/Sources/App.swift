import SwiftUI

@main
struct SkeletonApp: App {
    @State private var store = Store(source: FakeData())
    private let pal = Pal.named(UserDefaults.standard.string(forKey: "palette"))

    init() {
        registerAppFonts()
        setupNavAppearance()
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(store)
                .environment(\.pal, pal)
                .preferredColorScheme(pal.dark ? .dark : .light)
        }
    }
}

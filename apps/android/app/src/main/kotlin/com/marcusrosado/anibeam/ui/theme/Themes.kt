package com.marcusrosado.anibeam.ui.theme

import androidx.compose.ui.graphics.Color

// Every theme the desktop ships (`apps/desktop/themes/*.yaml`, base16), and the Slint app's
// Graphite Glass pair, which the desktop does not have. Written out by hand from the files'
// slots base00 to base0E and the slot each names as its accent (base0D when it names none).

private val CatppuccinFrappe = base16("catppuccin-frappe", "Catppuccin Frappe", true, 13, 0x303446, 0x292c3c, 0x414559, 0x51576d, 0x626880, 0xc6d0f5, 0xf2d5cf, 0xbabbf1, 0xe78284, 0xef9f76, 0xe5c890, 0xa6d189, 0x81c8be, 0x8caaee, 0xca9ee6) // i18n: none
private val CatppuccinLatte = base16("catppuccin-latte", "Catppuccin Latte", false, 13, 0xeff1f5, 0xe6e9ef, 0xccd0da, 0xbcc0cc, 0xacb0be, 0x4c4f69, 0xdc8a78, 0x7287fd, 0xd20f39, 0xfe640b, 0xdf8e1d, 0x40a02b, 0x179299, 0x1e66f5, 0x8839ef) // i18n: none
private val CatppuccinMacchiato = base16("catppuccin-macchiato", "Catppuccin Macchiato", true, 13, 0x24273a, 0x1e2030, 0x363a4f, 0x494d64, 0x5b6078, 0xcad3f5, 0xf4dbd6, 0xb7bdf8, 0xed8796, 0xf5a97f, 0xeed49f, 0xa6da95, 0x8bd5ca, 0x8aadf4, 0xc6a0f6) // i18n: none
private val CatppuccinMocha = base16("catppuccin-mocha", "Catppuccin Mocha", true, 13, 0x1e1e2e, 0x181825, 0x313244, 0x45475a, 0x585b70, 0xcdd6f4, 0xf5e0dc, 0xb4befe, 0xf38ba8, 0xfab387, 0xf9e2af, 0xa6e3a1, 0x94e2d5, 0x89b4fa, 0xcba6f7) // i18n: none
private val DiabloDark = base16("diablo-dark", "Diablo", true, 13, 0x15171a, 0x1a1c20, 0x26282c, 0x34363a, 0xa3a3a2, 0xf2f1ee, 0xf5f4f1, 0xf7f6f3, 0xe5534b, 0xf2a516, 0xffd166, 0x3fb96f, 0x3fd6b8, 0x2d81ff, 0x8b5cf6) // i18n: none
private val Dracula = base16("dracula", "Dracula", true, 13, 0x282a36, 0x21222c, 0x44475a, 0x6272a4, 0x9ea8c7, 0xf8f8f2, 0xf8f8f2, 0xffffff, 0xff5555, 0xffb86c, 0xf1fa8c, 0x50fa7b, 0x8be9fd, 0xbd93f9, 0xff79c6) // i18n: none
private val EverforestDarkHard = base16("everforest-dark-hard", "Everforest Dark Hard", true, 13, 0x272e33, 0x2e383c, 0x414b50, 0x859289, 0x9da9a0, 0xd3c6aa, 0xedeada, 0xfffbef, 0xe67e80, 0xe69875, 0xdbbc7f, 0xa7c080, 0x83c092, 0x7fbbb3, 0xd699b6) // i18n: none
private val EverforestDarkMedium = base16("everforest-dark-medium", "Everforest Dark Medium", true, 13, 0x2d353b, 0x343f44, 0x3d484d, 0x475258, 0x7a8478, 0x859289, 0x9da9a0, 0xd3c6aa, 0xe67e80, 0xe69875, 0xdbbc7f, 0xa7c080, 0x83c092, 0x7fbbb3, 0xd699b6) // i18n: none
private val EverforestDarkSoft = base16("everforest-dark-soft", "Everforest Dark Soft", true, 13, 0x333c43, 0x3a464c, 0x4d5960, 0x859289, 0x9da9a0, 0xd3c6aa, 0xddd8be, 0xf3ead3, 0xe67e80, 0xe69875, 0xdbbc7f, 0xa7c080, 0x83c092, 0x7fbbb3, 0xd699b6) // i18n: none
private val EverforestLightHard = base16("everforest-light-hard", "Everforest Light Hard", false, 13, 0xfffbef, 0xf8f5e4, 0xedeada, 0x939f91, 0x829181, 0x5c6a72, 0x414b50, 0x272e33, 0xf85552, 0xf57d26, 0xdfa000, 0x8da101, 0x35a77c, 0x3a94c5, 0xdf69ba) // i18n: none
private val EverforestLightMedium = base16("everforest-light-medium", "Everforest Light Medium", false, 13, 0xfdf6e3, 0xf4f0d9, 0xe6e2cc, 0x939f91, 0x829181, 0x5c6a72, 0x475258, 0x2d353b, 0xf85552, 0xf57d26, 0xdfa000, 0x8da101, 0x35a77c, 0x3a94c5, 0xdf69ba) // i18n: none
private val EverforestLightSoft = base16("everforest-light-soft", "Everforest Light Soft", false, 13, 0xf3ead3, 0xeae4ca, 0xddd8be, 0x939f91, 0x829181, 0x5c6a72, 0x4d5960, 0x333c43, 0xf85552, 0xf57d26, 0xdfa000, 0x8da101, 0x35a77c, 0x3a94c5, 0xdf69ba) // i18n: none
private val GruvboxDarkHard = base16("gruvbox-dark-hard", "Gruvbox Dark Hard", true, 13, 0x1d2021, 0x3c3836, 0x504945, 0x665c54, 0xbdae93, 0xd5c4a1, 0xebdbb2, 0xfbf1c7, 0xfb4934, 0xfe8019, 0xfabd2f, 0xb8bb26, 0x8ec07c, 0x83a598, 0xd3869b) // i18n: none
private val GruvboxDarkMedium = base16("gruvbox-dark-medium", "Gruvbox Dark Medium", true, 13, 0x282828, 0x3c3836, 0x504945, 0x665c54, 0xbdae93, 0xd5c4a1, 0xebdbb2, 0xfbf1c7, 0xfb4934, 0xfe8019, 0xfabd2f, 0xb8bb26, 0x8ec07c, 0x83a598, 0xd3869b) // i18n: none
private val GruvboxDarkSoft = base16("gruvbox-dark-soft", "Gruvbox Dark Soft", true, 13, 0x32302f, 0x3c3836, 0x504945, 0x665c54, 0xbdae93, 0xd5c4a1, 0xebdbb2, 0xfbf1c7, 0xfb4934, 0xfe8019, 0xfabd2f, 0xb8bb26, 0x8ec07c, 0x83a598, 0xd3869b) // i18n: none
private val GruvboxLightHard = base16("gruvbox-light-hard", "Gruvbox Light Hard", false, 13, 0xf9f5d7, 0xebdbb2, 0xd5c4a1, 0xbdae93, 0x665c54, 0x504945, 0x3c3836, 0x282828, 0x9d0006, 0xaf3a03, 0xb57614, 0x79740e, 0x427b58, 0x076678, 0x8f3f71) // i18n: none
private val GruvboxLightMedium = base16("gruvbox-light-medium", "Gruvbox Light Medium", false, 13, 0xfbf1c7, 0xebdbb2, 0xd5c4a1, 0xbdae93, 0x665c54, 0x504945, 0x3c3836, 0x282828, 0x9d0006, 0xaf3a03, 0xb57614, 0x79740e, 0x427b58, 0x076678, 0x8f3f71) // i18n: none
private val GruvboxLightSoft = base16("gruvbox-light-soft", "Gruvbox Light Soft", false, 13, 0xf2e5bc, 0xebdbb2, 0xd5c4a1, 0xbdae93, 0x665c54, 0x504945, 0x3c3836, 0x282828, 0x9d0006, 0xaf3a03, 0xb57614, 0x79740e, 0x427b58, 0x076678, 0x8f3f71) // i18n: none
private val KanagawaDragon = base16("kanagawa-dragon", "Kanagawa Dragon", true, 13, 0x181616, 0x282727, 0x393836, 0x625e5a, 0x737c73, 0xc5c9c5, 0xc8c093, 0xc5c9c5, 0xc4746e, 0xb6927b, 0xc4b28a, 0x8a9a7b, 0x8ea4a2, 0x8ba4b0, 0xa292a3) // i18n: none
private val Kanagawa = base16("kanagawa", "Kanagawa Wave", true, 13, 0x1f1f28, 0x16161d, 0x223249, 0x54546d, 0x727169, 0xdcd7ba, 0xc8c093, 0x717c7c, 0xc34043, 0xffa066, 0xc0a36e, 0x76946a, 0x6a9589, 0x7e9cd8, 0x957fb8) // i18n: none
private val LobbyDark = base16("lobby-dark", "Lobby Dark", true, 9, 0x1a1511, 0x221b15, 0x2c241c, 0x3d3227, 0x9a8b77, 0xefe6d8, 0xf5ede1, 0xfaf3e8, 0xd96c5f, 0xe8a33d, 0xf2c14e, 0x8fb95a, 0x6fb8b0, 0x7fa8c9, 0xb08ba5) // i18n: none
private val LobbyLight = base16("lobby-light", "Lobby Light", false, 9, 0xeceae4, 0xe4e1d9, 0xd6d2c8, 0xbfbab0, 0x6e675c, 0x262219, 0x1f1c14, 0x17140d, 0xb5443a, 0xa96a14, 0x8a6d1c, 0x4e7a34, 0x2e7368, 0x3d6389, 0x7d5478) // i18n: none
private val NordLight = base16("nord-light", "Nord Light", false, 13, 0xe5e9f0, 0xc2d0e7, 0xb8c5db, 0xaebacf, 0x60728c, 0x2e3440, 0x3b4252, 0x29838d, 0x99324b, 0xac4426, 0x9a7500, 0x4f894c, 0x398eac, 0x3b6ea8, 0x97365b) // i18n: none
private val Nord = base16("nord", "Nord", true, 13, 0x2e3440, 0x3b4252, 0x434c5e, 0x4c566a, 0xd8dee9, 0xe5e9f0, 0xeceff4, 0x8fbcbb, 0xbf616a, 0xd08770, 0xebcb8b, 0xa3be8c, 0x88c0d0, 0x81a1c1, 0xb48ead) // i18n: none
private val Onedark = base16("onedark", "OneDark", true, 13, 0x282c34, 0x353b45, 0x3e4451, 0x545862, 0x565c64, 0xabb2bf, 0xb6bdca, 0xc8ccd4, 0xe06c75, 0xd19a66, 0xe5c07b, 0x98c379, 0x56b6c2, 0x61afef, 0xc678dd) // i18n: none
private val SolarizedDark = base16("solarized-dark", "Solarized Dark", true, 13, 0x002b36, 0x073642, 0x586e75, 0x657b83, 0x839496, 0x93a1a1, 0xeee8d5, 0xfdf6e3, 0xdc322f, 0xcb4b16, 0xb58900, 0x859900, 0x2aa198, 0x268bd2, 0x6c71c4) // i18n: none
private val SolarizedLight = base16("solarized-light", "Solarized Light", false, 13, 0xfdf6e3, 0xeee8d5, 0x93a1a1, 0x839496, 0x657b83, 0x586e75, 0x073642, 0x002b36, 0xdc322f, 0xcb4b16, 0xb58900, 0x859900, 0x2aa198, 0x268bd2, 0x6c71c4) // i18n: none
private val TesseraeDark = base16("tesserae-dark", "Graphite Glass", true, 7, 0x0c0d10, 0x16181b, 0x1c1e21, 0x2b2e33, 0x8e959d, 0xeef2f5, 0xf5f7f9, 0xf2f4f6, 0xff7a4d, 0xf0955a, 0xe0b25a, 0x8cc58a, 0x6cc4c0, 0x7fb3d4, 0xb49be0) // i18n: none
private val TesseraeLight = base16("tesserae-light", "Graphite Glass Light", false, 7, 0xe3e6ea, 0xd9dce0, 0xd1d4d9, 0xb6bbc2, 0x4f5862, 0x111418, 0x0b0d10, 0x0b0d10, 0xbe421b, 0xa8551d, 0x8d6110, 0x3d7638, 0x2a7470, 0x28628a, 0x7454a8) // i18n: none
private val TokyoNightDark = base16("tokyo-night-dark", "Tokyo Night Dark", true, 13, 0x1a1b26, 0x16161e, 0x2f3549, 0x444b6a, 0x787c99, 0xa9b1d6, 0xcbccd1, 0xd5d6db, 0xc0caf5, 0xa9b1d6, 0x0db9d7, 0x9ece6a, 0xb4f9f8, 0x2ac3de, 0xbb9af7) // i18n: none
private val TokyoNightLight = base16("tokyo-night-light", "Tokyo Night Light", false, 13, 0xd5d6db, 0xcbccd1, 0xdfe0e5, 0x9699a3, 0x4c505e, 0x343b59, 0x1a1b26, 0x1a1b26, 0x343b58, 0x965027, 0x166775, 0x485e30, 0x3e6968, 0x34548a, 0x5a4a78) // i18n: none
private val TokyoNightMoon = base16("tokyo-night-moon", "Tokyo Night Moon", true, 13, 0x222436, 0x1e2030, 0x2d3f76, 0x3b4261, 0x636da6, 0x828bb8, 0xaeb4d1, 0xc8d3f5, 0xff757f, 0xffc777, 0xffdf77, 0xc3e88d, 0x86e1fc, 0x82aaff, 0xfca7ea) // i18n: none
private val TokyoNightStorm = base16("tokyo-night-storm", "Tokyo Night Storm", true, 13, 0x24283b, 0x16161e, 0x343a52, 0x444b6a, 0x787c99, 0xa9b1d6, 0xcbccd1, 0xd5d6db, 0xc0caf5, 0xa9b1d6, 0x0db9d7, 0x9ece6a, 0xb4f9f8, 0x2ac3de, 0xbb9af7) // i18n: none

/** The Slint app's own dark theme (`apps/phone/src/look.rs`), its surfaces mixed from the ground. */
private val GraphiteDark = glass(
    "graphite-dark", "Graphite Glass", true, // i18n: none
    0x0e1013, 0xeef2f5, 0x9aa3ad, 0x646c75, 0xf2f4f6,
    0xff7a4d, 0xf0955a, 0xe0b25a, 0x8cc58a, 0x6cc4c0, 0x7fb3d4, 0xb49be0,
)
private val GraphiteLight = glass(
    "graphite-light", "Graphite Glass Light", false, // i18n: none
    0xf4f5f7, 0x14161a, 0x5a626c, 0x8b929b, 0x1a1c20,
    0xd4491e, 0xc9692a, 0xb07d12, 0x3f8f45, 0x1f8a86, 0x2f6fa8, 0x7a56c2,
)

private fun glass(id: String, name: String, dark: Boolean, vararg rgb: Long): Palette {
    fun c(i: Int) = Color(0xFF000000 or rgb[i])
    val ground = c(0)
    val ink = if (dark) Color.White else c(1)
    return Palette(
        id, name, dark,
        ground = ground, surface = mix(ground, ink, if (dark) 0.05f else 0.04f), raised = mix(ground, ink, if (dark) 0.1f else 0.08f),
        text = c(1), dim = c(2), faint = c(3), accent = c(4),
        red = c(5), orange = c(6), yellow = c(7), green = c(8), cyan = c(9), blue = c(10), purple = c(11),
    )
}

/** Every theme, Anibeam's first and the rest by name. */
val Themes: List<Palette> = listOf(AnibeamDark, AnibeamLight) +
    listOf(GraphiteDark, GraphiteLight, CatppuccinFrappe, CatppuccinLatte, CatppuccinMacchiato, CatppuccinMocha, DiabloDark, Dracula, EverforestDarkHard, EverforestDarkMedium, EverforestDarkSoft, EverforestLightHard, EverforestLightMedium, EverforestLightSoft, GruvboxDarkHard, GruvboxDarkMedium, GruvboxDarkSoft, GruvboxLightHard, GruvboxLightMedium, GruvboxLightSoft, KanagawaDragon, Kanagawa, LobbyDark, LobbyLight, NordLight, Nord, Onedark, SolarizedDark, SolarizedLight, TesseraeDark, TesseraeLight, TokyoNightDark, TokyoNightLight, TokyoNightMoon, TokyoNightStorm).sortedBy { it.name }

/** The Slint app's names for themes the desktop has too, so a choice made there carries over. */
private val SAME = mapOf(
    "tokyo-night" to "tokyo-night-dark", // i18n: none
    "gruvbox-dark" to "gruvbox-dark-medium", // i18n: none
    "gruvbox-light" to "gruvbox-light-medium", // i18n: none
)

/** The theme by its id, or the first of its kind for one this build does not have. */
fun theme(id: String, dark: Boolean): Palette {
    val wanted = SAME[id] ?: id
    return Themes.firstOrNull { it.id == wanted && it.dark == dark } ?: if (dark) AnibeamDark else AnibeamLight
}

/** The six hues an accent can be moved to, in the Slint app's order. */
val Palette.hues: List<Color> get() = listOf(red, orange, yellow, green, cyan, blue)

fun Palette.withAccent(to: Color) = Palette(
    id, name, dark, ground, surface, raised, text, dim, faint, to, red, orange, yellow, green, cyan, blue, purple,
)

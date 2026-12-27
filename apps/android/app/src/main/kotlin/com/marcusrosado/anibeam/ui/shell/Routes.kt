package com.marcusrosado.anibeam.ui.shell

import androidx.annotation.DrawableRes
import androidx.navigation3.runtime.NavKey
import com.marcusrosado.anibeam.R
import kotlinx.serialization.Serializable

/** Every place the app has. A page is opened with `Nav.open(Route.Show(id))`. */
@Serializable
sealed interface Route : NavKey {
    @Serializable data object Home : Route
    @Serializable data object Schedule : Route
    @Serializable data object Library : Route
    @Serializable data object Discover : Route

    /** A series in the library, by the core's id. */
    @Serializable data class Show(val series: Long) : Route

    /** A show the library does not hold, by its AniList id. */
    @Serializable data class Listing(val anilist: Long) : Route

    /** Show info: every series cut into what needs doing. */
    @Serializable data object Info : Route

    /** What is downloading, and getting more; [query] searches at once. */
    @Serializable data class Downloads(val query: String = "") : Route

    /** A source list an `anibeam://add-repo` link names, to look at before it is trusted; [refused] says why the link cannot be followed. */
    @Serializable data class AddRepo(val url: String, val refused: String = "") : Route

    /** Settings, or one of its sections. */
    @Serializable data class Settings(val section: String = "") : Route

    /** A year of watching added up; 0 is this year. */
    @Serializable data class Stats(val year: Int = 0) : Route

    /** What Anibeam did, newest first. */
    @Serializable data object Activity : Route

    /** The player, over everything. */
    @Serializable data class Player(val file: Long) : Route

    /** The control panel of a linked TV, in place of the player. */
    @Serializable data object Cast : Route

    @Serializable data object Onboarding : Route
}

/** Every place the side menu opens, each with its own pages. The tab bar holds the few picked. */
enum class Tab(val route: Route, val word: String, @param:DrawableRes val icon: Int, @param:DrawableRes val on: Int = icon) {
    Home(Route.Home, "nav-home", R.drawable.ic_house, R.drawable.ic_house_filled),
    Schedule(Route.Schedule, "nav-schedule", R.drawable.ic_calendar, R.drawable.ic_calendar_clock),
    Library(Route.Library, "nav-library", R.drawable.ic_library_big, R.drawable.ic_library_big_filled),
    Discover(Route.Discover, "nav-discover", R.drawable.ic_radio, R.drawable.ic_radio_filled),
    Downloads(Route.Downloads(), "nav-downloads", R.drawable.ic_download),
    Info(Route.Info, "nav-metadata", R.drawable.ic_info),
    Stats(Route.Stats(), "nav-stats", R.drawable.ic_chart_column),
    Activity(Route.Activity, "more-activity", R.drawable.ic_logs),
}

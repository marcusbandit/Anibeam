package com.marcusrosado.anibeam

import com.marcusrosado.anibeam.downloads.Links
import com.marcusrosado.anibeam.player.RoomLink
import com.marcusrosado.anibeam.ui.shell.Route
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RoomLinkTest {
    @Test
    fun `a room link names its code as the desktop reads it`() {
        assertEquals("K7QM2X", RoomLink.code("anibeam://room/K7QM2X"))
        assertEquals("k7qm-2x", RoomLink.code("anibeam://room/k7qm-2x/"))
        assertEquals("K7QM2X", RoomLink.code("anibeam://room/K7QM2X?from=chat"))
        assertEquals("K7QM2X", RoomLink.code("anibeam://room/K7QM2X#now"))
        assertEquals("K7QM2X", RoomLink.code("ANIBEAM://ROOM/K7QM2X"))
        assertEquals("ABCDEFGHJKLMNPQR", RoomLink.code("anibeam://room/ABCDEFGHJKLMNPQR"))
    }

    @Test
    fun `the relay's own link names its code too`() {
        assertEquals("K7QM2X", RoomLink.code("https://rooms.anibeam.app/K7QM2X"))
        assertEquals("K7QM2X", RoomLink.code("https://rooms.anibeam.app/K7QM2X/"))
        assertEquals("K7QM2X", RoomLink.code("https://Rooms.Anibeam.App/K7QM2X?from=chat"))
    }

    @Test
    fun `anything else is no room`() {
        listOf(
            "anibeam://room/",
            "anibeam://room/K7 QM",
            "anibeam://room/K7QM2X/extra",
            "anibeam://room/ABCDEFGHJKLMNPQRS",
            "anibeam://series/12",
            "https://rooms.anibeam.app/",
            "https://rooms.anibeam.app/room/K7QM2X",
            "https://rooms.example.com/K7QM2X",
            "https://example.com/K7QM2X",
            "https://alex@rooms.anibeam.app/K7QM2X",
            "https://rooms.anibeam.app:8443/K7QM2X",
            "http://rooms.anibeam.app/K7QM2X",
            "K7QM2X",
        ).forEach { assertNull(it, RoomLink.code(it)) }
    }

    @Test
    fun `links open the room page and the other links still go where they did`() {
        assertEquals(Route.Room("K7QM2X"), Links.route("anibeam://room/K7QM2X"))
        assertEquals(Route.Room("K7QM2X"), Links.route("https://rooms.anibeam.app/K7QM2X"))
        assertEquals(Route.Downloads(), Links.route("anibeam://downloads"))
        assertTrue(Links.route("anibeam://add-repo?url=https%3A%2F%2Fexample.com%2Frepo.json") is Route.AddRepo)
        assertNull(Links.route("anibeam://series/12"))
        assertNull(Links.route("https://example.com/ABCDEF"))
    }

    @Test
    fun `a paste gives up the code in it, and never a word that is none`() {
        assertEquals("K7QM2X", RoomLink.codeIn("Join me: https://rooms.example.com/K7QM2X."))
        assertEquals("K7QM2X", RoomLink.codeIn("anibeam://room/K7QM2X"))
        assertEquals("K7QM2X", RoomLink.codeIn("  k7q-m2x "))
        assertEquals("K7QM2X", RoomLink.codeIn("the code is K7QM2X!"))
        assertEquals("", RoomLink.codeIn("see you there"))
        assertEquals("", RoomLink.codeIn(""))
    }

    @Test
    fun `typing keeps to the room's letters`() {
        assertEquals("K7QM2X", RoomLink.clean("k7q-m2x0"))
        assertEquals("K7QM2X", RoomLink.clean("https://rooms.example.com/K7QM2X?from=chat"))
        assertEquals("", RoomLink.clean("IO01"))
    }
}

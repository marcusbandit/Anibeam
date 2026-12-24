package com.marcusrosado.anibeam

import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.library.Face
import com.marcusrosado.anibeam.library.countOf
import com.marcusrosado.anibeam.library.placeOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import java.io.File

/** What a poster's tags say: where the show lives, and its count once there is no progress to show. */
class TileTagsTest {
    @Before
    fun words() {
        val catalog = Catalog(File(System.getProperty("anibeam.i18n")!!, "en"))
        Words.source = catalog::word
        Words.changed()
    }

    private fun face(cubes: String = "", here: Boolean = true, hosts: Int = 0, device: String? = null, have: Int = 0, total: Int? = 12, film: Boolean = false, watched: Int? = null) =
        Face(1, "Paper Comet", null, cubes = cubes, here = here, hosts = hosts, device = device, have = have, total = total, film = film, watched = watched)

    @Test
    fun `a show on this phone alone has no place tag`() {
        assertNull(placeOf(face()))
    }

    @Test
    fun `a computer's show says which, and louder when only there`() {
        assertEquals("On Study", placeOf(face(here = false, hosts = 1, device = "Study")))
        assertEquals("Also on Study", placeOf(face(hosts = 1, device = "Study")))
        assertEquals("On 2 computers", placeOf(face(here = false, hosts = 2, device = "Study")))
        assertEquals("Also on 2 computers", placeOf(face(hosts = 2, device = "Study")))
        assertNull(placeOf(face(hosts = 1)))
    }

    @Test
    fun `the count goes on the poster only when there is no progress to show`() {
        // Not started, with files
        assertEquals("4 episodes", countOf(face(cubes = "dddd", have = 4), null))
        // All watched: the show's own count
        assertEquals("12 episodes", countOf(face(cubes = "wwwwwwwwwwww", have = 12), null))
        // Under way: the cubes and the watched line say it
        assertNull(countOf(face(cubes = "wwdd", have = 4), null))
        // A page's own line wins
        assertNull(countOf(face(cubes = "dddd", have = 4), "Airs Friday"))
        // Seen elsewhere, by a tracker: its watched line says how far
        assertNull(countOf(face(cubes = "dddd", have = 4, watched = 3), null))
        // Nothing here and nothing seen
        assertNull(countOf(face(), null))
        assertEquals("Movie", countOf(face(cubes = "d", have = 1, film = true), null))
    }
}

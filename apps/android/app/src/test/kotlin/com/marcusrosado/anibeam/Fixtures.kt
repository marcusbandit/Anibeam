package com.marcusrosado.anibeam

import java.awt.Color
import java.awt.GradientPaint
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO

/** Made-up shows, enough of them to fill a screen. No name here is a real one. */
val NAMES = listOf(
    "Lantern Harbour", "Nine Winters", "The Clockmaker's Apprentice", "Salt and Circuits", "Paper Comet",
    "Orchard of Glass", "Midnight Tram", "A Short History of Rain", "Kitefighters", "Low Tide Radio",
    "Copper Fox Detective Agency", "Snowline", "The Ninth Lighthouse", "Velvet Engine", "Moss and Iron",
)

private val CUBES = listOf("wwwwwwwwwwww", "wwwlldddffff", "wwwwwwmdddgg", "dddddddddddd", "w", "wwwwggggffffffffffffffff", "", "wwwwwwwwwwww")

/** Pictures drawn for the tests: a gradient and a shape in each, so a poster reads as one. */
object Pictures {
    private val dir by lazy { File(System.getProperty("java.io.tmpdir"), "anibeam-test-posters").apply { mkdirs() } }

    fun poster(i: Int, w: Int = 200, h: Int = 300): String = draw("p$i-${w}x$h", w, h, i)

    fun wide(i: Int): String = draw("w$i", 480, 270, i + 7)

    private fun draw(name: String, w: Int, h: Int, seed: Int): String {
        val file = File(dir, "$name.png")
        if (file.exists()) return file.path
        val hues = floatArrayOf(0.58f, 0.03f, 0.33f, 0.75f, 0.12f, 0.92f, 0.48f, 0.66f)
        val hue = hues[seed % hues.size]
        val img = BufferedImage(w, h, BufferedImage.TYPE_INT_RGB)
        val g = img.createGraphics()
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
        g.paint = GradientPaint(0f, 0f, Color.getHSBColor(hue, 0.55f, 0.85f), w.toFloat(), h.toFloat(), Color.getHSBColor(hue + 0.08f, 0.7f, 0.25f))
        g.fillRect(0, 0, w, h)
        g.color = Color(255, 255, 255, 70)
        g.fillOval(w / 5, h / 4, w * 3 / 5, w * 3 / 5)
        g.color = Color(0, 0, 0, 60)
        g.fillRect(0, h * 2 / 3, w, h / 3)
        g.dispose()
        ImageIO.write(img, "png", file)
        return file.path
    }
}

private fun q(s: String) = "\"" + s.replace("\"", "\\\"") + "\""

/**
 * A made-up library as the Library read sends it (`views::library`), [count] series in one
 * flat section, or cut into a few with a franchise stacked when [arranged].
 */
fun someLibrary(count: Int = 24, arranged: Boolean = false, posters: Boolean = false): String {
    val now = System.currentTimeMillis() / 1000
    val ids = (1..count).toList()
    val cols = buildString {
        append("\"dir\":\"\",")
        append("\"id\":[").append(ids.joinToString(",")).append("],")
        append("\"title\":[").append(ids.joinToString(",") { q(NAMES[(it - 1) % NAMES.size]) }).append("],")
        append("\"poster\":[").append(ids.joinToString(",") { if (posters && it % 5 != 3) q(Pictures.poster(it)) else "\"\"" }).append("],")
        append("\"cubes\":[").append(ids.joinToString(",") { q(CUBES[it % CUBES.size]) }).append("],")
        // New, downloading, hidden, a film, matched: one each now and then
        append("\"flags\":[").append(ids.joinToString(",") { i ->
            var f = 64
            if (i % 7 == 2) f = f or 4
            if (i % 9 == 4) f = f or 8
            if (i % 11 == 6) f = f or 1
            if (i % 13 == 5) f = f and 64.inv()
            "$f"
        }).append("],")
        append("\"watched\":[").append(ids.joinToString(",") { if (it % 4 == 0) "-1" else "${it % 12}" }).append("],")
        append("\"total\":[").append(ids.joinToString(",") { if (it % 6 == 0) "-1" else "12" }).append("],")
        append("\"have\":[").append(ids.joinToString(",") { "${it % 13}" }).append("],")
        append("\"score\":[").append(ids.joinToString(",") { if (it % 5 == 0) "-1" else "${60 + it % 35}" }).append("],")
        append("\"list\":[").append(ids.joinToString(",") { listOf(1, 1, 0, 4, 1, 5, 2, 3)[it % 8].toString() }).append("],")
        append("\"next\":[").append(ids.joinToString(",") { if (it % 3 == 1) "${it % 12 + 1}" else "0" }).append("],")
        append("\"next_at\":[").append(ids.joinToString(",") { if (it % 3 == 1) "${now + it * 3700}" else "0" }).append("],")
        append("\"hosts\":[").append(ids.joinToString(",") { "1" }).append("],")
        append("\"on\":[").append(ids.joinToString(",") { "0" }).append("],")
        append("\"devices\":[\"Den\"]")
    }
    val sections = if (!arranged) {
        """[{"box":"","count":$count,"items":[${(0 until count).joinToString(",")}]}]"""
    } else {
        val a = (0 until 4).joinToString(",")
        // The stack holds 4 and 5; the rest run on
        val b = (listOf(-1) + (6 until count / 2)).joinToString(",")
        val c = (count / 2 until count).joinToString(",")
        """[{"box":"Airing","airing":true,"count":4,"fact":{"k":"next","at":${now + 7300}},"items":[$a]},""" +
            """{"box":"Fall 2025","count":${count / 2 - 4},"fact":{"k":"going","n":3},"items":[$b]},""" +
            """{"box":"No date","count":${count - count / 2},"fact":{"k":"files","n":40},"items":[$c]}]"""
    }
    val stacks = if (arranged) ""","stacks":[{"id":"9","title":"Paper Comet Saga","members":[4,5]}]""" else ""
    val marks = if (!arranged && count >= 40) {
        val letters = ids.map { NAMES[(it - 1) % NAMES.size].first().uppercaseChar() }
        val m = letters.withIndex().filter { (i, l) -> i == 0 || letters[i - 1] != l }.joinToString(",") { (i, l) -> """{"at":$i,"text":"$l"}""" }
        ""","marks":[$m]"""
    } else ""
    return """{"tab":"All","sort":"Alpha","direction":"Asc","arrange":"${if (arranged) "Season" else "None"}","group":true,""" +
        """"watched":false,"counts":{"all":$count,"series":${count - 2},"movies":2,"watched":3,"hidden":0},""" +
        """"genres":["Comedy","Drama","Mystery"],"tracked":true,"sections":$sections$stacks$marks,"cards":{$cols}}"""
}

/** An empty tab: Movies with none in it. */
fun emptyTab() =
    """{"tab":"Movies","sort":"Alpha","direction":"Asc","arrange":"None","group":true,"watched":false,""" +
        """"counts":{"all":5,"series":5,"movies":0,"watched":0,"hidden":0},"genres":[],"sections":[],"cards":{}}"""

/** A made-up Home as its read sends it (`views::home`). */
fun someHome(computers: Boolean = true, away: Boolean = false, posters: Boolean = true): String {
    val now = System.currentTimeMillis() / 1000
    val cards = (1..16).joinToString(",") { i ->
        val poster = if (posters && i % 6 != 5) ""","poster":${q(Pictures.poster(i))}""" else ""
        val next = if (i in 5..8) ""","next":{"episode":${i + 2},"at":${now + i * 20000}}""" else ""
        """{"id":$i,"title":${q(NAMES[(i - 1) % NAMES.size])}$poster,"cubes":${q(CUBES[i % CUBES.size])},"watched":${i % 9},"total":12,"have":${i % 13},"score":${7.0 + i % 3 * 0.4},"list":"Watching"$next}"""
    }
    val go = (1..4).joinToString(",") { i ->
        val art = if (posters) ""","art":${q(Pictures.wide(i))}""" else ""
        val resume = if (i == 1) ""","at":0.42,"left":13""" else ""
        val from = if (i == 2) ""","from":"Den"""" else ""
        val about = if (i == 1) ""","synopsis":"A keeper of a harbour light finds the lamp answers back, one ship at a time, and every answer costs a night of sleep."""" else ""
        val logo = if (i == 3 && posters) ""","logo":${q(Pictures.poster(30, 300, 90))}""" else ""
        """{"id":$i,"file":${100 + i},"number":${i + 3},"title":"The ${listOf("Long Night", "Glass Bridge", "Third Bell", "Quiet Tide")[i - 1]}"$resume$art$from$about$logo}"""
    }
    val aired = """{"id":5,"episode":6,"at":${now - 5400},"state":"here","to_watch":2},{"id":6,"episode":3,"at":${now - 40000},"state":"late"},{"id":4,"episode":5,"at":${now - 60000},"state":"downloading"}"""
    val soon = """{"id":7,"episode":9,"at":${now + 3 * 3600},"state":"future"},{"id":8,"episode":2,"at":${now + 30 * 3600},"state":"future","guess":true},{"id":5,"episode":7,"at":${now + 3 * 86400},"state":"future"},{"id":7,"episode":10,"at":${now + 4 * 86400},"state":"future"}"""
    val rec = (20..25).joinToString(",") { i -> """{"anilist":$i,"title":${q(NAMES[i % NAMES.size])}${if (posters) ""","poster":${q(Pictures.poster(i))}""" else ""},"forecast":${60 + i}}""" }
    val c = if (!computers) """{"any":false}""" else if (away) """{"any":true,"away":["Den"]}""" else """{"any":true}"""
    val week = """{"id":5,"kind":"aired","episode":6,"at":${now - 5400}},{"id":9,"kind":"downloaded","at":${now - 86400}},{"id":10,"kind":"aired","episode":2,"at":${now - 3 * 86400}}"""
    val earlier = """{"id":12,"kind":"downloaded","at":${now - 20 * 86400}},{"id":13,"kind":"none"},{"id":14,"kind":"downloaded","at":${now - 40 * 86400}}"""
    val feed = """{"sort":"Recent","shelves":[{"part":"feed-this-week","items":[$week]},{"part":"feed-earlier","items":[$earlier]}]}"""
    return """{"cards":[$cards],"go":[$go],"aired":[$aired],"soon":[$soon],"added":[9,10,11],"recommended":[$rec],""" +
        """"scope":"All","fresh":[12,13,14],"hold":[15,16],"feed":$feed,"computers":$c}"""
}

/** Home with nothing anywhere and no computer. */
fun firstHome() = """{"cards":[],"go":[],"scope":"All","computers":{"any":false},"empty":true}"""

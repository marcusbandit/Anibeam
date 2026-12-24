package com.marcusrosado.anibeam

import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.ui.parts.fit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FitTest {
    @Test
    fun `a flat screen is filled`() {
        val f = fit(379.dp, 104.dp, 12.dp, null)
        assertEquals(3, f.columns)
        assertEquals(0.dp, f.spare)
        assertEquals(1, fit(80.dp, 104.dp, 12.dp, null).columns)
    }

    @Test
    fun `a gap lands on the seam and every tile is one size`() {
        for (seam in 120..600 step 7) {
            val f = fit(732.dp, 104.dp, 12.dp, seam.dp)
            val tile = (732.dp - f.spare - 12.dp * (f.columns - 1)) / f.columns
            assertTrue("$seam: $tile", tile >= 103.9.dp && tile < 220.dp)
            val before = (seam.dp + 6.dp) / (tile + 12.dp)
            assertEquals("$seam", before.toInt().toFloat() + if (before % 1 > 0.5f) 1 else 0, before, 0.01f)
        }
    }
}

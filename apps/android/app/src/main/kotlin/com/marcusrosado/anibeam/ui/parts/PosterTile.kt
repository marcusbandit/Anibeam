package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.Card
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type

/** A series in a grid or a shelf: the poster, how far along it is, and its name. */
@Composable
fun PosterTile(card: Card, onOpen: () -> Unit, modifier: Modifier = Modifier, onHold: (() -> Unit)? = null) {
    Column(modifier.clip(Corner.row).combinedClickable(onClick = onOpen, onLongClick = onHold)) {
        Poster(card.poster, shared = card.id)
        Spacer(Modifier.height(6.dp))
        Cubes(card.cubes)
        Spacer(Modifier.height(6.dp))
        // Two lines whatever the name's length, so a row's tiles are one height
        Text(
            card.title,
            Modifier.fillMaxWidth(),
            style = Type.title.copy(fontSize = Type.ledger.fontSize * 1.1f, lineHeight = Type.ledger.lineHeight),
            color = Look.colors.text,
            minLines = 2,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

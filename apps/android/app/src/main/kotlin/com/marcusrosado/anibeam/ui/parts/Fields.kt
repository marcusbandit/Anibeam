package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr

/** One line to search by: a glass in front, a way to clear it, and Search on the keyboard. */
@Composable
fun SearchField(
    text: String,
    onText: (String) -> Unit,
    hint: String,
    modifier: Modifier = Modifier,
    clear: String = tr("library-clear-search"),
    onClear: () -> Unit = { onText("") },
    onGo: (() -> Unit)? = null,
) {
    val c = MaterialTheme.colorScheme
    val focus = LocalFocusManager.current
    TextField(
        text, onText, modifier,
        placeholder = { Text(hint, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        leadingIcon = { Glyph(R.drawable.ic_search) },
        trailingIcon = if (text.isNotEmpty()) ({ IconTap(R.drawable.ic_x, clear, onClear) }) else null,
        singleLine = true,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { focus.clearFocus(); onGo?.invoke() }),
        shape = CircleShape,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = c.surfaceContainerHigh, unfocusedContainerColor = c.surfaceContainerHigh,
            focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent,
        ),
    )
}

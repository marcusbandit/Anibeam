package com.marcusrosado.anibeam.player

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.PageHead
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets

@Composable
fun PlayerPage(file: Long) = PageHead(tr("nav-player"), Modifier.padding(LocalPageInsets.current).padding(horizontal = 4.dp))

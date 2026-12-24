package com.marcusrosado.anibeam.home

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.TabHead
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets

@Composable
fun HomePage() = TabHead(tr("home-title"), Modifier.padding(LocalPageInsets.current).padding(horizontal = 16.dp))

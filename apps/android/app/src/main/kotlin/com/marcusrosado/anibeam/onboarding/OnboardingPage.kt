package com.marcusrosado.anibeam.onboarding

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.PageHead
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets

@Composable
fun OnboardingPage() = PageHead(tr("nav-settings"), Modifier.padding(LocalPageInsets.current).padding(horizontal = 4.dp))

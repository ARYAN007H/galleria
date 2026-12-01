package com.galleria.android.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesomeMosaic
import androidx.compose.material.icons.rounded.CropOriginal
import androidx.compose.material.icons.rounded.Museum
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.viewmodel.TopTab

@Composable
fun FloatingBottomPill(
    activeTab: TopTab,
    onSelect: (TopTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tokens = LocalGalleriaTokens.current
    val haptic = LocalHapticFeedback.current
    val pillShape = RoundedCornerShape(30.dp)

    Box(
        modifier = modifier
            .navigationBarsPadding()
            .padding(bottom = 12.dp)
            .shadow(
                elevation = 16.dp,
                shape = pillShape,
                ambientColor = Color.Black.copy(alpha = if (tokens.isDark) 0.55f else 0.14f),
                spotColor = Color.Black.copy(alpha = if (tokens.isDark) 0.55f else 0.14f),
            )
            .clip(pillShape)
            .background(tokens.pillBg)
            .border(1.dp, tokens.borderDefault, pillShape)
            .padding(horizontal = 6.dp, vertical = 5.dp),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TopTab.entries.forEach { tab ->
                val selected = tab == activeTab
                val bgColor by animateColorAsState(
                    targetValue = if (selected) tokens.pillActive else Color.Transparent,
                    animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                    label = "pillBg",
                )
                val fgColor by animateColorAsState(
                    targetValue = if (selected) tokens.accent else tokens.textSecondary,
                    animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                    label = "pillFg",
                )
                val itemShape = RoundedCornerShape(24.dp)

                Row(
                    modifier = Modifier
                        .height(46.dp)
                        .clip(itemShape)
                        .background(bgColor)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                        ) {
                            if (!selected) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                onSelect(tab)
                            }
                        }
                        .padding(horizontal = if (selected) 15.dp else 13.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                ) {
                    Icon(
                        imageVector = iconForTab(tab),
                        contentDescription = tab.label,
                        tint = fgColor,
                        modifier = Modifier.size(20.dp),
                    )
                    if (selected) {
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = tab.label,
                            style = MaterialTheme.typography.labelMedium,
                            color = fgColor,
                        )
                    }
                }
            }
        }
    }
}

private fun iconForTab(tab: TopTab): ImageVector = when (tab) {
    TopTab.PHOTOS -> Icons.Rounded.PhotoLibrary
    TopTab.FRAME -> Icons.Rounded.CropOriginal
    TopTab.BOARDS -> Icons.Rounded.AutoAwesomeMosaic
    TopTab.EXHIBIT -> Icons.Rounded.Museum
}

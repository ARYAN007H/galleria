package com.galleria.android.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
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
import androidx.compose.ui.text.font.FontWeight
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
    val pillShape = RoundedCornerShape(32.dp)

    Box(
        modifier = modifier
            .navigationBarsPadding()
            .padding(bottom = 12.dp)
            .shadow(
                elevation = 20.dp,
                shape = pillShape,
                ambientColor = Color.Black.copy(alpha = if (tokens.isDark) 0.62f else 0.16f),
                spotColor = Color.Black.copy(alpha = if (tokens.isDark) 0.62f else 0.16f),
            )
            .clip(pillShape)
            .background(tokens.bgGlassStrong)
            .border(1.dp, tokens.borderDefault, pillShape)
            .padding(horizontal = 6.dp, vertical = 5.dp),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(3.dp),
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.animateContentSize(
                animationSpec = spring(
                    dampingRatio = 0.82f,
                    stiffness = Spring.StiffnessMediumLow,
                ),
            ),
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
                val itemShape = RoundedCornerShape(26.dp)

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
                        .padding(horizontal = if (selected) 16.dp else 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                ) {
                    Icon(
                        imageVector = iconForTab(tab),
                        contentDescription = tab.label,
                        tint = fgColor,
                        modifier = Modifier.size(20.dp),
                    )
                    AnimatedVisibility(
                        visible = selected,
                        enter = fadeIn() + expandHorizontally(
                            animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMediumLow),
                        ),
                        exit = fadeOut() + shrinkHorizontally(
                            animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMediumLow),
                        ),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Spacer(modifier = Modifier.width(7.dp))
                            Text(
                                text = tab.label,
                                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                                color = fgColor,
                                maxLines = 1,
                            )
                        }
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

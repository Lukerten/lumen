.pragma library

function sectionScale(bodyWidth, margin, spacing, leftWidth, centerWidth, rightWidth) {
    const naturalWidth = leftWidth + centerWidth + rightWidth;
    if (naturalWidth === 0)
        return 1;

    const availableWidth = Math.max(0, bodyWidth - 2 * margin);
    const hasLeft = leftWidth > 0;
    const hasCenter = centerWidth > 0;
    const hasRight = rightWidth > 0;
    const sectionGaps = hasCenter
        ? Number(hasLeft) + Number(hasRight)
        : 0;
    const totalScale = Math.min(1, Math.max(0, availableWidth - sectionGaps * spacing) / naturalWidth);
    if (!hasCenter)
        return totalScale;

    const widestSide = Math.max(leftWidth, rightWidth);
    const centeredGaps = hasLeft || hasRight ? 2 * spacing : 0;
    const centeredScale = Math.min(1, Math.max(0, availableWidth - centeredGaps) / (centerWidth + 2 * widestSide));
    return Math.min(totalScale, centeredScale);
}

function centerX(sides) {
    return (sides.bodyWidth - sides.center.width) / 2;
}

function rightGroupX(sides) {
    return sides.bodyWidth - sides.margin - sides.right.width;
}

function spanBetween(sides, startX, startHasBlocks, endX, endHasBlocks) {
    const x = startX + (startHasBlocks ? sides.spacing : 0);
    const end = endX - (endHasBlocks ? sides.spacing : 0);
    return { x: x, width: Math.max(0, end - x) };
}

function leftSpacerSpan(sides, centerShown) {
    if (!centerShown && !sides.left.hasContent && !sides.right.hasContent)
        return { x: 0, width: 0 };

    const leadingStart = sides.rtl ? sides.bodyWidth - sides.margin - sides.left.width : sides.margin;
    const leadingEnd = leadingStart + sides.left.width;
    if (centerShown) {
        return sides.rtl
            ? spanBetween(sides, centerX(sides) + sides.center.width, true, leadingStart, sides.left.hasContent)
            : spanBetween(sides, leadingEnd, sides.left.hasContent, centerX(sides), true);
    }

    const trailingStart = sides.rtl ? sides.margin : rightGroupX(sides);
    const trailingEnd = trailingStart + sides.right.width;
    return sides.rtl
        ? spanBetween(sides, trailingEnd, sides.right.hasContent, leadingStart, sides.left.hasContent)
        : spanBetween(sides, leadingEnd, sides.left.hasContent, trailingStart, sides.right.hasContent);
}

function rightSpacerSpan(sides, centerShown) {
    if (!centerShown)
        return { x: 0, width: 0 };
    const centerEnd = centerX(sides) + sides.center.width;
    const trailingStart = sides.rtl ? sides.margin : rightGroupX(sides);
    const trailingEnd = trailingStart + sides.right.width;
    return sides.rtl
        ? spanBetween(sides, trailingEnd, sides.right.hasContent, centerX(sides), true)
        : spanBetween(sides, centerEnd, true, trailingStart, sides.right.hasContent);
}

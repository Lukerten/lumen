.pragma library

function isCenterShown(sides) {
    if (!sides.center.hasContent)
        return false;
    const widestSide = Math.max(sides.left.width, sides.right.width);
    return sides.center.width + 2 * (sides.margin + sides.spacing + widestSide) <= sides.bodyWidth;
}

function centerX(sides) {
    return (sides.bodyWidth - sides.center.width) / 2;
}

function rightGroupX(sides) {
    return sides.bodyWidth - sides.margin - sides.right.width;
}

function leftGroupEnd(sides) {
    return sides.margin + sides.left.width;
}

function spanBetween(sides, startX, startHasBlocks, endX, endHasBlocks) {
    const x = startX + (startHasBlocks ? sides.spacing : 0);
    const end = endX - (endHasBlocks ? sides.spacing : 0);
    return { x: x, width: end - x };
}

function leftSpacerSpan(sides, centerShown) {
    if (!centerShown && !sides.left.hasContent && !sides.right.hasContent)
        return { x: 0, width: 0 };
    const nextX = centerShown ? centerX(sides) : rightGroupX(sides);
    const next = centerShown ? sides.center : sides.right;
    return spanBetween(sides, leftGroupEnd(sides), sides.left.hasContent, nextX, next.hasContent);
}

function rightSpacerSpan(sides, centerShown) {
    if (!centerShown)
        return { x: 0, width: 0 };
    const centerEnd = centerX(sides) + sides.center.width;
    return spanBetween(sides, centerEnd, true, rightGroupX(sides), sides.right.hasContent);
}

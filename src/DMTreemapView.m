#import "DMTreemapView.h"
#import "DMScanner.h"

#import <math.h>
#import <stdlib.h>

static const NSUInteger DMMaxTiles = 48;

@implementation DMTreemapItem
@end

static CGFloat DMWorstRatio(const CGFloat *areas, NSUInteger start, NSUInteger end, CGFloat area, CGFloat side) {
    CGFloat thick = area / side;
    CGFloat worst = 1.0;
    for (NSUInteger i = start; i < end; i++) {
        CGFloat len = areas[i] / thick;
        if (len <= 0) {
            continue;
        }
        CGFloat ratio = thick > len ? thick / len : len / thick;
        if (ratio > worst) {
            worst = ratio;
        }
    }
    return worst;
}

void DMSquarify(const CGFloat *areas, NSUInteger count, CGRect bounds, CGRect *rectsOut) {
    if (count == 0) {
        return;
    }
    CGFloat total = 0;
    for (NSUInteger i = 0; i < count; i++) {
        total += areas[i];
    }
    if (total <= 0 || bounds.size.width <= 0 || bounds.size.height <= 0) {
        for (NSUInteger i = 0; i < count; i++) {
            rectsOut[i] = CGRectZero;
        }
        return;
    }

    CGFloat *scaled = (CGFloat *)calloc(count, sizeof(CGFloat));
    if (!scaled) {
        for (NSUInteger i = 0; i < count; i++) {
            rectsOut[i] = CGRectZero;
        }
        return;
    }
    CGFloat scale = bounds.size.width * bounds.size.height / total;
    for (NSUInteger i = 0; i < count; i++) {
        scaled[i] = areas[i] * scale;
    }

    CGFloat x = bounds.origin.x;
    CGFloat y = bounds.origin.y;
    CGFloat w = bounds.size.width;
    CGFloat h = bounds.size.height;
    NSUInteger i = 0;
    while (i < count) {
        CGFloat side = MIN(w, h);
        if (side <= 0.0001) {
            for (NSUInteger k = i; k < count; k++) {
                rectsOut[k] = CGRectZero;
            }
            break;
        }
        NSUInteger j = i + 1;
        CGFloat rowArea = scaled[i];
        CGFloat best = DMWorstRatio(scaled, i, j, rowArea, side);
        while (j < count) {
            CGFloat nextArea = rowArea + scaled[j];
            CGFloat ratio = DMWorstRatio(scaled, i, j + 1, nextArea, side);
            if (ratio > best) {
                break;
            }
            rowArea = nextArea;
            best = ratio;
            j++;
        }
        CGFloat thick = rowArea / side;
        if (thick <= 0) {
            for (NSUInteger k = i; k < count; k++) {
                rectsOut[k] = CGRectZero;
            }
            break;
        }
        CGFloat off = 0;
        if (w >= h) {
            for (NSUInteger k = i; k < j; k++) {
                CGFloat hh = scaled[k] / thick;
                rectsOut[k] = CGRectMake(x, y + off, thick, hh);
                off += hh;
            }
            x += thick;
            w -= thick;
        } else {
            for (NSUInteger k = i; k < j; k++) {
                CGFloat ww = scaled[k] / thick;
                rectsOut[k] = CGRectMake(x + off, y, ww, thick);
                off += ww;
            }
            y += thick;
            h -= thick;
        }
        i = j;
    }
    free(scaled);
}

@interface DMLayoutTile : NSObject
@property (nonatomic) CGRect rect;
@property (nonatomic, strong) DMTreemapItem *item;
@property (nonatomic, strong) NSColor *color;
@end

@implementation DMLayoutTile
@end

@implementation DMTreemapView {
    NSArray<DMTreemapItem *> *_items;
    NSArray<DMLayoutTile *> *_layout;
}

- (instancetype)initWithFrame:(NSRect)frameRect {
    if ((self = [super initWithFrame:frameRect])) {
        _selectedRow = -1;
        _items = @[];
        _layout = @[];
    }
    return self;
}

- (BOOL)isFlipped {
    return NO;
}

- (void)setItems:(NSArray<DMTreemapItem *> *)items {
    _items = [items copy] ?: @[];
    [self rebuildLayout];
    [self setNeedsDisplay:YES];
}

- (void)setSelectedRow:(NSInteger)selectedRow {
    if (_selectedRow == selectedRow) {
        return;
    }
    _selectedRow = selectedRow;
    [self setNeedsDisplay:YES];
}

- (void)setFrameSize:(NSSize)newSize {
    [super setFrameSize:newSize];
    [self rebuildLayout];
}

- (NSArray<NSColor *> *)palette {
    static NSArray<NSColor *> *palette = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        palette = @[
            [NSColor colorWithSRGBRed:0.00 green:0.48 blue:1.00 alpha:1], // blue
            [NSColor colorWithSRGBRed:1.00 green:0.58 blue:0.00 alpha:1], // orange
            [NSColor colorWithSRGBRed:1.00 green:0.18 blue:0.33 alpha:1], // pink
            [NSColor colorWithSRGBRed:0.20 green:0.78 blue:0.35 alpha:1], // green
            [NSColor colorWithSRGBRed:0.69 green:0.32 blue:0.87 alpha:1], // purple
            [NSColor colorWithSRGBRed:0.19 green:0.69 blue:0.78 alpha:1], // teal
            [NSColor colorWithSRGBRed:0.35 green:0.34 blue:0.84 alpha:1], // indigo
            [NSColor colorWithSRGBRed:0.64 green:0.52 blue:0.37 alpha:1], // brown
        ];
    });
    return palette;
}

- (void)rebuildLayout {
    [self removeAllToolTips];
    NSMutableArray<DMTreemapItem *> *tiles = [NSMutableArray array];
    NSInteger layoutIndex = 0;
    unsigned long long rest = 0;

    NSArray<DMTreemapItem *> *sorted = [_items sortedArrayUsingComparator:^NSComparisonResult(DMTreemapItem *a, DMTreemapItem *b) {
        if (a.size != b.size) {
            return a.size > b.size ? NSOrderedAscending : NSOrderedDescending;
        }
        return [a.name localizedCaseInsensitiveCompare:b.name];
    }];
    for (DMTreemapItem *item in sorted) {
        if (item.size == 0) {
            continue;
        }
        if (tiles.count < DMMaxTiles) {
            [tiles addObject:item];
        } else {
            rest += item.size;
        }
    }
    if (rest > 0) {
        DMTreemapItem *bucket = [DMTreemapItem new];
        bucket.name = @"smaller items";
        bucket.size = rest;
        bucket.rowIndex = -1;
        [tiles addObject:bucket];
    }

    NSMutableArray<DMLayoutTile *> *layout = [NSMutableArray array];
    CGRect bounds = CGRectInset(self.bounds, 8, 8);
    if (tiles.count > 0 && bounds.size.width > 4 && bounds.size.height > 4) {
        NSUInteger count = tiles.count;
        CGFloat *areas = (CGFloat *)calloc(count, sizeof(CGFloat));
        CGRect *rects = (CGRect *)calloc(count, sizeof(CGRect));
        if (areas && rects) {
            for (NSUInteger i = 0; i < count; i++) {
                areas[i] = (CGFloat)tiles[i].size;
            }
            DMSquarify(areas, count, bounds, rects);
            NSArray<NSColor *> *palette = [self palette];
            for (NSUInteger i = 0; i < count; i++) {
                if (rects[i].size.width < 1 || rects[i].size.height < 1) {
                    continue;
                }
                DMLayoutTile *tile = [DMLayoutTile new];
                tile.rect = rects[i];
                tile.item = tiles[i];
                if (tiles[i].rowIndex < 0) {
                    tile.color = [NSColor colorWithSRGBRed:0.60 green:0.60 blue:0.65 alpha:1];
                } else {
                    tile.color = palette[(NSUInteger)layoutIndex % palette.count];
                    layoutIndex++;
                }
                [layout addObject:tile];
                [self addToolTipRect:rects[i] owner:self userData:NULL];
            }
        }
        free(areas);
        free(rects);
    }
    _layout = layout;
}

static void DMDrawTileLine(NSString *text, CGRect rect, NSFont *font, NSShadow *shadow) {
    if (text.length == 0 || rect.size.width < 8) {
        return;
    }
    NSMutableParagraphStyle *ps = [NSMutableParagraphStyle new];
    ps.lineBreakMode = NSLineBreakByTruncatingTail;
    NSDictionary *attrs = @{
        NSFontAttributeName: font,
        NSForegroundColorAttributeName: [NSColor whiteColor],
        NSParagraphStyleAttributeName: ps,
        NSShadowAttributeName: shadow,
    };
    [text drawWithRect:rect
               options:NSStringDrawingUsesLineFragmentOrigin | NSStringDrawingTruncatesLastVisibleLine
            attributes:attrs];
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    if (!_layout) {
        [self rebuildLayout];
    }
    if (_layout.count == 0) {
        NSDictionary *attrs = @{
            NSFontAttributeName: [NSFont systemFontOfSize:13],
            NSForegroundColorAttributeName: [NSColor secondaryLabelColor],
        };
        NSString *message = @"Nothing to map";
        NSSize size = [message sizeWithAttributes:attrs];
        NSPoint point = NSMakePoint(round((NSWidth(self.bounds) - size.width) / 2),
                                    round((NSHeight(self.bounds) - size.height) / 2));
        [message drawAtPoint:point withAttributes:attrs];
        return;
    }

    NSShadow *shadow = [NSShadow new];
    shadow.shadowOffset = NSMakeSize(0, -1);
    shadow.shadowBlurRadius = 2;
    shadow.shadowColor = [NSColor colorWithCalibratedWhite:0 alpha:0.28];
    NSFont *nameFont = [NSFont systemFontOfSize:12 weight:NSFontWeightSemibold];
    NSFont *sizeFont = [NSFont monospacedDigitSystemFontOfSize:11 weight:NSFontWeightRegular];

    for (DMLayoutTile *tile in _layout) {
        CGRect r = CGRectInset(tile.rect, 1, 1);
        if (r.size.width < 1 || r.size.height < 1) {
            continue;
        }
        NSBezierPath *path = [NSBezierPath bezierPathWithRoundedRect:r xRadius:4 yRadius:4];
        [tile.color setFill];
        [path fill];

        if (tile.item.rowIndex >= 0 && tile.item.rowIndex == _selectedRow) {
            NSBezierPath *sel = [NSBezierPath bezierPathWithRoundedRect:CGRectInset(r, 1.5, 1.5) xRadius:3 yRadius:3];
            [sel setLineWidth:2];
            [[NSColor colorWithCalibratedWhite:1 alpha:0.95] setStroke];
            [sel stroke];
        }

        if (r.size.width > 60 && r.size.height > 22 && tile.item.name.length > 0) {
            CGFloat left = CGRectGetMinX(r) + 7;
            CGFloat width = CGRectGetWidth(r) - 14;
            CGFloat nameHeight = ceil(nameFont.ascender - nameFont.descender + nameFont.leading);
            CGRect nameRect = CGRectMake(left, CGRectGetMaxY(r) - 6 - nameHeight, width, nameHeight);
            DMDrawTileLine(tile.item.name, nameRect, nameFont, shadow);
            if (r.size.height > 40) {
                NSString *sizeText = DMFormatSize(tile.item.size);
                CGFloat sizeHeight = ceil(sizeFont.ascender - sizeFont.descender + sizeFont.leading);
                CGRect sizeRect = CGRectMake(left, CGRectGetMinY(nameRect) - sizeHeight, width, sizeHeight);
                DMDrawTileLine(sizeText, sizeRect, sizeFont, shadow);
            }
        }
    }
}

- (DMLayoutTile *)tileAtPoint:(NSPoint)point {
    for (DMLayoutTile *tile in _layout) {
        if (NSPointInRect(point, tile.rect)) {
            return tile;
        }
    }
    return nil;
}

- (void)mouseDown:(NSEvent *)event {
    NSPoint point = [self convertPoint:event.locationInWindow fromView:nil];
    DMLayoutTile *tile = [self tileAtPoint:point];
    if (!tile || tile.item.rowIndex < 0) {
        return;
    }
    NSInteger row = tile.item.rowIndex;
    if (_selectedRow != row) {
        _selectedRow = row;
        [self setNeedsDisplay:YES];
        if ([self.delegate respondsToSelector:@selector(treemapView:didSelectRow:)]) {
            [self.delegate treemapView:self didSelectRow:row];
        }
    }
    if (event.clickCount >= 2 && [self.delegate respondsToSelector:@selector(treemapView:didActivateRow:)]) {
        [self.delegate treemapView:self didActivateRow:row];
    }
}

- (NSString *)view:(NSView *)view stringForToolTip:(NSToolTipTag)tag point:(NSPoint)point userData:(void *)data {
    (void)view;
    (void)tag;
    (void)data;
    DMLayoutTile *tile = [self tileAtPoint:point];
    if (!tile) {
        return nil;
    }
    if (tile.item.rowIndex < 0) {
        return [NSString stringWithFormat:@"%@ — %@", tile.item.name, DMFormatSize(tile.item.size)];
    }
    return [NSString stringWithFormat:@"%@ — %@\n%@", tile.item.name, DMFormatSize(tile.item.size), tile.item.fullPath ?: @""];
}

@end

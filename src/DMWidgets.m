#import "DMWidgets.h"
#import <math.h>

static CGFloat DMTextHeight(NSFont *font) {
    return ceil(font.ascender - font.descender + font.leading) + 1;
}

NSTextField *DMMakeLabel(NSFont *font, NSColor *color, NSTextAlignment alignment) {
    NSTextField *field = [[NSTextField alloc] initWithFrame:NSZeroRect];
    field.bezeled = NO;
    field.drawsBackground = NO;
    field.editable = NO;
    field.selectable = NO;
    field.font = font ?: [NSFont systemFontOfSize:13];
    field.textColor = color ?: [NSColor labelColor];
    field.alignment = alignment;
    [[field cell] setLineBreakMode:NSLineBreakByTruncatingTail];
    [[field cell] setScrollable:NO];
    return field;
}

// ---------------------------------------------------------------------------
#pragma mark - DMCellView

@implementation DMCellView

- (instancetype)initWithIcon:(BOOL)showsIcon detail:(BOOL)showsDetail alignment:(NSTextAlignment)alignment {
    if ((self = [super initWithFrame:NSZeroRect])) {
        _titleBaseColor = [NSColor labelColor];
        _detailBaseColor = [NSColor secondaryLabelColor];

        _titleLabel = DMMakeLabel([NSFont systemFontOfSize:13], _titleBaseColor, alignment);
        [self addSubview:_titleLabel];

        if (showsIcon) {
            _iconView = [[NSImageView alloc] initWithFrame:NSZeroRect];
            _iconView.imageScaling = NSImageScaleProportionallyDown;
            [self addSubview:_iconView];
        }
        if (showsDetail) {
            _detailLabel = DMMakeLabel([NSFont monospacedDigitSystemFontOfSize:11 weight:NSFontWeightRegular],
                                       _detailBaseColor, NSTextAlignmentRight);
            [self addSubview:_detailLabel];
        }
    }
    return self;
}

- (void)configureTitle:(NSString *)title
                detail:(NSString *)detail
                 image:(NSImage *)image
            titleColor:(NSColor *)titleColor
           detailColor:(NSColor *)detailColor {
    _titleLabel.stringValue = title ?: @"";
    _titleBaseColor = titleColor ?: [NSColor labelColor];
    _iconView.image = image;
    _iconView.hidden = (image == nil);
    _detailLabel.stringValue = detail ?: @"";
    _detailLabel.hidden = (detail == nil);
    _detailBaseColor = detailColor ?: [NSColor secondaryLabelColor];
    [self applyColors];
    [self layoutContents];
}

- (void)applyColors {
    BOOL emphasized = (self.backgroundStyle == NSBackgroundStyleEmphasized);
    NSColor *alternate = [NSColor alternateSelectedControlTextColor];
    _titleLabel.textColor = emphasized ? alternate : _titleBaseColor;
    _detailLabel.textColor = emphasized ? alternate : _detailBaseColor;
}

- (void)setBackgroundStyle:(NSBackgroundStyle)backgroundStyle {
    [super setBackgroundStyle:backgroundStyle];
    [self applyColors];
}

- (void)setFrameSize:(NSSize)newSize {
    [super setFrameSize:newSize];
    [self layoutContents];
}

- (void)layoutContents {
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (w <= 0 || h <= 0) {
        return;
    }
    CGFloat x = 6;
    if (_iconView != nil && !_iconView.hidden) {
        CGFloat iconSize = 16;
        x = 4;
        _iconView.frame = NSMakeRect(x, round((h - iconSize) / 2), iconSize, iconSize);
        x += iconSize + 4;
    }
    CGFloat rightPad = 6;
    CGFloat detailWidth = 0;
    if (_detailLabel != nil && !_detailLabel.hidden) {
        detailWidth = 50;
        _detailLabel.frame = NSMakeRect(w - detailWidth - 4, round((h - 15) / 2), detailWidth, 15);
    }
    CGFloat titleHeight = DMTextHeight(_titleLabel.font);
    CGFloat titleWidth = MAX(0, w - x - rightPad - (detailWidth > 0 ? detailWidth + 6 : 0));
    _titleLabel.frame = NSMakeRect(x, round((h - titleHeight) / 2), titleWidth, titleHeight);
}

@end

#pragma mark - DMPercentCellView

@implementation DMPercentCellView {
    NSTextField *_percentLabel;
    double _percent;
    BOOL _folder;
    BOOL _emphasized;
}

- (instancetype)initWithFrame:(NSRect)frameRect {
    if ((self = [super initWithFrame:frameRect])) {
        _percentLabel = DMMakeLabel([NSFont monospacedDigitSystemFontOfSize:12 weight:NSFontWeightRegular],
                                    [NSColor secondaryLabelColor],
                                    NSTextAlignmentRight);
        [self addSubview:_percentLabel];
        _percent = 0;
        _folder = NO;
        _emphasized = NO;
    }
    return self;
}

- (void)refreshEmphasis {
    _emphasized = (self.backgroundStyle == NSBackgroundStyleEmphasized);
}

- (void)applyColors {
    _percentLabel.textColor = _emphasized ? [NSColor alternateSelectedControlTextColor] : [NSColor secondaryLabelColor];
}

- (void)configurePercent:(double)percent folder:(BOOL)folder {
    _percent = isfinite(percent) ? fmin(fmax(percent, 0.0), 100.0) : 0.0;
    _folder = folder;
    _percentLabel.stringValue = [NSString stringWithFormat:@"%.1f%%", _percent];
    [self refreshEmphasis];
    [self applyColors];
    [self layoutContents];
    [self setNeedsDisplay:YES];
}

- (void)setBackgroundStyle:(NSBackgroundStyle)backgroundStyle {
    [super setBackgroundStyle:backgroundStyle];
    [self refreshEmphasis];
    [self applyColors];
    [self setNeedsDisplay:YES];
}

- (void)setFrameSize:(NSSize)newSize {
    [super setFrameSize:newSize];
    [self layoutContents];
    [self setNeedsDisplay:YES];
}

- (void)layoutContents {
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (w <= 0 || h <= 0) {
        return;
    }
    CGFloat labelWidth = 48;
    CGFloat labelHeight = DMTextHeight(_percentLabel.font);
    _percentLabel.frame = NSMakeRect(w - labelWidth - 4, round((h - labelHeight) / 2), labelWidth, labelHeight);
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (w <= 0 || h <= 0) {
        return;
    }
    CGFloat labelWidth = 48;
    CGFloat barX = 5;
    CGFloat barRight = w - labelWidth - 8;
    CGFloat barWidth = barRight - barX;
    if (barWidth < 4) {
        return;
    }
    CGFloat barHeight = 5;
    NSRect track = NSMakeRect(barX, round((h - barHeight) / 2), barWidth, barHeight);
    NSBezierPath *trackPath = [NSBezierPath bezierPathWithRoundedRect:track xRadius:barHeight / 2 yRadius:barHeight / 2];
    NSColor *trackColor = _emphasized
        ? [NSColor colorWithCalibratedWhite:1 alpha:0.24]
        : [NSColor colorWithCalibratedWhite:0.5 alpha:0.18];
    [trackColor setFill];
    [trackPath fill];

    if (_percent > 0) {
        CGFloat fillWidth = round(barWidth * _percent / 100.0);
        fillWidth = fmin(fmax(fillWidth, 2), barWidth);
        NSRect fillRect = NSMakeRect(barX, track.origin.y, fillWidth, barHeight);
        NSBezierPath *fillPath = [NSBezierPath bezierPathWithRoundedRect:fillRect xRadius:barHeight / 2 yRadius:barHeight / 2];
        NSColor *fillColor;
        if (_emphasized) {
            fillColor = [NSColor colorWithCalibratedWhite:1 alpha:(_folder ? 0.95 : 0.65)];
        } else if (_folder) {
            // Match the treemap's first tile so the visualiser stays on-brand
            // regardless of the user's system accent colour.
            fillColor = [NSColor colorWithSRGBRed:0.00 green:0.48 blue:1.00 alpha:1];
        } else {
            fillColor = [[NSColor secondaryLabelColor] colorWithAlphaComponent:0.55];
        }
        [fillColor setFill];
        [fillPath fill];
    }
}

@end

// ---------------------------------------------------------------------------
#pragma mark - DMWelcomeView

@implementation DMWelcomeView {
    NSImageView *_iconView;
    NSTextField *_titleLabel;
    NSTextField *_subtitleLabel;
    NSTextField *_hintLabel;
    NSButton *_chooseButton;
    NSButton *_homeButton;
}

- (instancetype)initWithFrame:(NSRect)frameRect {
    if ((self = [super initWithFrame:frameRect])) {
        _iconView = [[NSImageView alloc] initWithFrame:NSZeroRect];
        _iconView.image = [NSApplication sharedApplication].applicationIconImage;
        _iconView.imageScaling = NSImageScaleProportionallyUpOrDown;
        [self addSubview:_iconView];

        _titleLabel = DMMakeLabel([NSFont systemFontOfSize:26 weight:NSFontWeightSemibold], [NSColor labelColor], NSTextAlignmentCenter);
        _titleLabel.stringValue = @"Omap";
        [self addSubview:_titleLabel];

        _subtitleLabel = DMMakeLabel([NSFont systemFontOfSize:13], [NSColor secondaryLabelColor], NSTextAlignmentCenter);
        _subtitleLabel.stringValue = @"See where your disk space went.";
        [self addSubview:_subtitleLabel];

        _chooseButton = [[NSButton alloc] initWithFrame:NSZeroRect];
        _chooseButton.bezelStyle = NSBezelStyleRounded;
        _chooseButton.title = @"Choose Folder…";
        _chooseButton.font = [NSFont systemFontOfSize:13];
        _chooseButton.target = self;
        _chooseButton.action = @selector(choosePressed);
        if (@available(macOS 10.14, *)) {
            _chooseButton.bezelColor = [NSColor controlAccentColor];
        }
        [self addSubview:_chooseButton];

        _homeButton = [[NSButton alloc] initWithFrame:NSZeroRect];
        _homeButton.bezelStyle = NSBezelStyleRounded;
        _homeButton.title = @"Home Folder";
        _homeButton.font = [NSFont systemFontOfSize:13];
        _homeButton.target = self;
        _homeButton.action = @selector(homePressed);
        [self addSubview:_homeButton];

        _hintLabel = DMMakeLabel([NSFont systemFontOfSize:11], [NSColor tertiaryLabelColor], NSTextAlignmentCenter);
        _hintLabel.stringValue = @"or drag a folder onto this window";
        [self addSubview:_hintLabel];
        [self layoutContents];
    }
    return self;
}

- (void)choosePressed {
    if (self.onChoose) {
        self.onChoose();
    }
}

- (void)homePressed {
    if (self.onHome) {
        self.onHome();
    }
}

- (void)setFrameSize:(NSSize)newSize {
    [super setFrameSize:newSize];
    [self layoutContents];
}

- (void)layoutContents {
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (w <= 0 || h <= 0) {
        return;
    }
    CGFloat maxWidth = MAX(240, MIN(460, w - 40));
    CGFloat textX = round((w - maxWidth) / 2);
    CGFloat titleH = DMTextHeight(_titleLabel.font);
    CGFloat subtitleH = DMTextHeight(_subtitleLabel.font);
    CGFloat hintH = DMTextHeight(_hintLabel.font);
    CGFloat iconSize = 96;

    CGFloat y = round(h * 0.5) + 92;
    _iconView.frame = NSMakeRect(round((w - iconSize) / 2), y, iconSize, iconSize);
    y -= 12 + titleH;
    _titleLabel.frame = NSMakeRect(textX, y, maxWidth, titleH);
    y -= 2 + subtitleH;
    _subtitleLabel.frame = NSMakeRect(textX, y, maxWidth, subtitleH);
    y -= 26;
    CGFloat chooseW = 146;
    CGFloat homeW = 118;
    CGFloat gap = 10;
    CGFloat buttonsX = round((w - (chooseW + gap + homeW)) / 2);
    _chooseButton.frame = NSMakeRect(buttonsX, y - 30, chooseW, 30);
    _homeButton.frame = NSMakeRect(buttonsX + chooseW + gap, y - 30, homeW, 30);
    _hintLabel.frame = NSMakeRect(textX, y - 30 - 12 - hintH, maxWidth, hintH);
}

@end

// ---------------------------------------------------------------------------
#pragma mark - DMScanningView

@implementation DMScanningView {
    NSImageView *_iconView;
    NSTextField *_titleLabel;
    NSTextField *_pathLabel;
    NSTextField *_countsLabel;
    NSTextField *_bytesLabel;
    NSProgressIndicator *_progress;
    NSButton *_stopButton;
}

- (instancetype)initWithFrame:(NSRect)frameRect {
    if ((self = [super initWithFrame:frameRect])) {
        _iconView = [[NSImageView alloc] initWithFrame:NSZeroRect];
        _iconView.image = [NSApplication sharedApplication].applicationIconImage;
        _iconView.imageScaling = NSImageScaleProportionallyUpOrDown;
        [self addSubview:_iconView];

        _titleLabel = DMMakeLabel([NSFont systemFontOfSize:26 weight:NSFontWeightSemibold],
                                  [NSColor labelColor], NSTextAlignmentCenter);
        _titleLabel.stringValue = @"Scanning…";
        [self addSubview:_titleLabel];

        _pathLabel = DMMakeLabel([NSFont systemFontOfSize:12], [NSColor secondaryLabelColor],
                                 NSTextAlignmentCenter);
        [[_pathLabel cell] setLineBreakMode:NSLineBreakByTruncatingMiddle];
        [self addSubview:_pathLabel];

        _countsLabel = DMMakeLabel([NSFont monospacedDigitSystemFontOfSize:13 weight:NSFontWeightMedium],
                                   [NSColor labelColor], NSTextAlignmentCenter);
        _countsLabel.stringValue = @"0 files";
        [self addSubview:_countsLabel];

        _bytesLabel = DMMakeLabel([NSFont systemFontOfSize:11], [NSColor tertiaryLabelColor],
                                  NSTextAlignmentCenter);
        _bytesLabel.stringValue = @"0 bytes scanned";
        [self addSubview:_bytesLabel];

        _progress = [[NSProgressIndicator alloc] initWithFrame:NSZeroRect];
        [_progress setStyle:NSProgressIndicatorStyleBar];
        [_progress setIndeterminate:YES];
        [_progress setControlSize:NSControlSizeSmall];
        [_progress setDisplayedWhenStopped:YES];
        [self addSubview:_progress];

        _stopButton = [[NSButton alloc] initWithFrame:NSZeroRect];
        _stopButton.bezelStyle = NSBezelStyleRounded;
        _stopButton.title = @"Stop";
        _stopButton.font = [NSFont systemFontOfSize:13];
        _stopButton.target = self;
        _stopButton.action = @selector(stopPressed);
        if (@available(macOS 10.14, *)) {
            _stopButton.bezelColor = [NSColor controlAccentColor];
        }
        [self addSubview:_stopButton];

        [self layoutContents];
    }
    return self;
}

- (void)startWithPath:(NSString *)displayPath fullPath:(NSString *)fullPath {
    _titleLabel.stringValue = @"Scanning…";
    _pathLabel.stringValue = displayPath ?: @"";
    _pathLabel.toolTip = fullPath ?: displayPath;
    _countsLabel.stringValue = @"0 files";
    _bytesLabel.stringValue = @"0 bytes scanned";
    _stopButton.enabled = YES;
    [_progress startAnimation:nil];
    [self setNeedsDisplay:YES];
    [self layoutContents];
}

- (void)updateCounts:(NSString *)countsText bytesText:(NSString *)bytesText {
    _countsLabel.stringValue = countsText ?: @"";
    _bytesLabel.stringValue = bytesText ?: @"";
}

- (void)setStopping {
    _titleLabel.stringValue = @"Stopping…";
    _stopButton.enabled = NO;
}

- (void)stopAnimating {
    [_progress stopAnimation:nil];
    _stopButton.enabled = YES;
}

- (void)stopPressed {
    if (self.onStop) {
        self.onStop();
    }
}

- (void)setFrameSize:(NSSize)newSize {
    [super setFrameSize:newSize];
    [self layoutContents];
}

- (void)layoutContents {
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (w <= 0 || h <= 0) {
        return;
    }
    CGFloat maxWidth = MAX(220, MIN(520, w - 48));
    CGFloat textX = round((w - maxWidth) / 2);
    CGFloat iconSize = 76;
    CGFloat titleH = DMTextHeight(_titleLabel.font);
    CGFloat pathH = DMTextHeight(_pathLabel.font);
    CGFloat countsH = DMTextHeight(_countsLabel.font);
    CGFloat bytesH = DMTextHeight(_bytesLabel.font);
    CGFloat barH = 8;
    CGFloat buttonH = 30;
    CGFloat total = iconSize + 14 + titleH + 4 + pathH + 22 + countsH + 2 + bytesH + 16 + barH + 20 + buttonH;

    CGFloat y = round((h + total) / 2);
    y -= iconSize;
    _iconView.frame = NSMakeRect(round((w - iconSize) / 2), y, iconSize, iconSize);
    y -= 14;
    y -= titleH;
    _titleLabel.frame = NSMakeRect(textX, y, maxWidth, titleH);
    y -= 4;
    y -= pathH;
    _pathLabel.frame = NSMakeRect(textX, y, maxWidth, pathH);
    y -= 22;
    y -= countsH;
    _countsLabel.frame = NSMakeRect(textX, y, maxWidth, countsH);
    y -= 2;
    y -= bytesH;
    _bytesLabel.frame = NSMakeRect(textX, y, maxWidth, bytesH);
    y -= 16;
    CGFloat barW = MIN(300, MAX(160, w - 180));
    y -= barH;
    _progress.frame = NSMakeRect(round((w - barW) / 2), y, barW, barH);
    y -= 20;
    CGFloat buttonW = 104;
    y -= buttonH;
    _stopButton.frame = NSMakeRect(round((w - buttonW) / 2), y, buttonW, buttonH);
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    [[NSColor windowBackgroundColor] setFill];
    NSRectFill(self.bounds);
}

@end

// ---------------------------------------------------------------------------
#pragma mark - DMStatusBarView

@implementation DMStatusBarView {
    NSProgressIndicator *_spinner;
}

- (instancetype)initWithFrame:(NSRect)frameRect {
    if ((self = [super initWithFrame:frameRect])) {
        _leftLabel = DMMakeLabel([NSFont systemFontOfSize:11], [NSColor secondaryLabelColor], NSTextAlignmentLeft);
        [self addSubview:_leftLabel];
        _rightLabel = DMMakeLabel([NSFont systemFontOfSize:11], [NSColor secondaryLabelColor], NSTextAlignmentRight);
        [[_rightLabel cell] setLineBreakMode:NSLineBreakByTruncatingMiddle];
        [self addSubview:_rightLabel];

        _spinner = [[NSProgressIndicator alloc] initWithFrame:NSMakeRect(8, 5, 16, 16)];
        _spinner.style = NSProgressIndicatorStyleSpinning;
        _spinner.controlSize = NSControlSizeSmall;
        _spinner.displayedWhenStopped = NO;
        [self layoutContents];
    }
    return self;
}

- (void)setBusy:(BOOL)busy {
    if (busy) {
        if (!_spinner.superview) {
            [self addSubview:_spinner];
        }
        CGFloat h = self.bounds.size.height;
        _spinner.frame = NSMakeRect(8, round((h - 16) / 2), 16, 16);
        [_spinner startAnimation:nil];
    } else {
        [_spinner stopAnimation:nil];
        [_spinner removeFromSuperview];
    }
}

- (void)setFrameSize:(NSSize)newSize {
    [super setFrameSize:newSize];
    [self layoutContents];
}

- (void)layoutContents {
    CGFloat w = self.bounds.size.width;
    CGFloat h = self.bounds.size.height;
    if (w <= 0 || h <= 0) {
        return;
    }
    CGFloat leftH = DMTextHeight(_leftLabel.font);
    CGFloat rightH = DMTextHeight(_rightLabel.font);
    CGFloat rightW = MIN(300, round(w * 0.38));
    CGFloat rightX = w - rightW - 10;
    _spinner.frame = NSMakeRect(8, round((h - 16) / 2), 16, 16);
    _leftLabel.frame = NSMakeRect(26, round((h - leftH) / 2), MAX(0, rightX - 26 - 10), leftH);
    _rightLabel.frame = NSMakeRect(rightX, round((h - rightH) / 2), rightW, rightH);
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    [[NSColor windowBackgroundColor] setFill];
    NSRectFill(self.bounds);
    [[NSColor colorWithCalibratedWhite:0.5 alpha:0.28] setFill];
    NSRectFill(NSMakeRect(0, NSMaxY(self.bounds) - 1, NSWidth(self.bounds), 1));
}

@end

// ---------------------------------------------------------------------------
#pragma mark - DMDropView

@implementation DMDropView

- (instancetype)initWithFrame:(NSRect)frameRect {
    if ((self = [super initWithFrame:frameRect])) {
        [self registerForDraggedTypes:@[NSFilenamesPboardType]];
    }
    return self;
}

- (NSString *)directoryPathFromDrag:(id<NSDraggingInfo>)sender {
    NSPasteboard *pb = [sender draggingPasteboard];
    NSString *path = nil;
    NSArray *names = [pb propertyListForType:NSFilenamesPboardType];
    if ([names isKindOfClass:[NSArray class]] && names.count > 0) {
        path = names.firstObject;
    } else {
        NSArray *urls = [pb readObjectsForClasses:@[[NSURL class]] options:nil];
        NSURL *url = urls.firstObject;
        if (url.isFileURL) {
            path = url.path;
        }
    }
    if (path.length == 0) {
        return nil;
    }
    BOOL isDir = NO;
    if (![[NSFileManager defaultManager] fileExistsAtPath:path isDirectory:&isDir] || !isDir) {
        return nil;
    }
    return path;
}

- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    return [self directoryPathFromDrag:sender] ? NSDragOperationCopy : NSDragOperationNone;
}

- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender {
    return [self directoryPathFromDrag:sender] ? NSDragOperationCopy : NSDragOperationNone;
}

- (BOOL)prepareForDragOperation:(id<NSDraggingInfo>)sender {
    return [self directoryPathFromDrag:sender] != nil;
}

- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    NSString *path = [self directoryPathFromDrag:sender];
    if (!path) {
        return NO;
    }
    if (self.onDropPath) {
        self.onDropPath(path);
    }
    return YES;
}

@end

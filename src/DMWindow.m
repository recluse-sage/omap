#import "DMWindow.h"
#import "DMScanner.h"
#import "DMWidgets.h"
#import "DMTreemapView.h"

static NSString *const DMToolbarScan = @"OmapScan";
static NSString *const DMToolbarRescan = @"OmapRescan";
static NSString *const DMToolbarStop = @"OmapStop";
static NSString *const DMToolbarReveal = @"OmapReveal";
static NSString *const DMToolbarTrash = @"OmapTrash";
static NSString *const DMToolbarBack = @"OmapBack";
static NSString *const DMToolbarForward = @"OmapForward";
static NSString *const DMToolbarUp = @"OmapUp";

typedef NS_ENUM(NSInteger, DMNavGlyph) {
    DMNavGlyphBack,
    DMNavGlyphForward,
    DMNavGlyphUp,
};

static NSImage *DMNavTemplateImage(DMNavGlyph glyph) {
    NSImage *image = [NSImage imageWithSize:NSMakeSize(16, 16)
                                    flipped:YES
                             drawingHandler:^BOOL(NSRect rect) {
        (void)rect;
        NSBezierPath *path = [NSBezierPath bezierPath];
        path.lineWidth = 1.7;
        path.lineCapStyle = NSLineCapStyleRound;
        path.lineJoinStyle = NSLineJoinStyleRound;
        if (glyph == DMNavGlyphBack) {
            [path moveToPoint:NSMakePoint(13, 8)];
            [path lineToPoint:NSMakePoint(3.4, 8)];
            [path moveToPoint:NSMakePoint(6.8, 4.4)];
            [path lineToPoint:NSMakePoint(3.2, 8)];
            [path lineToPoint:NSMakePoint(6.8, 11.6)];
        } else if (glyph == DMNavGlyphForward) {
            [path moveToPoint:NSMakePoint(3, 8)];
            [path lineToPoint:NSMakePoint(12.6, 8)];
            [path moveToPoint:NSMakePoint(9.2, 4.4)];
            [path lineToPoint:NSMakePoint(12.8, 8)];
            [path lineToPoint:NSMakePoint(9.2, 11.6)];
        } else {
            [path moveToPoint:NSMakePoint(8, 13)];
            [path lineToPoint:NSMakePoint(8, 3.4)];
            [path moveToPoint:NSMakePoint(4.4, 6.8)];
            [path lineToPoint:NSMakePoint(8, 3.2)];
            [path lineToPoint:NSMakePoint(11.6, 6.8)];
        }
        [[NSColor blackColor] setStroke];
        [path stroke];
        return YES;
    }];
    image.template = YES;
    return image;
}

static void DMPinEdges(NSView *child, NSView *parent) {
    child.translatesAutoresizingMaskIntoConstraints = NO;
    [NSLayoutConstraint activateConstraints:@[
        [child.leadingAnchor constraintEqualToAnchor:parent.leadingAnchor],
        [child.trailingAnchor constraintEqualToAnchor:parent.trailingAnchor],
        [child.topAnchor constraintEqualToAnchor:parent.topAnchor],
        [child.bottomAnchor constraintEqualToAnchor:parent.bottomAnchor],
    ]];
}

static NSString *DMAbbreviatePath(NSString *path) {
    if (path.length == 0) {
        return @"";
    }
    NSString *home = NSHomeDirectory();
    if ([path isEqualToString:home]) {
        return @"~";
    }
    NSString *prefix = [home stringByAppendingString:@"/"];
    if ([path hasPrefix:prefix]) {
        return [@"~" stringByAppendingString:[path substringFromIndex:home.length]];
    }
    return path;
}

static NSFont *DMNumericFont(void) {
    return [NSFont monospacedDigitSystemFontOfSize:12 weight:NSFontWeightRegular];
}

@interface DMWindowController () <NSWindowDelegate,
                                  NSToolbarDelegate,
                                  NSToolbarItemValidation,
                                  NSOutlineViewDataSource,
                                  NSOutlineViewDelegate,
                                  NSTableViewDataSource,
                                  NSTableViewDelegate,
                                  DMTreemapViewDelegate,
                                  NSMenuDelegate>

@property (nonatomic, strong) DMNode *root;
@property (nonatomic, strong) DMNode *currentNode;
@property (nonatomic, copy) NSString *scanPath;
@property (nonatomic, strong) DMScanner *scanner;
@property (nonatomic, strong) NSTimer *progressTimer;
@property (nonatomic) BOOL scanning;
@property (nonatomic, strong) NSArray *rows;
@property (nonatomic, copy) NSString *sortKey;
@property (nonatomic) BOOL sortAscending;
@property (nonatomic) NSUInteger lastScanErrors;
@property (nonatomic) NSTimeInterval lastScanDuration;
@property (nonatomic) BOOL didPositionSplits;

@property (nonatomic, strong) NSMutableArray<DMNode *> *history;
@property (nonatomic) NSUInteger historyIndex;
@property (nonatomic) BOOL navigatingHistory;

@property (nonatomic, strong) DMStatusBarView *statusBar;
@property (nonatomic, strong) DMWelcomeView *welcomeView;
@property (nonatomic, strong) DMScanningView *scanningView;
@property (nonatomic, strong) NSSplitView *outerSplit;
@property (nonatomic, strong) NSSplitView *rightSplit;
@property (nonatomic, strong) NSVisualEffectView *sidebarEffect;
@property (nonatomic, strong) NSOutlineView *outlineView;
@property (nonatomic, strong) NSTableView *tableView;
@property (nonatomic, strong) NSScrollView *tableScrollView;
@property (nonatomic, strong) DMTreemapView *treemapView;

@end

@implementation DMWindowController

- (instancetype)init {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 1000, 640)
                                                   styleMask:(NSWindowStyleMaskTitled |
                                                              NSWindowStyleMaskClosable |
                                                              NSWindowStyleMaskMiniaturizable |
                                                              NSWindowStyleMaskResizable)
                                                     backing:NSBackingStoreBuffered
                                                       defer:NO];
    self = [super initWithWindow:window];
    if (self) {
        window.title = @"Omap";
        window.minSize = NSMakeSize(700, 440);
        window.releasedWhenClosed = NO;
        window.delegate = self;
        _sortKey = @"size";
        _sortAscending = NO;
        _rows = @[];
        _history = [NSMutableArray array];
        _historyIndex = 0;
        [self setupUI];
        [window setFrameAutosaveName:@"OmapMainWindow"];
        if (![window setFrameUsingName:@"OmapMainWindow"]) {
            [window center];
        }
    }
    return self;
}

- (void)setupUI {
    NSWindow *window = self.window;
    DMDropView *root = [[DMDropView alloc] initWithFrame:window.contentView.bounds];
    root.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    window.contentView = root;
    __weak DMWindowController *weakSelf = self;
    root.onDropPath = ^(NSString *path) {
        [weakSelf startScanAtPath:path];
    };

    NSToolbar *toolbar = [[NSToolbar alloc] initWithIdentifier:@"OmapToolbar"];
    toolbar.delegate = self;
    toolbar.displayMode = NSToolbarDisplayModeIconOnly;
    toolbar.allowsUserCustomization = NO;
    window.toolbar = toolbar;

    _statusBar = [[DMStatusBarView alloc] initWithFrame:NSMakeRect(0, 0, 1000, 26)];
    _statusBar.translatesAutoresizingMaskIntoConstraints = NO;
    [root addSubview:_statusBar];
    [_statusBar.leftLabel setStringValue:@"Choose a folder to scan"];

    _welcomeView = [[DMWelcomeView alloc] initWithFrame:root.bounds];
    _welcomeView.translatesAutoresizingMaskIntoConstraints = NO;
    _welcomeView.onChoose = ^{
        [weakSelf scanFolder:nil];
    };
    _welcomeView.onHome = ^{
        [weakSelf startScanAtPath:NSHomeDirectory()];
    };
    [root addSubview:_welcomeView];

    _outerSplit = [[NSSplitView alloc] initWithFrame:root.bounds];
    _outerSplit.translatesAutoresizingMaskIntoConstraints = NO;
    _outerSplit.vertical = YES;
    _outerSplit.dividerStyle = NSSplitViewDividerStyleThin;
    _outerSplit.hidden = YES;

    _sidebarEffect = [[NSVisualEffectView alloc] initWithFrame:NSMakeRect(0, 0, 236, 600)];
    _sidebarEffect.material = NSVisualEffectMaterialSidebar;
    _sidebarEffect.blendingMode = NSVisualEffectBlendingModeBehindWindow;
    _sidebarEffect.state = NSVisualEffectStateFollowsWindowActiveState;
    _sidebarEffect.translatesAutoresizingMaskIntoConstraints = NO;

    NSScrollView *sidebarScroll = [[NSScrollView alloc] initWithFrame:_sidebarEffect.bounds];
    sidebarScroll.hasVerticalScroller = YES;
    sidebarScroll.hasHorizontalScroller = NO;
    sidebarScroll.autohidesScrollers = YES;
    sidebarScroll.drawsBackground = NO;
    sidebarScroll.borderType = NSNoBorder;

    _outlineView = [[NSOutlineView alloc] initWithFrame:NSMakeRect(0, 0, 236, 400)];
    _outlineView.autoresizingMask = NSViewWidthSizable;
    if (@available(macOS 11.0, *)) {
        _outlineView.style = NSTableViewStyleSourceList;
    } else {
        _outlineView.selectionHighlightStyle = NSTableViewSelectionHighlightStyleSourceList;
    }
    _outlineView.rowHeight = 24;
    _outlineView.indentationPerLevel = 12;
    _outlineView.backgroundColor = [NSColor clearColor];
    _outlineView.allowsMultipleSelection = NO;
    _outlineView.allowsEmptySelection = YES;
    _outlineView.headerView = nil;
    _outlineView.intercellSpacing = NSMakeSize(0, 0);
    _outlineView.columnAutoresizingStyle = NSTableViewFirstColumnOnlyAutoresizingStyle;
    _outlineView.autoresizesOutlineColumn = YES;
    _outlineView.dataSource = self;
    _outlineView.delegate = self;
    NSTableColumn *outlineColumn = [[NSTableColumn alloc] initWithIdentifier:@"sidebar"];
    outlineColumn.resizingMask = NSTableColumnAutoresizingMask;
    outlineColumn.minWidth = 120;
    outlineColumn.width = 220;
    [_outlineView addTableColumn:outlineColumn];
    [_outlineView setOutlineTableColumn:outlineColumn];
    sidebarScroll.documentView = _outlineView;
    [_sidebarEffect addSubview:sidebarScroll];
    DMPinEdges(sidebarScroll, _sidebarEffect);

    _rightSplit = [[NSSplitView alloc] initWithFrame:NSMakeRect(236, 0, 764, 600)];
    _rightSplit.translatesAutoresizingMaskIntoConstraints = NO;
    _rightSplit.vertical = NO;
    _rightSplit.dividerStyle = NSSplitViewDividerStyleThin;

    _tableScrollView = [[NSScrollView alloc] initWithFrame:NSMakeRect(0, 300, 764, 300)];
    _tableScrollView.translatesAutoresizingMaskIntoConstraints = NO;
    _tableScrollView.hasVerticalScroller = YES;
    _tableScrollView.hasHorizontalScroller = NO;
    _tableScrollView.autohidesScrollers = YES;
    _tableScrollView.borderType = NSNoBorder;

    _tableView = [[NSTableView alloc] initWithFrame:NSMakeRect(0, 0, 764, 300)];
    _tableView.rowHeight = 24;
    _tableView.intercellSpacing = NSMakeSize(0, 0);
    _tableView.allowsMultipleSelection = NO;
    _tableView.allowsColumnReordering = NO;
    _tableView.columnAutoresizingStyle = NSTableViewReverseSequentialColumnAutoresizingStyle;
    _tableView.gridStyleMask = NSTableViewSolidHorizontalGridLineMask;
    _tableView.gridColor = [NSColor colorWithCalibratedWhite:0.5 alpha:0.12];
    _tableView.dataSource = self;
    _tableView.delegate = self;
    _tableView.target = self;
    _tableView.doubleAction = @selector(tableDoubleClicked:);

    NSTableColumn *nameColumn = [[NSTableColumn alloc] initWithIdentifier:@"name"];
    [[nameColumn headerCell] setStringValue:@"Name"];
    nameColumn.width = 330;
    nameColumn.minWidth = 150;
    nameColumn.resizingMask = NSTableColumnAutoresizingMask;
    nameColumn.sortDescriptorPrototype = [NSSortDescriptor sortDescriptorWithKey:@"name" ascending:YES];
    NSTableColumn *sizeColumn = [[NSTableColumn alloc] initWithIdentifier:@"size"];
    [[sizeColumn headerCell] setStringValue:@"Size"];
    [[sizeColumn headerCell] setAlignment:NSTextAlignmentRight];
    sizeColumn.width = 82;
    sizeColumn.minWidth = 64;
    sizeColumn.resizingMask = NSTableColumnUserResizingMask;
    sizeColumn.sortDescriptorPrototype = [NSSortDescriptor sortDescriptorWithKey:@"size" ascending:NO];
    NSTableColumn *percentColumn = [[NSTableColumn alloc] initWithIdentifier:@"pct"];
    [[percentColumn headerCell] setStringValue:@"% of Parent"];
    [[percentColumn headerCell] setAlignment:NSTextAlignmentRight];
    percentColumn.width = 140;
    percentColumn.minWidth = 112;
    percentColumn.resizingMask = NSTableColumnUserResizingMask;
    percentColumn.sortDescriptorPrototype = [NSSortDescriptor sortDescriptorWithKey:@"pct" ascending:NO];
    NSTableColumn *itemsColumn = [[NSTableColumn alloc] initWithIdentifier:@"items"];
    [[itemsColumn headerCell] setStringValue:@"Items"];
    [[itemsColumn headerCell] setAlignment:NSTextAlignmentRight];
    itemsColumn.width = 76;
    itemsColumn.minWidth = 60;
    itemsColumn.resizingMask = NSTableColumnUserResizingMask;
    itemsColumn.sortDescriptorPrototype = [NSSortDescriptor sortDescriptorWithKey:@"items" ascending:NO];
    [_tableView addTableColumn:nameColumn];
    [_tableView addTableColumn:sizeColumn];
    [_tableView addTableColumn:percentColumn];
    [_tableView addTableColumn:itemsColumn];
    _tableView.sortDescriptors = @[[NSSortDescriptor sortDescriptorWithKey:@"size" ascending:NO]];
    _tableScrollView.documentView = _tableView;

    _treemapView = [[DMTreemapView alloc] initWithFrame:NSMakeRect(0, 0, 764, 250)];
    _treemapView.translatesAutoresizingMaskIntoConstraints = NO;
    _treemapView.delegate = self;

    [_rightSplit addArrangedSubview:_tableScrollView];
    [_rightSplit addArrangedSubview:_treemapView];
    [_outerSplit addArrangedSubview:_sidebarEffect];
    [_outerSplit addArrangedSubview:_rightSplit];
    [root addSubview:_outerSplit];

    _scanningView = [[DMScanningView alloc] initWithFrame:root.bounds];
    _scanningView.translatesAutoresizingMaskIntoConstraints = NO;
    _scanningView.hidden = YES;
    _scanningView.onStop = ^{
        [weakSelf stopScan:nil];
    };
    [root addSubview:_scanningView];

    [NSLayoutConstraint activateConstraints:@[
        [_statusBar.leadingAnchor constraintEqualToAnchor:root.leadingAnchor],
        [_statusBar.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [_statusBar.bottomAnchor constraintEqualToAnchor:root.bottomAnchor],
        [_statusBar.heightAnchor constraintEqualToConstant:26],

        [_welcomeView.topAnchor constraintEqualToAnchor:root.topAnchor],
        [_welcomeView.leadingAnchor constraintEqualToAnchor:root.leadingAnchor],
        [_welcomeView.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [_welcomeView.bottomAnchor constraintEqualToAnchor:_statusBar.topAnchor],

        [_outerSplit.topAnchor constraintEqualToAnchor:root.topAnchor],
        [_outerSplit.leadingAnchor constraintEqualToAnchor:root.leadingAnchor],
        [_outerSplit.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [_outerSplit.bottomAnchor constraintEqualToAnchor:_statusBar.topAnchor],

        [_scanningView.topAnchor constraintEqualToAnchor:root.topAnchor],
        [_scanningView.leadingAnchor constraintEqualToAnchor:root.leadingAnchor],
        [_scanningView.trailingAnchor constraintEqualToAnchor:root.trailingAnchor],
        [_scanningView.bottomAnchor constraintEqualToAnchor:_statusBar.topAnchor],

        [_sidebarEffect.widthAnchor constraintGreaterThanOrEqualToConstant:170],
        [_tableScrollView.heightAnchor constraintGreaterThanOrEqualToConstant:100],
        [_treemapView.heightAnchor constraintGreaterThanOrEqualToConstant:90],
    ]];
    [_outerSplit setHoldingPriority:NSLayoutPriorityDefaultHigh forSubviewAtIndex:0];
    NSLayoutConstraint *sidebarWidth = [_sidebarEffect.widthAnchor constraintEqualToConstant:284];
    sidebarWidth.priority = 900;
    sidebarWidth.active = YES;

    NSMenu *rowMenu = [[NSMenu alloc] initWithTitle:@"Row"];
    rowMenu.delegate = self;
    NSMenuItem *revealItem = [rowMenu addItemWithTitle:@"Reveal in Finder" action:@selector(revealSelected:) keyEquivalent:@""];
    revealItem.target = self;
    NSMenuItem *trashItem = [rowMenu addItemWithTitle:@"Move to Trash…" action:@selector(moveToTrash:) keyEquivalent:@""];
    trashItem.target = self;
    _tableView.menu = rowMenu;
}

- (void)showMainWindow {
    [self showWindow:nil];
    [self.window makeKeyAndOrderFront:nil];
    [self.window.toolbar validateVisibleItems];
    [NSApp activateIgnoringOtherApps:YES];
}

- (void)positionSplitsIfNeeded {
    if (!self.root) {
        return;
    }
    [self.window layoutIfNeeded];
    CGFloat width = NSWidth(self.outerSplit.bounds);
    if (width > 420) {
        [self.outerSplit setPosition:MIN(284, round(width * 0.42)) ofDividerAtIndex:0];
    }
    CGFloat height = NSHeight(self.rightSplit.bounds);
    if (height > 260) {
        [self.rightSplit setPosition:round(height * 0.56) ofDividerAtIndex:0];
    }
}

- (void)windowWillClose:(NSNotification *)notification {
    (void)notification;
    if (self.scanning) {
        [self.scanner cancel];
    }
}

- (void)showAlertTitle:(NSString *)title message:(NSString *)message {
    NSAlert *alert = [[NSAlert alloc] init];
    alert.alertStyle = NSAlertStyleWarning;
    alert.messageText = title;
    alert.informativeText = message ?: @"";
    [alert addButtonWithTitle:@"OK"];
    [alert beginSheetModalForWindow:self.window completionHandler:nil];
}

- (void)updateToolbarState {
    [self.window.toolbar validateVisibleItems];
}

#pragma mark - Scanning

- (void)progressTick:(NSTimer *)timer {
    (void)timer;
    DMScanner *scanner = self.scanner;
    if (!scanner || !self.scanning) {
        return;
    }
    self.statusBar.leftLabel.stringValue =
        [NSString stringWithFormat:@"Scanning… %@ files · %@",
                                   DMFormatCount(scanner.scannedFiles),
                                   DMFormatSize(scanner.scannedBytes)];
    [self.scanningView updateCounts:[NSString stringWithFormat:@"%@ %@",
                                                               DMFormatCount(scanner.scannedFiles),
                                                               scanner.scannedFiles == 1 ? @"file" : @"files"]
                           bytesText:[NSString stringWithFormat:@"%@ scanned",
                                                                DMFormatSize(scanner.scannedBytes)]];
}

- (void)startScanAtPath:(NSString *)path {
    if (path.length == 0) {
        return;
    }
    NSString *canonical = [path stringByStandardizingPath];
    BOOL isDir = NO;
    if (![[NSFileManager defaultManager] fileExistsAtPath:canonical isDirectory:&isDir] || !isDir) {
        [self showAlertTitle:@"That folder can’t be scanned" message:@"It doesn’t exist or it isn’t a folder."];
        return;
    }
    if (self.scanning) {
        [self.scanner cancel];
        [self.progressTimer invalidate];
        self.progressTimer = nil;
    }

    DMScanner *scanner = [[DMScanner alloc] initWithPath:canonical];
    self.scanner = scanner;
    self.scanPath = canonical;
    self.scanning = YES;
    [self updateToolbarState];

    self.statusBar.rightLabel.stringValue = @"";
    self.statusBar.rightLabel.toolTip = nil;
    [self.statusBar setBusy:YES];
    self.statusBar.leftLabel.stringValue =
        [NSString stringWithFormat:@"Scanning %@…", DMAbbreviatePath(canonical)];
    self.scanningView.hidden = NO;
    [self.scanningView startWithPath:DMAbbreviatePath(canonical) fullPath:canonical];
    self.progressTimer = [NSTimer timerWithTimeInterval:0.1
                                                 target:self
                                               selector:@selector(progressTick:)
                                               userInfo:nil
                                                repeats:YES];
    [[NSRunLoop mainRunLoop] addTimer:self.progressTimer forMode:NSRunLoopCommonModes];

    __weak DMWindowController *weakSelf = self;
    [scanner startWithCompletion:^(DMNode *root, NSUInteger errors, BOOL cancelled, NSTimeInterval elapsed) {
        DMWindowController *strongSelf = weakSelf;
        if (!strongSelf || strongSelf.scanner != scanner) {
            return;
        }
        [strongSelf finishScanWithRoot:root errors:errors cancelled:cancelled elapsed:elapsed];
    }];
}

- (void)finishScanWithRoot:(DMNode *)root errors:(NSUInteger)errors cancelled:(BOOL)cancelled elapsed:(NSTimeInterval)elapsed {
    [self.progressTimer invalidate];
    self.progressTimer = nil;
    self.scanner = nil;
    self.scanning = NO;
    [self.statusBar setBusy:NO];
    [self.scanningView stopAnimating];
    self.scanningView.hidden = YES;

    if (cancelled) {
        if (self.root) {
            [self updateStatusForRoot];
        } else {
            self.statusBar.leftLabel.stringValue = @"Scan cancelled";
        }
        [self updateToolbarState];
        return;
    }
    if (!root) {
        [self showAlertTitle:@"Couldn’t scan that folder" message:@"The folder may have been moved or isn’t readable."];
        if (self.root) {
            [self updateStatusForRoot];
        } else {
            self.statusBar.leftLabel.stringValue = @"Choose a folder to scan";
        }
        [self updateToolbarState];
        return;
    }

    self.root = root;
    self.lastScanErrors = errors;
    self.lastScanDuration = elapsed;
    self.scanPath = root.fullPath;
    self.welcomeView.hidden = YES;
    self.outerSplit.hidden = NO;

    [self.history removeAllObjects];
    [self.history addObject:root];
    self.historyIndex = 0;
    self.navigatingHistory = NO;

    [self.outlineView reloadData];
    [self.outlineView expandItem:root];
    [self selectNode:root];
    [self updateStatusForRoot];

    if (!self.didPositionSplits) {
        self.didPositionSplits = YES;
        __weak DMWindowController *weakSelf = self;
        dispatch_async(dispatch_get_main_queue(), ^{
            [weakSelf positionSplitsIfNeeded];
        });
    }
    [self updateToolbarState];
}

- (void)updateStatusForRoot {
    DMNode *root = self.root;
    if (!root) {
        return;
    }
    unsigned long long folders = root.itemCount > root.fileCount ? root.itemCount - root.fileCount : 0;
    NSMutableString *text = [NSMutableString stringWithFormat:@"%@ · %@ files · %@ folders · %.1f s",
                                                       DMFormatSize(root.size),
                                                       DMFormatCount(root.fileCount),
                                                       DMFormatCount(folders),
                                                       self.lastScanDuration];
    if (self.lastScanErrors > 0) {
        [text appendFormat:@" · %@ unreadable", DMFormatCount(self.lastScanErrors)];
    }
    self.statusBar.leftLabel.stringValue = text;
    DMNode *shown = self.currentNode ?: root;
    self.statusBar.rightLabel.stringValue = DMAbbreviatePath(shown.fullPath);
    self.statusBar.rightLabel.toolTip = shown.fullPath;
}

#pragma mark - Actions

- (void)scanFolder:(id)sender {
    (void)sender;
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.canChooseFiles = NO;
    panel.canChooseDirectories = YES;
    panel.allowsMultipleSelection = NO;
    panel.prompt = @"Scan";
    panel.message = @"Choose a folder for Omap to scan.";
    if (self.scanPath.length > 0) {
        panel.directoryURL = [NSURL fileURLWithPath:[self.scanPath stringByDeletingLastPathComponent]];
    } else {
        panel.directoryURL = [NSURL fileURLWithPath:NSHomeDirectory()];
    }
    __weak DMWindowController *weakSelf = self;
    [panel beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse result) {
        if (result == NSModalResponseOK) {
            NSURL *url = panel.URL;
            if (url) {
                [weakSelf startScanAtPath:url.path];
            }
        }
    }];
}

- (void)rescan:(id)sender {
    (void)sender;
    if (self.scanning || self.scanPath.length == 0) {
        return;
    }
    [self startScanAtPath:self.scanPath];
}

- (void)stopScan:(id)sender {
    (void)sender;
    if (!self.scanning || !self.scanner) {
        return;
    }
    [self.progressTimer invalidate];
    self.progressTimer = nil;
    self.statusBar.leftLabel.stringValue = @"Stopping…";
    [self.scanningView setStopping];
    [self.scanner cancel];
}

- (void)navigateBack:(id)sender {
    (void)sender;
    if (self.scanning || self.historyIndex == 0) {
        return;
    }
    NSUInteger pos = self.historyIndex;
    while (pos > 0) {
        pos -= 1;
        DMNode *node = self.history[pos];
        if ([self nodeIsAttachedToTree:node]) {
            self.historyIndex = pos;
            [self selectNode:node];
            return;
        }
    }
}

- (void)navigateForward:(id)sender {
    (void)sender;
    if (self.scanning) {
        return;
    }
    NSUInteger pos = self.historyIndex + 1;
    while (pos < self.history.count) {
        DMNode *node = self.history[pos];
        if ([self nodeIsAttachedToTree:node]) {
            self.historyIndex = pos;
            [self selectNode:node];
            return;
        }
        pos += 1;
    }
}

- (void)navigateUp:(id)sender {
    (void)sender;
    if (self.scanning || !self.currentNode) {
        return;
    }
    DMNode *parent = self.currentNode.parent;
    if (!parent) {
        return;
    }
    [self recordHistoryForNode:parent];
    [self selectNode:parent];
}

- (void)revealSelected:(id)sender {
    (void)sender;
    NSString *path = nil;
    NSInteger row = self.tableView.selectedRow;
    if (row >= 0 && row < (NSInteger)self.rows.count) {
        path = [self pathOfRow:self.rows[(NSUInteger)row]];
    } else if (self.currentNode) {
        path = self.currentNode.fullPath;
    }
    if (path.length == 0) {
        return;
    }
    [[NSWorkspace sharedWorkspace] activateFileViewerSelectingURLs:@[[NSURL fileURLWithPath:path]]];
}

- (void)tableDoubleClicked:(id)sender {
    (void)sender;
    NSInteger row = self.tableView.clickedRow >= 0 ? self.tableView.clickedRow : self.tableView.selectedRow;
    [self activateRow:row];
}

- (void)moveToTrash:(id)sender {
    (void)sender;
    NSInteger rowIndex = self.tableView.selectedRow;
    if (self.scanning || rowIndex < 0 || rowIndex >= (NSInteger)self.rows.count) {
        return;
    }
    id row = self.rows[(NSUInteger)rowIndex];
    NSString *name = [self nameOfRow:row];
    unsigned long long size = [self sizeOfRow:row];
    NSString *path = [self pathOfRow:row];

    NSAlert *alert = [[NSAlert alloc] init];
    alert.alertStyle = NSAlertStyleWarning;
    alert.messageText = [NSString stringWithFormat:@"Move “%@” to the Trash?", name];
    alert.informativeText = [NSString stringWithFormat:@"This frees about %@. You can restore it from the Trash.",
                                                       DMFormatSize(size)];
    [alert addButtonWithTitle:@"Move to Trash"];
    [alert addButtonWithTitle:@"Cancel"];
    __weak DMWindowController *weakSelf = self;
    [alert beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse response) {
        if (response != NSAlertFirstButtonReturn) {
            return;
        }
        [weakSelf trashRow:row atURL:[NSURL fileURLWithPath:path]];
    }];
}

- (void)trashRow:(id)row atURL:(NSURL *)url {
    DMNode *node = self.currentNode;
    if (!node) {
        return;
    }
    NSError *error = nil;
    if (![[NSFileManager defaultManager] trashItemAtURL:url resultingItemURL:nil error:&error]) {
        [self showAlertTitle:@"Couldn’t move it to the Trash"
                      message:error.localizedDescription ?: @"The item could not be moved. It may be in use or you may not have permission."];
        return;
    }
    if ([row isKindOfClass:[DMNode class]]) {
        DMNode *child = (DMNode *)row;
        unsigned long long removedItems = child.itemCount + 1;
        for (DMNode *ancestor = child.parent; ancestor; ancestor = ancestor.parent) {
            ancestor.size = ancestor.size >= child.size ? ancestor.size - child.size : 0;
            ancestor.fileCount = ancestor.fileCount >= child.fileCount ? ancestor.fileCount - child.fileCount : 0;
            ancestor.itemCount = ancestor.itemCount >= removedItems ? ancestor.itemCount - removedItems : 0;
        }
        [child.parent.children removeObjectIdenticalTo:child];
    } else if ([row isKindOfClass:[DMFile class]]) {
        DMFile *file = (DMFile *)row;
        for (DMNode *ancestor = node; ancestor; ancestor = ancestor.parent) {
            ancestor.size = ancestor.size >= file.size ? ancestor.size - file.size : 0;
            ancestor.fileCount = ancestor.fileCount >= 1 ? ancestor.fileCount - 1 : 0;
            ancestor.itemCount = ancestor.itemCount >= 1 ? ancestor.itemCount - 1 : 0;
        }
    }
    [self.outlineView reloadData];
    [self selectNode:node];
    [self updateStatusForRoot];
    [self updateToolbarState];
}

#pragma mark - Row helpers

- (NSString *)nameOfRow:(id)row {
    if ([row isKindOfClass:[DMNode class]]) {
        return ((DMNode *)row).name;
    }
    return ((DMFile *)row).name;
}

- (unsigned long long)sizeOfRow:(id)row {
    if ([row isKindOfClass:[DMNode class]]) {
        return ((DMNode *)row).size;
    }
    return ((DMFile *)row).size;
}

- (unsigned long long)itemsOfRow:(id)row {
    if ([row isKindOfClass:[DMNode class]]) {
        return ((DMNode *)row).itemCount;
    }
    return 0;
}

- (NSString *)pathOfRow:(id)row {
    if ([row isKindOfClass:[DMNode class]]) {
        return ((DMNode *)row).fullPath;
    }
    return [self.currentNode.fullPath stringByAppendingPathComponent:((DMFile *)row).name];
}

- (void)sortRows {
    NSString *key = self.sortKey;
    BOOL ascending = self.sortAscending;
    NSMutableArray *sorted = [self.rows mutableCopy];
    [sorted sortUsingComparator:^NSComparisonResult(id a, id b) {
        NSString *nameA = [self nameOfRow:a];
        NSString *nameB = [self nameOfRow:b];
        if ([key isEqualToString:@"name"]) {
            NSComparisonResult result = [nameA localizedCaseInsensitiveCompare:nameB];
            return ascending ? result : (NSComparisonResult)(-result);
        }
        NSComparisonResult primary;
        if ([key isEqualToString:@"items"]) {
            unsigned long long ia = [self itemsOfRow:a];
            unsigned long long ib = [self itemsOfRow:b];
            primary = ia < ib ? NSOrderedAscending : (ia > ib ? NSOrderedDescending : NSOrderedSame);
        } else {
            unsigned long long sa = [self sizeOfRow:a];
            unsigned long long sb = [self sizeOfRow:b];
            primary = sa < sb ? NSOrderedAscending : (sa > sb ? NSOrderedDescending : NSOrderedSame);
        }
        if (primary == NSOrderedSame) {
            return [nameA localizedCaseInsensitiveCompare:nameB];
        }
        return ascending ? primary : (NSComparisonResult)(-primary);
    }];
    self.rows = sorted;
}

- (void)rebuildTreemapItems {
    NSMutableArray<DMTreemapItem *> *items = [NSMutableArray arrayWithCapacity:self.rows.count];
    for (NSUInteger i = 0; i < self.rows.count; i++) {
        id row = self.rows[i];
        DMTreemapItem *item = [DMTreemapItem new];
        item.name = [self nameOfRow:row];
        item.size = [self sizeOfRow:row];
        item.fullPath = [self pathOfRow:row];
        item.rowIndex = (NSInteger)i;
        [items addObject:item];
    }
    [self.treemapView setItems:items];
}

- (void)recordHistoryForNode:(DMNode *)node {
    if (!node) {
        return;
    }
    DMNode *current = self.historyIndex < self.history.count ? self.history[self.historyIndex] : nil;
    if (current == node && self.history.count > 0) {
        return;
    }
    if (self.historyIndex + 1 < self.history.count) {
        [self.history removeObjectsInRange:NSMakeRange(self.historyIndex + 1, self.history.count - self.historyIndex - 1)];
    }
    [self.history addObject:node];
    if (self.history.count > 200) {
        [self.history removeObjectAtIndex:0];
    }
    self.historyIndex = self.history.count - 1;
}

- (BOOL)nodeIsAttachedToTree:(DMNode *)node {
    if (!node) {
        return NO;
    }
    if (node == self.root) {
        return YES;
    }
    DMNode *cursor = node;
    for (NSUInteger guard = 0; guard < 100000; guard++) {
        DMNode *parent = cursor.parent;
        if (!parent) {
            return NO;
        }
        if ([parent.children indexOfObjectIdenticalTo:cursor] == NSNotFound) {
            return NO;
        }
        if (parent == self.root) {
            return YES;
        }
        cursor = parent;
    }
    return NO;
}

- (void)displayNode:(DMNode *)node {
    [self displayNode:node recordHistory:!self.navigatingHistory];
}

- (void)displayNode:(DMNode *)node recordHistory:(BOOL)recordHistory {
    if (!node) {
        return;
    }
    if (recordHistory) {
        [self recordHistoryForNode:node];
    }
    self.currentNode = node;
    NSMutableArray *rows = [NSMutableArray arrayWithArray:node.children];
    [rows addObjectsFromArray:[DMScanner listFilesInDirectory:node.fullPath]];
    self.rows = rows;
    [self sortRows];
    [self.tableView deselectAll:nil];
    self.treemapView.selectedRow = -1;
    [self rebuildTreemapItems];
    [self.tableView reloadData];
    self.statusBar.rightLabel.stringValue = DMAbbreviatePath(node.fullPath);
    self.statusBar.rightLabel.toolTip = node.fullPath;
    [self updateToolbarState];
}

- (void)expandAncestorsOfNode:(DMNode *)node {
    NSMutableArray<DMNode *> *ancestors = [NSMutableArray array];
    for (DMNode *p = node.parent; p; p = p.parent) {
        [ancestors addObject:p];
    }
    for (NSInteger i = (NSInteger)ancestors.count - 1; i >= 0; i--) {
        [self.outlineView expandItem:ancestors[(NSUInteger)i]];
    }
}

- (void)selectNode:(DMNode *)node {
    if (!node) {
        return;
    }
    BOOL wasNavigating = self.navigatingHistory;
    self.navigatingHistory = YES;
    [self expandAncestorsOfNode:node];
    NSInteger row = [self.outlineView rowForItem:node];
    if (row >= 0 && self.outlineView.selectedRow != row) {
        [self.outlineView selectRowIndexes:[NSIndexSet indexSetWithIndex:(NSUInteger)row] byExtendingSelection:NO];
        [self.outlineView scrollRowToVisible:row];
        if (self.currentNode != node) {
            [self displayNode:node recordHistory:NO];
        }
    } else {
        [self displayNode:node recordHistory:NO];
    }
    self.navigatingHistory = wasNavigating;
    [self updateToolbarState];
}

- (void)activateRow:(NSInteger)rowIndex {
    if (rowIndex < 0 || rowIndex >= (NSInteger)self.rows.count) {
        return;
    }
    id row = self.rows[(NSUInteger)rowIndex];
    if ([row isKindOfClass:[DMNode class]]) {
        [self recordHistoryForNode:(DMNode *)row];
        [self selectNode:(DMNode *)row];
    } else if ([row isKindOfClass:[DMFile class]]) {
        [[NSWorkspace sharedWorkspace] activateFileViewerSelectingURLs:@[[NSURL fileURLWithPath:[self pathOfRow:row]]]];
    }
}

#pragma mark - Outline view

- (NSInteger)outlineView:(NSOutlineView *)outlineView numberOfChildrenOfItem:(id)item {
    (void)outlineView;
    if (!self.root) {
        return 0;
    }
    if (!item) {
        return 1;
    }
    return (NSInteger)((DMNode *)item).children.count;
}

- (id)outlineView:(NSOutlineView *)outlineView child:(NSInteger)index ofItem:(id)item {
    (void)outlineView;
    if (!item) {
        return self.root;
    }
    return ((DMNode *)item).children[(NSUInteger)index];
}

- (BOOL)outlineView:(NSOutlineView *)outlineView isItemExpandable:(id)item {
    (void)outlineView;
    return ((DMNode *)item).children.count > 0;
}

- (NSView *)outlineView:(NSOutlineView *)outlineView viewForTableColumn:(NSTableColumn *)tableColumn item:(id)item {
    (void)tableColumn;
    DMNode *node = (DMNode *)item;
    DMCellView *cell = (DMCellView *)[outlineView makeViewWithIdentifier:@"SidebarCell" owner:self];
    if (!cell) {
        cell = [[DMCellView alloc] initWithIcon:YES detail:YES alignment:NSTextAlignmentLeft];
        cell.identifier = @"SidebarCell";
    }
    [cell configureTitle:node.displayName
                  detail:DMFormatSize(node.size)
                   image:[NSImage imageNamed:NSImageNameFolder]
              titleColor:[NSColor labelColor]
             detailColor:[NSColor secondaryLabelColor]];
    return cell;
}

- (void)outlineViewSelectionDidChange:(NSNotification *)notification {
    (void)notification;
    NSInteger row = self.outlineView.selectedRow;
    id item = row >= 0 ? [self.outlineView itemAtRow:row] : nil;
    if ([item isKindOfClass:[DMNode class]]) {
        [self displayNode:(DMNode *)item];
    }
}

#pragma mark - Table view

- (NSInteger)numberOfRowsInTableView:(NSTableView *)tableView {
    (void)tableView;
    return (NSInteger)self.rows.count;
}

- (NSView *)tableView:(NSTableView *)tableView viewForTableColumn:(NSTableColumn *)tableColumn row:(NSInteger)row {
    if (row < 0 || row >= (NSInteger)self.rows.count) {
        return nil;
    }
    id item = self.rows[(NSUInteger)row];
    NSString *identifier = tableColumn.identifier;
    if ([identifier isEqualToString:@"name"]) {
        DMCellView *cell = (DMCellView *)[tableView makeViewWithIdentifier:@"NameCell" owner:self];
        if (!cell) {
            cell = [[DMCellView alloc] initWithIcon:YES detail:NO alignment:NSTextAlignmentLeft];
            cell.identifier = @"NameCell";
        }
        NSImage *image = nil;
        if ([item isKindOfClass:[DMNode class]]) {
            image = [NSImage imageNamed:NSImageNameFolder];
        } else {
            image = [[NSWorkspace sharedWorkspace] iconForFile:[self pathOfRow:item]];
        }
        [cell configureTitle:[self nameOfRow:item]
                      detail:nil
                       image:image
                  titleColor:[NSColor labelColor]
                 detailColor:nil];
        return cell;
    }
    if ([identifier isEqualToString:@"size"]) {
        DMCellView *cell = (DMCellView *)[tableView makeViewWithIdentifier:@"SizeCell" owner:self];
        if (!cell) {
            cell = [[DMCellView alloc] initWithIcon:NO detail:NO alignment:NSTextAlignmentRight];
            cell.identifier = @"SizeCell";
            cell.titleLabel.font = DMNumericFont();
        }
        [cell configureTitle:DMFormatSize([self sizeOfRow:item])
                      detail:nil
                       image:nil
                  titleColor:[NSColor labelColor]
                 detailColor:nil];
        return cell;
    }
    if ([identifier isEqualToString:@"pct"]) {
        DMPercentCellView *cell = (DMPercentCellView *)[tableView makeViewWithIdentifier:@"PctCell" owner:self];
        if (!cell) {
            cell = [[DMPercentCellView alloc] initWithFrame:NSZeroRect];
            cell.identifier = @"PctCell";
        }
        double parentSize = (double)self.currentNode.size;
        double pct = parentSize > 0 ? (double)[self sizeOfRow:item] / parentSize * 100.0 : 0.0;
        [cell configurePercent:pct folder:[item isKindOfClass:[DMNode class]]];
        return cell;
    }
    if ([identifier isEqualToString:@"items"]) {
        DMCellView *cell = (DMCellView *)[tableView makeViewWithIdentifier:@"ItemsCell" owner:self];
        if (!cell) {
            cell = [[DMCellView alloc] initWithIcon:NO detail:NO alignment:NSTextAlignmentRight];
            cell.identifier = @"ItemsCell";
            cell.titleLabel.font = DMNumericFont();
        }
        NSString *text = [item isKindOfClass:[DMNode class]] ? DMFormatCount(((DMNode *)item).itemCount) : @"-";
        [cell configureTitle:text
                      detail:nil
                       image:nil
                  titleColor:[NSColor secondaryLabelColor]
                 detailColor:nil];
        return cell;
    }
    return nil;
}

- (void)tableViewSelectionDidChange:(NSNotification *)notification {
    (void)notification;
    self.treemapView.selectedRow = self.tableView.selectedRow;
    [self updateToolbarState];
}

- (void)tableView:(NSTableView *)tableView sortDescriptorsDidChange:(NSArray<NSSortDescriptor *> *)oldDescriptors {
    (void)oldDescriptors;
    NSSortDescriptor *descriptor = tableView.sortDescriptors.firstObject;
    if (!descriptor) {
        return;
    }
    id selected = nil;
    NSInteger selRow = tableView.selectedRow;
    if (selRow >= 0 && selRow < (NSInteger)self.rows.count) {
        selected = self.rows[(NSUInteger)selRow];
    }
    self.sortKey = descriptor.key ?: @"size";
    self.sortAscending = descriptor.ascending;
    [self sortRows];
    [self rebuildTreemapItems];
    [tableView reloadData];
    if (selected) {
        NSUInteger index = [self.rows indexOfObjectIdenticalTo:selected];
        if (index != NSNotFound) {
            [tableView selectRowIndexes:[NSIndexSet indexSetWithIndex:index] byExtendingSelection:NO];
            [tableView scrollRowToVisible:(NSInteger)index];
            return;
        }
    }
    self.treemapView.selectedRow = -1;
}

#pragma mark - Treemap

- (void)treemapView:(DMTreemapView *)view didSelectRow:(NSInteger)row {
    (void)view;
    if (row < 0 || row >= (NSInteger)self.rows.count) {
        return;
    }
    [self.tableView selectRowIndexes:[NSIndexSet indexSetWithIndex:(NSUInteger)row] byExtendingSelection:NO];
    [self.tableView scrollRowToVisible:row];
}

- (void)treemapView:(DMTreemapView *)view didActivateRow:(NSInteger)row {
    (void)view;
    [self activateRow:row];
}

#pragma mark - Row menu

- (void)menuNeedsUpdate:(NSMenu *)menu {
    if (menu == self.tableView.menu) {
        NSInteger row = self.tableView.clickedRow;
        if (row >= 0 && row < (NSInteger)self.rows.count) {
            [self.tableView selectRowIndexes:[NSIndexSet indexSetWithIndex:(NSUInteger)row] byExtendingSelection:NO];
        }
    }
}

#pragma mark - Toolbar

- (NSToolbarItem *)toolbar:(NSToolbar *)toolbar itemForItemIdentifier:(NSString *)itemIdentifier willBeInsertedIntoToolbar:(BOOL)flag {
    (void)toolbar;
    (void)flag;
    NSToolbarItem *item = [[NSToolbarItem alloc] initWithItemIdentifier:itemIdentifier];
    if ([itemIdentifier isEqualToString:DMToolbarBack]) {
        item.label = @"Back";
        item.paletteLabel = @"Back";
        item.toolTip = @"Go back (⌘[)";
        item.image = DMNavTemplateImage(DMNavGlyphBack);
        item.target = self;
        item.action = @selector(navigateBack:);
    } else if ([itemIdentifier isEqualToString:DMToolbarForward]) {
        item.label = @"Forward";
        item.paletteLabel = @"Forward";
        item.toolTip = @"Go forward (⌘])";
        item.image = DMNavTemplateImage(DMNavGlyphForward);
        item.target = self;
        item.action = @selector(navigateForward:);
    } else if ([itemIdentifier isEqualToString:DMToolbarUp]) {
        item.label = @"Up";
        item.paletteLabel = @"Enclosing Folder";
        item.toolTip = @"Go to the enclosing folder (⌘↑)";
        item.image = DMNavTemplateImage(DMNavGlyphUp);
        item.target = self;
        item.action = @selector(navigateUp:);
    } else if ([itemIdentifier isEqualToString:DMToolbarScan]) {
        item.label = @"Scan Folder";
        item.paletteLabel = @"Scan Folder";
        item.toolTip = @"Choose a folder to scan (⌘O)";
        item.image = [NSImage imageNamed:NSImageNameFolder];
        item.target = self;
        item.action = @selector(scanFolder:);
    } else if ([itemIdentifier isEqualToString:DMToolbarRescan]) {
        item.label = @"Rescan";
        item.paletteLabel = @"Rescan";
        item.toolTip = @"Scan the same folder again (⌘R)";
        item.image = [NSImage imageNamed:NSImageNameRefreshTemplate];
        item.target = self;
        item.action = @selector(rescan:);
    } else if ([itemIdentifier isEqualToString:DMToolbarStop]) {
        item.label = @"Stop";
        item.paletteLabel = @"Stop";
        item.toolTip = @"Stop scanning (⌘.)";
        item.image = [NSImage imageNamed:NSImageNameStopProgressTemplate];
        item.target = self;
        item.action = @selector(stopScan:);
    } else if ([itemIdentifier isEqualToString:DMToolbarReveal]) {
        item.label = @"Reveal";
        item.paletteLabel = @"Reveal in Finder";
        item.toolTip = @"Reveal the selection in Finder (⌘↩)";
        item.image = [NSImage imageNamed:NSImageNameRevealFreestandingTemplate];
        item.target = self;
        item.action = @selector(revealSelected:);
    } else if ([itemIdentifier isEqualToString:DMToolbarTrash]) {
        item.label = @"Trash";
        item.paletteLabel = @"Move to Trash";
        item.toolTip = @"Move the selection to the Trash (⌘⌫)";
        item.image = [NSImage imageNamed:NSImageNameTrashFull];
        item.target = self;
        item.action = @selector(moveToTrash:);
    }
    return item;
}

- (NSArray<NSToolbarItemIdentifier> *)toolbarAllowedItemIdentifiers:(NSToolbar *)toolbar {
    (void)toolbar;
    return @[DMToolbarBack, DMToolbarForward, DMToolbarUp, DMToolbarScan, DMToolbarRescan, DMToolbarStop, NSToolbarFlexibleSpaceItemIdentifier, DMToolbarReveal, DMToolbarTrash];
}

- (NSArray<NSToolbarItemIdentifier> *)toolbarDefaultItemIdentifiers:(NSToolbar *)toolbar {
    return [self toolbarAllowedItemIdentifiers:toolbar];
}

- (NSArray<NSToolbarItemIdentifier> *)toolbarSelectableItemIdentifiers:(NSToolbar *)toolbar {
    (void)toolbar;
    return @[];
}

#pragma mark - Validation

- (BOOL)isActionEnabled:(SEL)action {
    if (action == @selector(scanFolder:)) {
        return YES;
    }
    if (action == @selector(navigateBack:)) {
        return !self.scanning && self.historyIndex > 0;
    }
    if (action == @selector(navigateForward:)) {
        return !self.scanning && self.historyIndex + 1 < self.history.count;
    }
    if (action == @selector(navigateUp:)) {
        return !self.scanning && self.currentNode.parent != nil;
    }
    if (action == @selector(rescan:)) {
        return !self.scanning && self.scanPath.length > 0;
    }
    if (action == @selector(stopScan:)) {
        return self.scanning;
    }
    if (action == @selector(revealSelected:)) {
        return self.currentNode != nil;
    }
    if (action == @selector(moveToTrash:)) {
        return !self.scanning && self.tableView.selectedRow >= 0;
    }
    return YES;
}

- (BOOL)validateToolbarItem:(NSToolbarItem *)item {
    return [self isActionEnabled:item.action];
}

- (BOOL)validateMenuItem:(NSMenuItem *)item {
    return [self isActionEnabled:item.action];
}

@end

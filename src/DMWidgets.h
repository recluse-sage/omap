#import <AppKit/AppKit.h>

/// Rounded, non-editable label used in cells, status bars and the welcome view.
NSTextField *DMMakeLabel(NSFont *font, NSColor *color, NSTextAlignment alignment);

/// View-based table/outline cell: optional icon, title, optional trailing detail.
@interface DMCellView : NSTableCellView
@property (nonatomic, strong) NSImageView *iconView;
@property (nonatomic, strong) NSTextField *titleLabel;
@property (nonatomic, strong) NSTextField *detailLabel;
@property (nonatomic, strong) NSColor *titleBaseColor;
@property (nonatomic, strong) NSColor *detailBaseColor;
- (instancetype)initWithIcon:(BOOL)showsIcon detail:(BOOL)showsDetail alignment:(NSTextAlignment)alignment;
- (void)configureTitle:(NSString *)title
                detail:(NSString *)detail
                 image:(NSImage *)image
            titleColor:(NSColor *)titleColor
           detailColor:(NSColor *)detailColor;
@end

/// Table cell that draws a horizontal percentage bar beside a right-aligned value.
@interface DMPercentCellView : NSTableCellView
- (void)configurePercent:(double)percent folder:(BOOL)folder;
@end

/// Empty state shown before the first scan completes.
@interface DMWelcomeView : NSView
@property (nonatomic, copy) void (^onChoose)(void);
@property (nonatomic, copy) void (^onHome)(void);
@end

/// Full main-area state shown while a folder is being scanned.
@interface DMScanningView : NSView
@property (nonatomic, copy) void (^onStop)(void);
- (void)startWithPath:(NSString *)displayPath fullPath:(NSString *)fullPath;
- (void)updateCounts:(NSString *)countsText bytesText:(NSString *)bytesText;
- (void)setStopping;
- (void)stopAnimating;
@end

/// Bottom status bar: spinner, progress text on the left, path on the right.
@interface DMStatusBarView : NSView
@property (nonatomic, strong) NSTextField *leftLabel;
@property (nonatomic, strong) NSTextField *rightLabel;
- (void)setBusy:(BOOL)busy;
@end

/// Root view that accepts folders dragged in from Finder.
@interface DMDropView : NSView
@property (nonatomic, copy) void (^onDropPath)(NSString *path);
@end

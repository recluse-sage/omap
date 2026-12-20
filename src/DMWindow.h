#import <AppKit/AppKit.h>

@interface DMWindowController : NSWindowController

- (instancetype)init;
- (void)showMainWindow;
- (void)startScanAtPath:(NSString *)path;

// Toolbar / menu actions
- (void)scanFolder:(id)sender;
- (void)rescan:(id)sender;
- (void)stopScan:(id)sender;
- (void)revealSelected:(id)sender;
- (void)moveToTrash:(id)sender;
- (void)navigateBack:(id)sender;
- (void)navigateForward:(id)sender;
- (void)navigateUp:(id)sender;

- (BOOL)validateMenuItem:(NSMenuItem *)item;

@end

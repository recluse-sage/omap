#import <AppKit/AppKit.h>
#import "DMWindow.h"

static NSString *const OmapWebsiteURL = @"https://omap.selimabdulsalam.com";

@interface DMAppDelegate : NSObject <NSApplicationDelegate>
@property (nonatomic, strong) DMWindowController *windowController;
@property (nonatomic, copy) NSString *pendingPath;
@end

@implementation DMAppDelegate

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    (void)notification;
    [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
    self.windowController = [[DMWindowController alloc] init];
    [self buildMenu];
    [self.windowController showMainWindow];
    if (self.pendingPath.length > 0) {
        NSString *path = self.pendingPath;
        self.pendingPath = nil;
        [self.windowController startScanAtPath:path];
    }
}

- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)sender {
    (void)sender;
    return YES;
}

- (void)application:(NSApplication *)sender openFiles:(NSArray<NSString *> *)filenames {
    BOOL handled = NO;
    for (NSString *path in filenames) {
        BOOL isDir = NO;
        if ([[NSFileManager defaultManager] fileExistsAtPath:path isDirectory:&isDir] && isDir) {
            if (self.windowController) {
                [self.windowController startScanAtPath:path];
            } else {
                self.pendingPath = path;
            }
            handled = YES;
            break;
        }
    }
    [sender replyToOpenOrPrint:handled ? NSApplicationDelegateReplySuccess : NSApplicationDelegateReplyFailure];
}

- (void)showAbout:(id)sender {
    (void)sender;
    NSString *text = @"See where your disk space went.\n\n"
                     @"A tiny native macOS disk usage viewer.\n"
                     @"Built with Objective-C and AppKit, zero dependencies.\n\n"
                     @"Free and open source under the MIT License.";
    NSMutableParagraphStyle *ps = [NSMutableParagraphStyle new];
    ps.alignment = NSTextAlignmentCenter;
    NSAttributedString *credits = [[NSAttributedString alloc] initWithString:text
                                                                   attributes:@{
                                                                       NSFontAttributeName: [NSFont systemFontOfSize:11],
                                                                       NSForegroundColorAttributeName: [NSColor secondaryLabelColor],
                                                                       NSParagraphStyleAttributeName: ps,
                                                                   }];
    if (@available(macOS 10.13, *)) {
        [NSApp orderFrontStandardAboutPanelWithOptions:@{
            NSAboutPanelOptionApplicationName: @"Omap",
            NSAboutPanelOptionCredits: credits,
        }];
    } else {
        [NSApp orderFrontStandardAboutPanel:nil];
    }
}

- (void)openWebsite:(id)sender {
    (void)sender;
    [[NSWorkspace sharedWorkspace] openURL:[NSURL URLWithString:OmapWebsiteURL]];
}

- (void)openSupport:(id)sender {
    (void)sender;
    NSURL *url = [NSURL URLWithString:[OmapWebsiteURL stringByAppendingString:@"/#support"]];
    if (url) {
        [[NSWorkspace sharedWorkspace] openURL:url];
    }
}

- (NSMenuItem *)addItemToMenu:(NSMenu *)menu
                        title:(NSString *)title
                       action:(SEL)action
                          key:(NSString *)key
                       target:(id)target {
    NSMenuItem *item = [menu addItemWithTitle:title action:action keyEquivalent:key ?: @""];
    item.target = target;
    return item;
}

- (void)buildMenu {
    NSMenu *mainMenu = [[NSMenu alloc] initWithTitle:@"Main"];
    DMWindowController *controller = self.windowController;

    // Application menu
    NSMenuItem *appItem = [[NSMenuItem alloc] initWithTitle:@"Omap" action:nil keyEquivalent:@""];
    NSMenu *appMenu = [[NSMenu alloc] initWithTitle:@"Omap"];
    [self addItemToMenu:appMenu title:@"About Omap" action:@selector(showAbout:) key:@"" target:self];
    [appMenu addItem:[NSMenuItem separatorItem]];
    [self addItemToMenu:appMenu title:@"Hide Omap" action:@selector(hide:) key:@"h" target:NSApp];
    NSMenuItem *hideOthers = [self addItemToMenu:appMenu
                                            title:@"Hide Others"
                                           action:@selector(hideOtherApplications:)
                                              key:@"h"
                                           target:NSApp];
    hideOthers.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagOption;
    [self addItemToMenu:appMenu title:@"Show All" action:@selector(unhideAllApplications:) key:@"" target:NSApp];
    [appMenu addItem:[NSMenuItem separatorItem]];
    [self addItemToMenu:appMenu title:@"Quit Omap" action:@selector(terminate:) key:@"q" target:NSApp];
    appItem.submenu = appMenu;
    [mainMenu addItem:appItem];

    // File menu
    NSMenuItem *fileItem = [[NSMenuItem alloc] initWithTitle:@"File" action:nil keyEquivalent:@""];
    NSMenu *fileMenu = [[NSMenu alloc] initWithTitle:@"File"];
    [self addItemToMenu:fileMenu title:@"Scan Folder…" action:@selector(scanFolder:) key:@"o" target:controller];
    [self addItemToMenu:fileMenu title:@"Rescan" action:@selector(rescan:) key:@"r" target:controller];
    [self addItemToMenu:fileMenu title:@"Stop" action:@selector(stopScan:) key:@"." target:controller];
    [fileMenu addItem:[NSMenuItem separatorItem]];
    [self addItemToMenu:fileMenu title:@"Reveal in Finder" action:@selector(revealSelected:) key:@"\r" target:controller];
    NSString *deleteKey = [NSString stringWithFormat:@"%C", (unichar)NSBackspaceCharacter];
    [self addItemToMenu:fileMenu title:@"Move to Trash…" action:@selector(moveToTrash:) key:deleteKey target:controller];
    [fileMenu addItem:[NSMenuItem separatorItem]];
    [self addItemToMenu:fileMenu title:@"Close Window" action:@selector(performClose:) key:@"w" target:nil];
    fileItem.submenu = fileMenu;
    [mainMenu addItem:fileItem];

    // Go menu
    NSMenuItem *goItem = [[NSMenuItem alloc] initWithTitle:@"Go" action:nil keyEquivalent:@""];
    NSMenu *goMenu = [[NSMenu alloc] initWithTitle:@"Go"];
    [self addItemToMenu:goMenu title:@"Back" action:@selector(navigateBack:) key:@"[" target:controller];
    [self addItemToMenu:goMenu title:@"Forward" action:@selector(navigateForward:) key:@"]" target:controller];
    NSString *upKey = [NSString stringWithFormat:@"%C", (unichar)NSUpArrowFunctionKey];
    [self addItemToMenu:goMenu title:@"Enclosing Folder" action:@selector(navigateUp:) key:upKey target:controller];
    goItem.submenu = goMenu;
    [mainMenu addItem:goItem];

    // Window menu
    NSMenuItem *windowItem = [[NSMenuItem alloc] initWithTitle:@"Window" action:nil keyEquivalent:@""];
    NSMenu *windowMenu = [[NSMenu alloc] initWithTitle:@"Window"];
    [self addItemToMenu:windowMenu title:@"Minimize" action:@selector(performMiniaturize:) key:@"m" target:nil];
    [windowMenu addItemWithTitle:@"Zoom" action:@selector(performZoom:) keyEquivalent:@""];
    [windowMenu addItem:[NSMenuItem separatorItem]];
    [self addItemToMenu:windowMenu title:@"Bring All to Front" action:@selector(arrangeInFront:) key:@"" target:NSApp];
    windowItem.submenu = windowMenu;
    [mainMenu addItem:windowItem];
    NSApp.windowsMenu = windowMenu;

    // Help menu
    NSMenuItem *helpItem = [[NSMenuItem alloc] initWithTitle:@"Help" action:nil keyEquivalent:@""];
    NSMenu *helpMenu = [[NSMenu alloc] initWithTitle:@"Help"];
    [self addItemToMenu:helpMenu title:@"Omap Website" action:@selector(openWebsite:) key:@"" target:self];
    [self addItemToMenu:helpMenu title:@"Support Omap…" action:@selector(openSupport:) key:@"" target:self];
    helpItem.submenu = helpMenu;
    [mainMenu addItem:helpItem];
    [NSApp setHelpMenu:helpMenu];

    NSApp.mainMenu = mainMenu;
}

@end

int main(int argc, const char *argv[]) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        NSApplication *application = [NSApplication sharedApplication];
        static DMAppDelegate *delegate = nil;
        delegate = [[DMAppDelegate alloc] init];
        application.delegate = delegate;
        [application run];
    }
    return 0;
}

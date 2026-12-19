#import <Foundation/Foundation.h>

/// A directory in the scanned tree. Files are not kept in memory; the direct
/// files of a folder are read on demand by +listFilesInDirectory: when that
/// folder is selected. That keeps a 1M-file home folder to a few MB of nodes.
@interface DMNode : NSObject

/// Root nodes store their absolute path; all other nodes store their last
/// path component.
@property (nonatomic, copy) NSString *name;
@property (nonatomic, weak) DMNode *parent;
@property (nonatomic, strong) NSMutableArray<DMNode *> *children;

/// Recursive totals, valid after the scan completes.
@property (nonatomic) unsigned long long size;      // allocated bytes (st_blocks * 512)
@property (nonatomic) unsigned long long fileCount; // regular files underneath
@property (nonatomic) unsigned long long itemCount; // every descendant: files + folders

/// Direct-only totals filled by the worker before the post-scan roll-up.
@property (nonatomic) unsigned long long ownSize;
@property (nonatomic) unsigned long long ownFileCount;
@property (nonatomic) unsigned long long ownItemCount;

- (NSString *)fullPath;
- (NSString *)displayName;
@end

/// One regular file in a directory, read fresh when that directory is shown.
@interface DMFile : NSObject
@property (nonatomic, copy) NSString *name;
@property (nonatomic) unsigned long long size; // allocated bytes
@end

/// Scans one folder tree on a concurrent GCD queue. Progress counters are
/// atomic; totals are rolled up and children sorted before the completion
/// block runs on the main queue. Symlinks are never followed, other volumes
/// are skipped, and hard links are counted once.
@interface DMScanner : NSObject

@property (nonatomic, readonly) unsigned long long scannedFiles;
@property (nonatomic, readonly) unsigned long long scannedBytes;
@property (nonatomic, readonly) BOOL isCancelled;

- (instancetype)initWithPath:(NSString *)path;
- (void)startWithCompletion:(void (^)(DMNode *root, NSUInteger errors, BOOL cancelled, NSTimeInterval elapsed))completion;
- (void)cancel;

/// Direct regular files (no recursion, no symlinks) for the details table.
+ (NSArray<DMFile *> *)listFilesInDirectory:(NSString *)path;

/// YES for personal-data locations Omap never enters (Photos libraries, Contacts,
/// Calendars, Reminders, Notes, Mail, Messages, Safari, iCloud Drive, app sandbox
/// containers, Apple private group containers). Keeping out of them means macOS
/// never has to show privacy prompts while scanning.
+ (BOOL)isProtectedPath:(NSString *)path;

@end

/// Finder-style decimal units (1 GB = 1,000,000,000 bytes).
NSString *DMFormatSize(unsigned long long bytes);
NSString *DMFormatCount(unsigned long long count);

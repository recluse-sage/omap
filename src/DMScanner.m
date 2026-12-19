#import "DMScanner.h"

#import <dirent.h>
#import <fcntl.h>
#import <stdatomic.h>
#import <stdbool.h>
#import <stdio.h>
#import <stdlib.h>
#import <string.h>
#import <sys/stat.h>

@implementation DMNode

- (instancetype)init {
    if ((self = [super init])) {
        _children = [NSMutableArray array];
    }
    return self;
}

- (NSString *)fullPath {
    DMNode *p = self.parent;
    if (!p) {
        return self.name;
    }
    return [p.fullPath stringByAppendingPathComponent:self.name];
}

- (NSString *)displayName {
    if (self.parent) {
        return self.name;
    }
    NSString *last = self.name.lastPathComponent;
    return last.length ? last : self.name;
}

@end

@implementation DMFile
@end

typedef struct {
    uint64_t dev;
    uint64_t ino;
} DMInodeKey;

static BOOL DMIsProtectedPath(NSString *path) {
    static NSArray<NSString *> *prefixes = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSString *home = NSHomeDirectory();
        NSArray<NSString *> *relative = @[
            @"Library/Calendars",
            @"Library/Contacts",
            @"Library/Reminders",
            @"Library/Messages",
            @"Library/Mail",
            @"Library/Safari",
            @"Library/Photos",
            @"Library/Mobile Documents",
            @"Library/Containers",
            @"Library/Daemon Containers",
            @"Library/Application Support/AddressBook",
            @"Library/Application Support/AddressBookSources",
            @"Library/Application Support/CallHistoryDB",
        ];
        NSMutableArray<NSString *> *all = [NSMutableArray array];
        for (NSString *rel in relative) {
            [all addObject:[home stringByAppendingPathComponent:rel]];
        }
        prefixes = all;
    });

    NSString *standardized = path.stringByStandardizingPath;
    for (NSString *prefix in prefixes) {
        if ([standardized isEqualToString:prefix] ||
            [standardized hasPrefix:[prefix stringByAppendingString:@"/"]]) {
            return YES;
        }
    }
    NSString *last = standardized.lastPathComponent.lowercaseString;
    if ([last hasPrefix:@"group.com.apple."]) {
        return YES;
    }
    if ([last hasSuffix:@".photoslibrary"] ||
        [last hasSuffix:@".photolibrary"] ||
        [last hasSuffix:@".migratedphotolibrary"]) {
        return YES;
    }
    return NO;
}

@implementation DMScanner {
    NSString *_rootPath;
    _Atomic uint64_t _scannedFiles;
    _Atomic uint64_t _scannedBytes;
    _Atomic uint64_t _errors;
    _Atomic bool _cancelled;

    NSCondition *_poolCondition;
    NSMutableArray<DMNode *> *_poolPending;
    NSUInteger _poolBusy;
    NSUInteger _poolWorkersLeft;
    NSMutableArray<DMNode *> *_poolAllNodes;
    NSLock *_poolNodesLock;
    NSMutableSet<NSValue *> *_poolSeenLinks;
    NSLock *_poolLinksLock;
    dev_t _poolRootDev;
}

- (instancetype)initWithPath:(NSString *)path {
    if ((self = [super init])) {
        _rootPath = [path copy];
        atomic_init(&_scannedFiles, 0);
        atomic_init(&_scannedBytes, 0);
        atomic_init(&_errors, 0);
        atomic_init(&_cancelled, false);
    }
    return self;
}

- (unsigned long long)scannedFiles {
    return atomic_load_explicit(&_scannedFiles, memory_order_relaxed);
}

- (unsigned long long)scannedBytes {
    return atomic_load_explicit(&_scannedBytes, memory_order_relaxed);
}

- (BOOL)isCancelled {
    return atomic_load_explicit(&_cancelled, memory_order_relaxed);
}

- (void)cancel {
    atomic_store_explicit(&_cancelled, true, memory_order_relaxed);
    [_poolCondition lock];
    [_poolCondition broadcast];
    [_poolCondition unlock];
}

- (void)startWithCompletion:(void (^)(DMNode *root, NSUInteger errors, BOOL cancelled, NSTimeInterval elapsed))completion {
    NSString *rootPath = _rootPath;
    CFAbsoluteTime start = CFAbsoluteTimeGetCurrent();

    struct stat rootStat;
    if (stat(rootPath.fileSystemRepresentation, &rootStat) != 0 || !S_ISDIR(rootStat.st_mode)) {
        dispatch_async(dispatch_get_main_queue(), ^{
            completion(nil, 1, NO, 0);
        });
        return;
    }
    if (DMIsProtectedPath(rootPath)) {
        dispatch_async(dispatch_get_main_queue(), ^{
            completion(nil, 0, NO, 0);
        });
        return;
    }

    DMNode *root = [DMNode new];
    root.name = rootPath;

    _poolAllNodes = [NSMutableArray arrayWithObject:root];
    _poolPending = [NSMutableArray arrayWithObject:root];
    _poolCondition = [NSCondition new];
    _poolBusy = 0;
    _poolNodesLock = [NSLock new];
    _poolLinksLock = [NSLock new];
    _poolSeenLinks = [NSMutableSet set];
    _poolRootDev = rootStat.st_dev;

    // Scanning is I/O bound. A small fixed pool of worker blocks hides slow
    // disk latency far better than GCD's default thread count for a queue.
    const NSUInteger workerCount = 8;
    _poolWorkersLeft = workerCount;

    dispatch_group_t group = dispatch_group_create();
    dispatch_queue_attr_t attr =
        dispatch_queue_attr_make_with_qos_class(DISPATCH_QUEUE_CONCURRENT, QOS_CLASS_UTILITY, 0);
    dispatch_queue_t queue = dispatch_queue_create("dev.recluse-sage.omap.scan", attr);
    for (NSUInteger i = 0; i < workerCount; i++) {
        dispatch_group_enter(group);
        dispatch_async(queue, ^{
            [self runWorker];
            dispatch_group_leave(group);
        });
    }

    dispatch_group_notify(group, dispatch_get_main_queue(), ^{
        BOOL cancelled = self.isCancelled;
        DMNode *result = nil;
        NSMutableArray<DMNode *> *allNodes = self->_poolAllNodes;
        if (!cancelled) {
            // Workers wrote direct-only totals. Seed every node, then roll
            // child totals into parents in reverse discovery order (parents
            // are always discovered before their children).
            for (DMNode *n in allNodes) {
                n.size = n.ownSize;
                n.fileCount = n.ownFileCount;
                n.itemCount = n.ownItemCount;
            }
            for (NSInteger i = (NSInteger)allNodes.count - 1; i > 0; i--) {
                DMNode *n = allNodes[(NSUInteger)i];
                DMNode *p = n.parent;
                if (p) {
                    p.size += n.size;
                    p.fileCount += n.fileCount;
                    p.itemCount += n.itemCount;
                }
            }
            for (DMNode *n in allNodes) {
                if (n.children.count > 1) {
                    [n.children sortUsingComparator:^NSComparisonResult(DMNode *a, DMNode *b) {
                        if (a.size != b.size) {
                            return a.size > b.size ? NSOrderedAscending : NSOrderedDescending;
                        }
                        return [a.name localizedCaseInsensitiveCompare:b.name];
                    }];
                }
            }
            result = root;
        }
        NSTimeInterval elapsed = CFAbsoluteTimeGetCurrent() - start;
        self->_poolCondition = nil;
        self->_poolPending = nil;
        self->_poolAllNodes = nil;
        self->_poolNodesLock = nil;
        self->_poolLinksLock = nil;
        self->_poolSeenLinks = nil;
        completion(result,
                   (NSUInteger)atomic_load_explicit(&self->_errors, memory_order_relaxed),
                   cancelled,
                   elapsed);
    });
}

- (void)runWorker {
    for (;;) {
        [_poolCondition lock];
        while (_poolPending.count == 0 && _poolBusy > 0 && !self.isCancelled) {
            [_poolCondition wait];
        }
        if (self.isCancelled || _poolPending.count == 0) {
            _poolWorkersLeft -= 1;
            [_poolCondition broadcast];
            [_poolCondition unlock];
            return;
        }
        DMNode *node = [_poolPending lastObject];
        [_poolPending removeLastObject];
        _poolBusy += 1;
        [_poolCondition unlock];

        @autoreleasepool {
            [self processNode:node];
        }

        [_poolCondition lock];
        _poolBusy -= 1;
        [_poolCondition broadcast];
        [_poolCondition unlock];
    }
}

- (void)processNode:(DMNode *)node {
    if (atomic_load_explicit(&_cancelled, memory_order_relaxed)) {
        return;
    }
    NSString *path = node.fullPath;
    DIR *dir = opendir(path.fileSystemRepresentation);
    if (!dir) {
        atomic_fetch_add_explicit(&_errors, 1, memory_order_relaxed);
        return;
    }
    // lstat() on a full path is ~60x faster than fstatat(dirfd, name) on
    // large APFS directories, so build the path in a reusable C buffer.
    const char *dirBytes = path.fileSystemRepresentation;
    size_t dirLen = strlen(dirBytes);
    char *fullPath = (char *)malloc(dirLen + 1 + 257);
    if (!fullPath) {
        closedir(dir);
        return;
    }
    memcpy(fullPath, dirBytes, dirLen);
    if (!(dirLen == 1 && dirBytes[0] == '/')) {
        fullPath[dirLen++] = '/';
    }
    unsigned long long ownSize = 0;
    unsigned long long ownFiles = 0;
    unsigned long long ownItems = 0;
    unsigned counter = 0;
    struct dirent *ent;

    while ((ent = readdir(dir)) != NULL) {
        const char *name = ent->d_name;
        if (name[0] == '.' && (name[1] == '\0' || (name[1] == '.' && name[2] == '\0'))) {
            continue;
        }
        if ((++counter & 0xFFu) == 0 && atomic_load_explicit(&_cancelled, memory_order_relaxed)) {
            break;
        }
        strlcpy(fullPath + dirLen, name, 257);
        struct stat st;
        if (lstat(fullPath, &st) != 0) {
            atomic_fetch_add_explicit(&_errors, 1, memory_order_relaxed);
            continue;
        }
        if (S_ISREG(st.st_mode)) {
            BOOL count = YES;
            if (st.st_nlink > 1) {
                DMInodeKey key = { (uint64_t)st.st_dev, (uint64_t)st.st_ino };
                NSValue *value = [NSValue valueWithBytes:&key objCType:@encode(DMInodeKey)];
                [_poolLinksLock lock];
                if ([_poolSeenLinks containsObject:value]) {
                    count = NO;
                } else {
                    [_poolSeenLinks addObject:value];
                }
                [_poolLinksLock unlock];
            }
            if (count) {
                unsigned long long bytes = (unsigned long long)st.st_blocks * 512ULL;
                ownSize += bytes;
                ownFiles += 1;
                ownItems += 1;
                atomic_fetch_add_explicit(&_scannedFiles, 1, memory_order_relaxed);
                atomic_fetch_add_explicit(&_scannedBytes, bytes, memory_order_relaxed);
            }
        } else if (S_ISDIR(st.st_mode)) {
            if (st.st_dev != _poolRootDev) {
                continue;
            }
            NSString *childName = [NSString stringWithUTF8String:name];
            if (!childName) {
                continue;
            }
            if (DMIsProtectedPath([path stringByAppendingPathComponent:childName])) {
                continue;
            }
            DMNode *child = [DMNode new];
            child.name = childName;
            child.parent = node;
            ownItems += 1;
            [node.children addObject:child];
            [_poolNodesLock lock];
            [_poolAllNodes addObject:child];
            [_poolNodesLock unlock];

            [_poolCondition lock];
            [_poolPending addObject:child];
            [_poolCondition broadcast];
            [_poolCondition unlock];
        }
    }
    closedir(dir);
    free(fullPath);
    node.ownSize = ownSize;
    node.ownFileCount = ownFiles;
    node.ownItemCount = ownItems;
}

+ (NSArray<DMFile *> *)listFilesInDirectory:(NSString *)path {
    NSMutableArray<DMFile *> *files = [NSMutableArray array];
    DIR *dir = opendir(path.fileSystemRepresentation);
    if (!dir) {
        return files;
    }
    const char *dirBytes = path.fileSystemRepresentation;
    size_t dirLen = strlen(dirBytes);
    char *fullPath = (char *)malloc(dirLen + 1 + 257);
    if (!fullPath) {
        closedir(dir);
        return files;
    }
    memcpy(fullPath, dirBytes, dirLen);
    if (!(dirLen == 1 && dirBytes[0] == '/')) {
        fullPath[dirLen++] = '/';
    }
    struct dirent *ent;
    while ((ent = readdir(dir)) != NULL) {
        const char *name = ent->d_name;
        if (name[0] == '.' && (name[1] == '\0' || (name[1] == '.' && name[2] == '\0'))) {
            continue;
        }
        strlcpy(fullPath + dirLen, name, 257);
        struct stat st;
        if (lstat(fullPath, &st) != 0 || !S_ISREG(st.st_mode)) {
            continue;
        }
        NSString *fileName = [NSString stringWithUTF8String:name];
        if (!fileName) {
            continue;
        }
        DMFile *file = [DMFile new];
        file.name = fileName;
        file.size = (unsigned long long)st.st_blocks * 512ULL;
        [files addObject:file];
    }
    closedir(dir);
    free(fullPath);
    return files;
}

+ (BOOL)isProtectedPath:(NSString *)path {
    return DMIsProtectedPath(path);
}

@end

NSString *DMFormatSize(unsigned long long bytes) {
    if (bytes == 0) {
        return @"0 bytes";
    }
    double v = (double)bytes;
    const char *unit;
    if (v >= 1e9) {
        v /= 1e9;
        unit = "GB";
    } else if (v >= 1e6) {
        v /= 1e6;
        unit = "MB";
    } else if (v >= 1e3) {
        v /= 1e3;
        unit = "KB";
    } else {
        return [NSString stringWithFormat:@"%llu bytes", bytes];
    }
    if (v >= 100.0) {
        return [NSString stringWithFormat:@"%.0f %s", v, unit];
    }
    if (v >= 10.0) {
        return [NSString stringWithFormat:@"%.1f %s", v, unit];
    }
    return [NSString stringWithFormat:@"%.2f %s", v, unit];
}

NSString *DMFormatCount(unsigned long long count) {
    char raw[32];
    snprintf(raw, sizeof(raw), "%llu", count);
    size_t len = strlen(raw);
    char out[48];
    size_t oi = 0;
    for (size_t i = 0; i < len; i++) {
        if (i > 0 && ((len - i) % 3) == 0) {
            out[oi++] = ',';
        }
        out[oi++] = raw[i];
    }
    out[oi] = '\0';
    return [NSString stringWithUTF8String:out];
}

#import <Foundation/Foundation.h>
#import "DMScanner.h"
#import "DMTreemapView.h"

#import <math.h>
#import <stdio.h>
#import <sys/stat.h>
#import <unistd.h>

static int failures = 0;

static void check(BOOL condition, const char *message) {
    if (condition) {
        printf("ok: %s\n", message);
    } else {
        failures++;
        fprintf(stderr, "FAIL: %s\n", message);
    }
}

static void writeFile(NSString *path, size_t bytes) {
    [[NSFileManager defaultManager] createDirectoryAtPath:[path stringByDeletingLastPathComponent]
                              withIntermediateDirectories:YES
                                               attributes:nil
                                                    error:nil];
    NSMutableData *data = [NSMutableData dataWithLength:bytes];
    [data writeToFile:path atomically:NO];
}

static unsigned long long allocSize(NSString *path) {
    struct stat st;
    if (lstat(path.fileSystemRepresentation, &st) != 0) {
        return 0;
    }
    return (unsigned long long)st.st_blocks * 512ULL;
}

static void testFormatters(void) {
    check([DMFormatSize(0) isEqualToString:@"0 bytes"], "format zero bytes");
    check([DMFormatSize(1000) isEqualToString:@"1.00 KB"], "format KB");
    check([DMFormatSize(1500000) isEqualToString:@"1.50 MB"], "format MB");
    check([DMFormatSize(1500000000) isEqualToString:@"1.50 GB"], "format GB");
    check([DMFormatCount(1234567) isEqualToString:@"1,234,567"], "format count grouping");
}

static void testSquarify(void) {
    CGFloat areas[5] = {0.40, 0.25, 0.20, 0.10, 0.05};
    CGRect bounds = CGRectMake(10, 20, 400, 300);
    CGRect rects[5];
    DMSquarify(areas, 5, bounds, rects);

    CGFloat totalArea = 0;
    BOOL inside = YES;
    for (int i = 0; i < 5; i++) {
        totalArea += rects[i].size.width * rects[i].size.height;
        if (rects[i].size.width < 0 || rects[i].size.height < 0 ||
            CGRectGetMinX(rects[i]) < CGRectGetMinX(bounds) - 0.01 ||
            CGRectGetMinY(rects[i]) < CGRectGetMinY(bounds) - 0.01 ||
            CGRectGetMaxX(rects[i]) > CGRectGetMaxX(bounds) + 0.01 ||
            CGRectGetMaxY(rects[i]) > CGRectGetMaxY(bounds) + 0.01) {
            inside = NO;
        }
    }
    check(inside, "squarify keeps every rect inside the bounds within 0.01 px");
    check(fabs(totalArea - bounds.size.width * bounds.size.height) < 1.0,
          "squarify tile areas fill the bounds");
    BOOL overlap = NO;
    for (int i = 0; i < 5; i++) {
        for (int j = i + 1; j < 5; j++) {
            CGRect inter = CGRectIntersection(rects[i], rects[j]);
            if (!CGRectIsNull(inter) && inter.size.width > 0.01 && inter.size.height > 0.01) {
                overlap = YES;
            }
        }
    }
    check(!overlap, "squarify tiles do not overlap");
}

int main(void) {
    @autoreleasepool {
        testFormatters();
        testSquarify();

        NSString *base = [NSTemporaryDirectory() stringByAppendingPathComponent:
            [NSString stringWithFormat:@"omap-selftest-%d", getpid()]];
        NSFileManager *fm = [NSFileManager defaultManager];
        [fm removeItemAtPath:base error:nil];
        [fm createDirectoryAtPath:base withIntermediateDirectories:YES attributes:nil error:nil];

        NSString *alpha = [base stringByAppendingPathComponent:@"Alpha"];
        NSString *beta = [base stringByAppendingPathComponent:@"Beta"];
        NSString *gamma = [base stringByAppendingPathComponent:@"Gamma"];
        NSString *rootFile = [base stringByAppendingPathComponent:@"root.txt"];
        NSString *big = [alpha stringByAppendingPathComponent:@"big.bin"];
        NSString *deep = [alpha stringByAppendingPathComponent:@"nested/deep.bin"];
        NSString *betaFile = [beta stringByAppendingPathComponent:@"file.bin"];
        NSString *hard = [gamma stringByAppendingPathComponent:@"hard.bin"];
        writeFile(rootFile, 3000);
        writeFile(big, 40000);
        writeFile(deep, 15000);
        writeFile(betaFile, 12000);
        [fm createDirectoryAtPath:gamma withIntermediateDirectories:YES attributes:nil error:nil];
        check(link([betaFile fileSystemRepresentation], [hard fileSystemRepresentation]) == 0,
              "fixture hard link created");
        check(symlink([rootFile fileSystemRepresentation], [[base stringByAppendingPathComponent:@"link.txt"] fileSystemRepresentation]) == 0,
              "fixture file symlink created");
        check(symlink([alpha fileSystemRepresentation], [[base stringByAppendingPathComponent:@"dirlink"] fileSystemRepresentation]) == 0,
              "fixture folder symlink created");

        // Protected personal-data folders must be skipped: no counts, no size, no descent.
        writeFile([base stringByAppendingPathComponent:@"private.photoslibrary/photo.bin"], 40000);
        writeFile([base stringByAppendingPathComponent:@"group.com.apple.notes/note.bin"], 40000);
        check([DMScanner isProtectedPath:[base stringByAppendingPathComponent:@"private.photoslibrary"]],
              "Photos libraries are protected");
        check([DMScanner isProtectedPath:[base stringByAppendingPathComponent:@"group.com.apple.notes"]],
              "Apple private group containers are protected");
        check([DMScanner isProtectedPath:[NSHomeDirectory() stringByAppendingPathComponent:@"Library/Calendars"]],
              "Calendars in the home Library are protected");
        check(![DMScanner isProtectedPath:alpha], "ordinary folders are not protected");

        unsigned long long expectedSize = allocSize(rootFile) + allocSize(big) + allocSize(deep) + allocSize(betaFile);

        __block BOOL finished = NO;
        __block DMNode *scannedRoot = nil;
        __block NSUInteger scanErrors = 0;
        __block BOOL wasCancelled = YES;
        DMScanner *scanner = [[DMScanner alloc] initWithPath:base];
        [scanner startWithCompletion:^(DMNode *root, NSUInteger errors, BOOL cancelled, NSTimeInterval elapsed) {
            (void)elapsed;
            scannedRoot = root;
            scanErrors = errors;
            wasCancelled = cancelled;
            finished = YES;
        }];
        while (!finished) {
            [[NSRunLoop currentRunLoop] runMode:NSDefaultRunLoopMode beforeDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
        }

        check(!wasCancelled && scannedRoot != nil, "scan completes without cancellation");
        check(scanErrors == 0, "scan reports no read errors on the fixture");
        check(scannedRoot.size == expectedSize, "allocated size matches stat() totals with hard link counted once");
        check(scannedRoot.fileCount == 4, "symlinks skipped and the hard link counted once");
        check(scannedRoot.itemCount == 8, "item count includes every file and nested folder");
        check(scannedRoot.children.count == 3, "three top-level folders");
        check([[scannedRoot.children[0] name] isEqualToString:@"Alpha"],
              "children are sorted biggest first");
        DMNode *alphaNode = scannedRoot.children[0];
        check(alphaNode.size == allocSize(big) + allocSize(deep), "nested file size rolls up to its parent");
        check(alphaNode.fileCount == 2 && alphaNode.itemCount == 3, "nested counts roll up to their parent");
        check(alphaNode.children.count == 1 && [[alphaNode.children[0] name] isEqualToString:@"nested"],
              "nested folder is present in the tree");
        check([[alphaNode.children[0] fullPath] hasSuffix:@"/Alpha/nested"], "fullPath walks the parent chain");

        NSArray<DMFile *> *files = [DMScanner listFilesInDirectory:alpha];
        BOOL onlyBig = files.count == 1 && [files[0].name isEqualToString:@"big.bin"];
        check(onlyBig, "on-demand listFiles returns only direct regular files");

        // A protected folder explicitly picked as the scan root is scanned.
        __block BOOL protectedDone = NO;
        __block DMNode *protectedRoot = nil;
        NSString *photoDir = [base stringByAppendingPathComponent:@"private.photoslibrary"];
        DMScanner *protectedScanner = [[DMScanner alloc] initWithPath:photoDir];
        [protectedScanner startWithCompletion:^(DMNode *root, NSUInteger errors, BOOL cancelled, NSTimeInterval elapsed) {
            (void)errors;
            (void)cancelled;
            (void)elapsed;
            protectedRoot = root;
            protectedDone = YES;
        }];
        while (!protectedDone) {
            [[NSRunLoop currentRunLoop] runMode:NSDefaultRunLoopMode beforeDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
        }
        check(protectedRoot != nil && protectedRoot.fileCount == 1 &&
              protectedRoot.size == allocSize([photoDir stringByAppendingPathComponent:@"photo.bin"]),
              "an explicitly chosen protected folder is scanned as the root");

        scannedRoot = nil;
        protectedRoot = nil;
        [fm removeItemAtPath:base error:nil];
    }
    if (failures == 0) {
        printf("all tests passed\n");
        return 0;
    }
    fprintf(stderr, "%d test(s) failed\n", failures);
    return 1;
}

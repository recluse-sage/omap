#import <AppKit/AppKit.h>

@class DMTreemapView;

@protocol DMTreemapViewDelegate <NSObject>
@optional
- (void)treemapView:(DMTreemapView *)view didSelectRow:(NSInteger)row;
- (void)treemapView:(DMTreemapView *)view didActivateRow:(NSInteger)row;
@end

/// One tile in the map: a directory or file from the current folder.
@interface DMTreemapItem : NSObject
@property (nonatomic, copy) NSString *name;
@property (nonatomic, copy) NSString *fullPath;
@property (nonatomic) unsigned long long size;
/// Row index in the details table, or -1 for the aggregate "smaller items" tile.
@property (nonatomic) NSInteger rowIndex;
@end

/// Squarified treemap layout. `areas` are positive and sorted in descending
/// order; `rectsOut` receives non-overlapping rects inside `bounds` whose
/// areas are proportional to the inputs.
void DMSquarify(const CGFloat *areas, NSUInteger count, CGRect bounds, CGRect *rectsOut);

@interface DMTreemapView : NSView
@property (nonatomic, weak) id<DMTreemapViewDelegate> delegate;
@property (nonatomic) NSInteger selectedRow;
- (void)setItems:(NSArray<DMTreemapItem *> *)items;
@end

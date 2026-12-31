// Eyes for a Mac whose screen is locked or asleep, loaded into the trial app by `behind.py` and never shipped.
// There the window server gives empty captures and no refreshes, so this draws the app's own windows with
// Core Animation, ticks its frame clock, and stands in for the pointer, the screen's size and less motion.
// It sends no event anywhere: `$TRIAL/eyes` holds one order, `shot <name>` or `at <x> <y>`, removed when done.
#import <AppKit/AppKit.h>
#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>

static NSString *folder;
static NSPoint pointer = {-1000, -1000};
static NSSize small;
static BOOL calm;

@interface Tick : NSObject
@property(nonatomic) BOOL paused;
@property(nonatomic) CFTimeInterval targetTimestamp;
@end
@implementation Tick { id to; SEL what; dispatch_source_t beat; }
- (id)initTo:(id)t what:(SEL)s {
    self = [super init]; to = t; what = s;
    beat = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    dispatch_source_set_timer(beat, DISPATCH_TIME_NOW, NSEC_PER_SEC / 60, 0);
    __weak Tick *me = self;
    dispatch_source_set_event_handler(beat, ^{ [me beat]; });
    dispatch_resume(beat);
    return self;
}
- (void)beat {
    if (_paused) return;
    _targetTimestamp = CACurrentMediaTime();
    ((void (*)(id, SEL, id))[to methodForSelector:what])(to, what, self);
}
- (void)addToRunLoop:(NSRunLoop *)l forMode:(NSString *)m {}
- (void)invalidate { dispatch_source_cancel(beat); }
@end

static void swap(Class c, SEL s, id block) { method_setImplementation(class_getInstanceMethod(c, s), imp_implementationWithBlock(block)); }

static CGImageRef draw(NSWindow *w, id<MTLDevice> gpu, CGFloat scale) {
    CALayer *root = w.contentView.layer;
    if (!root) return NULL;
    NSUInteger wide = w.frame.size.width * scale, tall = w.frame.size.height * scale;
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:wide height:tall mipmapped:NO];
    d.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
    d.storageMode = MTLStorageModeShared;
    id<MTLTexture> to = [gpu newTextureWithDescriptor:d];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CARenderer *r = [CARenderer rendererWithMTLTexture:to options:@{kCARendererColorSpace: (__bridge id)space}];
    CATransform3D was = root.transform;
    [CATransaction begin]; [CATransaction setDisableActions:YES];
    root.transform = CATransform3DMakeScale(scale, scale, 1);
    [CATransaction commit];
    r.layer = root;
    r.bounds = CGRectMake(root.frame.origin.x, root.frame.origin.y, wide, tall);
    // It draws only what has been committed since it was given the layer.
    [CATransaction flush];
    for (int i = 0; i < 3; i++) { [r beginFrameAtTime:CACurrentMediaTime() timeStamp:NULL]; [r addUpdateRect:r.bounds]; [r render]; [r endFrame]; usleep(15000); }
    r.layer = nil;
    [CATransaction begin]; [CATransaction setDisableActions:YES]; root.transform = was; [CATransaction commit];
    NSMutableData *up = [NSMutableData dataWithLength:wide * tall * 4], *rows = [NSMutableData dataWithLength:wide * tall * 4];
    [to getBytes:up.mutableBytes bytesPerRow:wide * 4 fromRegion:MTLRegionMake2D(0, 0, wide, tall) mipmapLevel:0];
    for (NSUInteger y = 0; y < tall; y++) memcpy((char *)rows.mutableBytes + y * wide * 4, (char *)up.bytes + (tall - 1 - y) * wide * 4, wide * 4);
    CGDataProviderRef p = CGDataProviderCreateWithCFData((__bridge CFDataRef)rows);
    CGImageRef out = CGImageCreate(wide, tall, 8, 32, wide * 4, space, kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst, p, NULL, NO, 0);
    CGDataProviderRelease(p); CGColorSpaceRelease(space);
    return out;
}

/// Every window the app shows, the way it lies on the screen, over `$TRIAL/desk.jpg` or a plain colour.
static void shoot(NSString *name) {
    id<MTLDevice> gpu = MTLCreateSystemDefaultDevice();
    NSScreen *s = NSScreen.mainScreen;
    NSRect all = s.frame;
    CGFloat k = s.backingScaleFactor;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef c = CGBitmapContextCreate(NULL, all.size.width * k, all.size.height * k, 8, 0, space, kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little);
    CGColorSpaceRelease(space);
    CGRect whole = CGRectMake(0, 0, all.size.width * k, all.size.height * k);
    CGContextSetRGBFillColor(c, .35, .42, .5, 1); CGContextFillRect(c, whole);
    NSString *under = [NSString stringWithContentsOfFile:[folder stringByAppendingPathComponent:@"desk"] encoding:4 error:nil];
    NSImage *desk = under.length ? [[NSImage alloc] initWithContentsOfFile:under] : nil;
    if (desk) CGContextDrawImage(c, whole, [desk CGImageForProposedRect:NULL context:nil hints:nil]);
    NSArray *shown = [[NSApp.windows filteredArrayUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(NSWindow *w, id _) { return w.isVisible && w.frame.size.height > 1; }]]
        sortedArrayWithOptions:NSSortStable usingComparator:^(NSWindow *a, NSWindow *b) { return [@(a.level) compare:@(b.level)]; }];
    for (NSWindow *w in shown) {
        CGImageRef i = draw(w, gpu, k);
        if (!i) continue;
        NSRect f = w.frame;
        CGContextSetAlpha(c, w.alphaValue);
        CGContextDrawImage(c, CGRectMake((f.origin.x - all.origin.x) * k, (f.origin.y - all.origin.y) * k, f.size.width * k, f.size.height * k), i);
        CGImageRelease(i);
    }
    CGImageRef out = CGBitmapContextCreateImage(c);
    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:out];
    [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:[folder stringByAppendingPathComponent:[name stringByAppendingString:@".png"]] atomically:YES];
    CGImageRelease(out); CGContextRelease(c);
}

static void obey(void) {
    NSString *path = [folder stringByAppendingPathComponent:@"eyes"];
    NSString *order = [NSString stringWithContentsOfFile:path encoding:4 error:nil];
    NSArray<NSString *> *w = [order componentsSeparatedByString:@" "];
    if (w.count == 2 && [w[0] isEqual:@"shot"]) shoot(w[1]);
    else if (w.count == 3 && [w[0] isEqual:@"at"]) pointer = NSMakePoint(w[1].doubleValue, w[2].doubleValue);
    else return;
    unlink(path.fileSystemRepresentation);
}

__attribute__((constructor)) static void open_eyes(void) {
    @autoreleasepool {
        NSDictionary *env = NSProcessInfo.processInfo.environment;
        folder = env[@"TRIAL"];
        calm = [env[@"CALM"] boolValue];
        small = NSSizeFromString(env[@"SCREEN"] ?: @"");
        swap(object_getClass(NSEvent.class), @selector(mouseLocation), ^NSPoint(id _) { return pointer; });
        swap(NSWorkspace.class, @selector(accessibilityDisplayShouldReduceMotion), ^BOOL(id _) { return calm; });
        swap(NSView.class, @selector(displayLinkWithTarget:selector:), ^id(id _, id to, SEL what) { return [[Tick alloc] initTo:to what:what]; });
        swap(NSWindow.class, @selector(animator), ^id(id me) { return me; });
        if (small.width > 0) {
            swap(NSScreen.class, @selector(frame), ^NSRect(id _) { return NSMakeRect(0, 0, small.width, small.height); });
            swap(NSScreen.class, @selector(visibleFrame), ^NSRect(id _) { return NSMakeRect(0, 70, small.width, small.height - 100); });
        }
        static dispatch_source_t look;
        look = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
        dispatch_source_set_timer(look, DISPATCH_TIME_NOW, NSEC_PER_SEC / 50, 0);
        dispatch_source_set_event_handler(look, ^{ @autoreleasepool { obey(); } });
        dispatch_resume(look);
    }
}

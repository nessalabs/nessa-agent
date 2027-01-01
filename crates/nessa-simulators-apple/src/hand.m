#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <dlfcn.h>
#import <mach/mach_time.h>
#import <unistd.h>

@interface CADisplay : NSObject
+ (NSArray<CADisplay *> *)displays;
@property(readonly) NSString *uniqueId;
@property(readonly) uint32_t displayId;
@property(readonly) CGRect bounds;
@property(readonly, getter=isExternal) BOOL external;
@end

@interface HIDVirtualEventService : NSObject
@property(weak) id delegate;
@property(readonly) uint64_t serviceID;
- (void)setDispatchQueue:(dispatch_queue_t)queue;
- (void)activate;
- (void)cancel;
- (BOOL)dispatchEvent:(id)event;
@end

enum { DigitizerPage = 0x0d, TouchScreen = 0x04 };
enum { DesktopPage = 0x01, Keyboard = 0x06 };
enum { ConsumerPage = 0x0c, ConsumerControl = 0x01 };
enum { ServiceSeen = 10, ServiceEnded = 11 };
enum { Range = 1 << 0, Touch = 1 << 1, Position = 1 << 2, Identity = 1 << 5 };
enum { FromEdge = 1 << 18, FirstEdge = 24 };
enum { HandTransducer = 3, BuiltInField = 4, DisplayIntegratedField = 0xB0019 };

static const int64_t SeenTime = 3 * NSEC_PER_SEC;
static const useconds_t CancelTime = 100000;
static const int InputServiceRestarted = 3;
static BOOL ending;

@interface Device : NSObject
@property NSDictionary *properties;
@property HIDVirtualEventService *service;
@property dispatch_semaphore_t seen;
@end

@implementation Device
- (id)propertyForKey:(NSString *)key forService:(id)service {
  return self.properties[key];
}
- (BOOL)setProperty:(id)value forKey:(NSString *)key forService:(id)service {
  return YES;
}
- (id)copyEventMatching:(id)matching forService:(id)service {
  return nil;
}
- (BOOL)setOutputEvent:(id)event forService:(id)service {
  return YES;
}
- (void)notification:(NSInteger)type withProperty:(id)property forService:(id)service {
  if (type == ServiceSeen) dispatch_semaphore_signal(self.seen);
  if (type == ServiceEnded && !ending) _exit(InputServiceRestarted);
}
@end

static CFTypeRef (*newHand)(CFAllocatorRef, uint64_t, uint32_t transducer, uint32_t index,
                            uint32_t identity, uint32_t mask, uint32_t buttons, double x,
                            double y, double z, double pressure, double barrel,
                            Boolean range, Boolean touch, uint32_t options);
static CFTypeRef (*newFinger)(CFAllocatorRef, uint64_t, uint32_t index, uint32_t identity,
                              uint32_t mask, double x, double y, double z,
                              double pressure, double twist, Boolean range,
                              Boolean touch, uint32_t options);
static CFTypeRef (*newKey)(CFAllocatorRef, uint64_t, uint32_t page, uint32_t usage,
                           Boolean down, uint32_t options);
static void (*append)(CFTypeRef, CFTypeRef, uint32_t);
static void (*setInteger)(CFTypeRef, uint32_t field, CFIndex);

static Device *begun(uint32_t page, uint32_t usage, NSArray *pairs, NSDictionary *more) {
  Device *made = [Device new];
  NSMutableDictionary *all = [@{
    @"PrimaryUsagePage" : @(page),
    @"PrimaryUsage" : @(usage),
    @"DeviceUsagePairs" : pairs,
    @"Product" : @"Nessa",
    @"VendorID" : @0,
    @"ProductID" : @0,
    @"VersionNumber" : @0,
  } mutableCopy];
  [all addEntriesFromDictionary:more];
  made.properties = all;
  made.seen = dispatch_semaphore_create(0);
  made.service = [NSClassFromString(@"HIDVirtualEventService") new];
  made.service.delegate = made;
  [made.service setDispatchQueue:dispatch_queue_create("nessa-hand", DISPATCH_QUEUE_SERIAL)];
  [made.service activate];
  return made.service.serviceID ? made : nil;
}

static BOOL isSeen(Device *device) {
  return dispatch_semaphore_wait(device.seen, dispatch_time(DISPATCH_TIME_NOW, SeenTime)) == 0;
}

static NSDictionary *pair(uint32_t page, uint32_t usage) {
  return @{@"DeviceUsagePage" : @(page), @"DeviceUsage" : @(usage)};
}

static Device *screenOn(CADisplay *display) {
  NSMutableDictionary *more =
      [@{@"Built-In" : @YES, @"DisplayIntegrated" : @YES} mutableCopy];
  more[@"displayUUID"] = display.uniqueId;
  return begun(DigitizerPage, TouchScreen, @[ pair(DigitizerPage, TouchScreen) ], more);
}

static Device *keys;

static Device *keyboard(void) {
  if (keys) return keys;
  NSArray *pairs = @[ pair(DesktopPage, Keyboard), pair(ConsumerPage, ConsumerControl) ];
  Device *made = begun(DesktopPage, Keyboard, pairs, @{@"Built-In" : @NO});
  if (made && isSeen(made)) keys = made;
  if (keys || !made) return keys;
  made.service.delegate = nil;
  [made.service cancel];
  return keys;
}

static BOOL sent(Device *device, CFTypeRef event) {
  return [device.service dispatchEvent:CFBridgingRelease(event)];
}

static BOOL touched(Device *screen, char phase, char edge, double x, double y) {
  uint64_t now = mach_absolute_time();
  BOOL isDown = phase != 'u';
  uint32_t mask = phase == 'm' ? Position : Range | Touch | (isDown ? Identity : 0);
  const char *edges = "btrl", *found = strchr(edges, edge);
  uint32_t from = found ? FromEdge | 1 << (FirstEdge + (found - edges)) : 0;
  CFTypeRef hand = newHand(NULL, now, HandTransducer, 0, 0, mask, 0, x, y, 0, 0, 0, isDown,
                           isDown, 0);
  CFTypeRef finger =
      newFinger(NULL, now, 1, 2, mask | from, x, y, 0, 0, 0, isDown, isDown, 0);
  for (int each = 0; each < 2; each += 1) {
    setInteger(each ? finger : hand, BuiltInField, 1);
    setInteger(each ? finger : hand, DisplayIntegratedField, 1);
  }
  append(hand, finger, 0);
  CFRelease(finger);
  return sent(screen, hand);
}

static const char *obeyed(const char *line, NSDictionary<NSNumber *, Device *> *screens) {
  char way[8] = "", edge = '-', extra = 0;
  unsigned display = 0, page = 0, usage = 0;
  double x = 0, y = 0;
  if (sscanf(line, "key %7s %u %u %c", way, &page, &usage, &extra) == 3) {
    BOOL isDown = strcmp(way, "down") == 0;
    if (!isDown && strcmp(way, "up") != 0) return "not a command";
    Device *keys = keyboard();
    if (!keys) return "this iOS took no keyboard";
    CFTypeRef key = newKey(NULL, mach_absolute_time(), page, usage, isDown, 0);
    return sent(keys, key) ? NULL : "not taken";
  }
  if (sscanf(line, "%7s %u %c %lf %lf %c", way, &display, &edge, &x, &y, &extra) != 5)
    return "not a command";
  BOOL isStep = !strcmp(way, "down") || !strcmp(way, "move") || !strcmp(way, "up");
  if (!isStep || !strchr("-blrt", edge)) return "not a command";
  if (!(x >= 0 && x <= 1 && y >= 0 && y <= 1)) return "not a place";
  Device *screen = screens[@(display)];
  if (!screen) return "no such screen";
  return touched(screen, way[0], edge, x, y) ? NULL : "not taken";
}

static int refused(const char *why) {
  printf("ERROR %s\n", why);
  return 1;
}

int main(void) {
  @autoreleasepool {
    dlopen("/System/Library/PrivateFrameworks/HID.framework/HID", RTLD_NOW);
    dlopen("/System/Library/Frameworks/QuartzCore.framework/QuartzCore", RTLD_NOW);
    void *io = dlopen("/System/Library/Frameworks/IOKit.framework/IOKit", RTLD_NOW);
    newHand = dlsym(io, "IOHIDEventCreateDigitizerEvent");
    newFinger = dlsym(io, "IOHIDEventCreateDigitizerFingerEvent");
    newKey = dlsym(io, "IOHIDEventCreateKeyboardEvent");
    append = dlsym(io, "IOHIDEventAppendEvent");
    setInteger = dlsym(io, "IOHIDEventSetIntegerValue");
    if (!newHand || !newFinger || !newKey || !append || !setInteger)
      return refused("this iOS has no such events");

    NSMutableDictionary<NSNumber *, Device *> *screens = [NSMutableDictionary dictionary];
    NSMutableString *ready = [NSMutableString stringWithString:@"READY"];
    for (CADisplay *each in [NSClassFromString(@"CADisplay") displays]) {
      CGSize size = each.bounds.size;
      if (each.external || size.width < 1) continue;
      Device *screen = screenOn(each);
      if (!screen || !isSeen(screen)) return refused("this iOS took no touch screen");
      screens[@(each.displayId)] = screen;
      [ready appendFormat:@" %u:%.0fx%.0f", each.displayId, size.width, size.height];
    }
    if (screens.count == 0) return refused("this iOS has no screen");
    puts(ready.UTF8String);
    fflush(stdout);

    char *line = NULL;
    size_t room = 0;
    while (getline(&line, &room, stdin) > 0) {
      @autoreleasepool {
        const char *why = obeyed(line, screens);
        if (why) refused(why);
        else puts("OK");
        fflush(stdout);
      }
    }
    ending = YES;
    for (Device *each in screens.allValues) [each.service cancel];
    [keys.service cancel];
    usleep(CancelTime);
  }
  _exit(0);
}

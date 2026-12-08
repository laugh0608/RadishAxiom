// Local lifecycle fixture. The only instance returned by the factory is this NSObject.
#import <Foundation/Foundation.h>
#import <Virtualization/Virtualization.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

static void require(BOOL condition, NSString *message) {
    if (!condition) { fprintf(stderr, "%s\n", message.UTF8String); exit(2); }
}
#include "storage_run.h"

@interface SimulatedVM : NSObject
@property(nonatomic,weak) id<VZVirtualMachineDelegate> delegate;
@property VZVirtualMachineState state;
@property NSString *scenario;
@property NSFileHandle *output;
@end

@implementation SimulatedVM
- (void)startWithCompletionHandler:(void (^)(NSError *))complete {
    self.state = VZVirtualMachineStateRunning;
    complete(nil);
    if ([self.scenario isEqual:@"cancel"]) { interrupted = SIGTERM; return; }
    if ([self.scenario isEqual:@"limit"] || [self.scenario isEqual:@"overflow"]) {
        size_t size = STORAGE_FRAME_BYTES + [self.scenario isEqual:@"overflow"];
        NSData *payload = [NSData dataWithBytesNoCopy:calloc(1, size) length:size];
        // The pipe has bounded capacity. Leave the run loop free to drain it.
        NSFileHandle *output = self.output;
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_DEFAULT, 0), ^{
            [output writeData:payload];
            dispatch_async(dispatch_get_main_queue(), ^{ [self finish]; });
        });
        return;
    }
    [self.output writeData:[@"synthetic\n" dataUsingEncoding:NSUTF8StringEncoding]];
    [self finish];
}
- (void)finish {
    self.state = VZVirtualMachineStateStopped;
    VZVirtualMachine *vm = (VZVirtualMachine *)(id)self;
    if ([self.scenario isEqual:@"wrong"]) vm = nil;
    if ([self.scenario isEqual:@"error"])
        [self.delegate virtualMachine:vm didStopWithError:[NSError errorWithDomain:@"fixture" code:1 userInfo:nil]];
    else [self.delegate guestDidStopVirtualMachine:vm];
}
- (BOOL)canStop { return self.state == VZVirtualMachineStateRunning; }
- (void)stopWithCompletionHandler:(void (^)(NSError *))complete {
    self.state = VZVirtualMachineStateStopped;
    complete(nil);
}
@end

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (getuid() == 0 || argc != 2) return 2;
        NSString *scenario = [NSString stringWithUTF8String:argv[1]];
        if (![@[@"success",@"wrong",@"error",@"cancel",@"limit",@"overflow"] containsObject:scenario]) return 2;
        NSPipe *pipe = [NSPipe pipe];
        return runStorageVM(pipe, ^VZVirtualMachine *{
            SimulatedVM *instance = [SimulatedVM new];
            instance.scenario = scenario;
            instance.output = pipe.fileHandleForWriting;
            return (VZVirtualMachine *)(id)instance;
        });
    }
}

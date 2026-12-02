// Both build variants construct and read back the same device graph before proceeding.
#import <Foundation/Foundation.h>
#import <Virtualization/Virtualization.h>
#import <CommonCrypto/CommonDigest.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#include "storage-pins.h"

static void require(BOOL ok, NSString *message) {
    if (!ok) {
        fprintf(stderr, "%s\n", message.UTF8String);
        exit(1);
    }
}

static void input(NSString *path, size_t size, NSString *sha) {
    int fd = open(path.fileSystemRepresentation, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    struct stat st;
    require(fd >= 0 && !fstat(fd, &st) && S_ISREG(st.st_mode) && st.st_size == (off_t)size, @"boot input type or size mismatch");
    CC_SHA256_CTX ctx;
    CC_SHA256_Init(&ctx);
    unsigned char block[65536], digest[CC_SHA256_DIGEST_LENGTH];
    size_t remaining = size;
    while (remaining) {
        ssize_t count = read(fd, block, MIN(remaining, sizeof(block)));
        require(count > 0, @"reading boot input");
        CC_SHA256_Update(&ctx, block, (CC_LONG)count);
        remaining -= (size_t)count;
    }
    close(fd);
    CC_SHA256_Final(digest, &ctx);
    NSMutableString *hex = [NSMutableString string];
    for (size_t i = 0; i < sizeof(digest); i++) [hex appendFormat:@"%02x", digest[i]];
    require([hex isEqualToString:sha], @"boot input digest mismatch");
}

#ifdef STORAGE_EXECUTION
#include "storage_run.h"
#endif

int main(int argc, const char **argv) {
    @autoreleasepool {
#ifdef STORAGE_EXECUTION
        require(argc == 1, @"storage worker accepts no arguments");
        checkRunAuthority();
        NSString *bundle = @STORAGE_ROOT "/boot";
        (void)argv;
#else
        require(argc == 3 && !strcmp(argv[1], "--review-bundle"), @"expected --review-bundle ABSOLUTE_DIRECTORY");
        NSString *bundle = [NSString stringWithUTF8String:argv[2]];
        require(bundle.isAbsolutePath, @"expected absolute bundle path");
#endif
        NSURL *dir = [NSURL fileURLWithPath:bundle isDirectory:YES];
        NSURL *kernel = [dir URLByAppendingPathComponent:@"Image"];
        NSURL *initrd = [dir URLByAppendingPathComponent:@STORAGE_ARCHIVE];
        input(kernel.path, 36306944, @KERNEL_SHA);
        input(initrd.path, STORAGE_BYTES, @STORAGE_SHA);

#ifdef STORAGE_EXECUTION
        NSURL *fixture = [NSURL fileURLWithPath:@STORAGE_ROOT "/" STORAGE_DISK];
#else
        // Only this 4 KiB synthetic, zero-filled test file may be opened for the API readback.
        // A protected execution path must pin the real 256 MiB file separately.
        NSURL *fixture = [dir URLByAppendingPathComponent:@"attachment-check.bin"];
        input(fixture.path, 4096, @"ad7facb2586fc6e966c004d7d1d16b024f5805ff7cb47c7a85dabd8b48892ca7");
#endif
        NSError *err = nil;
        VZDiskImageStorageDeviceAttachment *a = [[VZDiskImageStorageDeviceAttachment alloc]
            initWithURL:fixture readOnly:STORAGE_RO cachingMode:VZDiskImageCachingModeUncached
            synchronizationMode:VZDiskImageSynchronizationModeFull error:&err];
        require(a != nil, err.localizedDescription ?: @"disk attachment rejected");
        VZVirtioBlockDeviceConfiguration *disk = [[VZVirtioBlockDeviceConfiguration alloc] initWithAttachment:a];
        disk.blockDeviceIdentifier = @"raxc-g0-sample-v1";
        VZLinuxBootLoader *boot = [[VZLinuxBootLoader alloc] initWithKernelURL:kernel];
        boot.initialRamdiskURL = initrd;
        boot.commandLine = @"rdinit=/init panic=0 quiet";
        NSPipe *pipe = [NSPipe pipe];
        VZVirtioConsolePortConfiguration *port = [[VZVirtioConsolePortConfiguration alloc] init];
        port.name = @"org.radishaxiom.ax-b01.g0.storage";
        port.isConsole = NO;
        port.attachment = [[VZFileHandleSerialPortAttachment alloc] initWithFileHandleForReading:nil
                                                                           fileHandleForWriting:pipe.fileHandleForWriting];
        VZVirtioConsoleDeviceConfiguration *console = [[VZVirtioConsoleDeviceConfiguration alloc] init];
        console.ports.maximumPortCount = 1;
        console.ports[0] = port;
        VZVirtualMachineConfiguration *config = [VZVirtualMachineConfiguration new];
        NSString *machineID = @"YnBsaXN0MDDRAQJUVVVJRE8QEIAxIHCCC0o4iGr5IRvgwnIICxAAAAAAAAABAQAAAAAAAAADAAAAAAAAAAAAAAAAAAAAIw==";
        NSData *machineBytes = [[NSData alloc] initWithBase64EncodedString:machineID options:0];
        VZGenericPlatformConfiguration *platform = [[VZGenericPlatformConfiguration alloc] init];
        platform.machineIdentifier = [[VZGenericMachineIdentifier alloc] initWithDataRepresentation:machineBytes];
        require(platform.machineIdentifier != nil, @"invalid machine identifier");
        platform.nestedVirtualizationEnabled = NO;
        config.platform = platform;
        config.bootLoader = boot;
        config.CPUCount = 1;
        config.memorySize = 512ULL << 20;
        config.storageDevices = @[disk];
        config.consoleDevices = @[console];
        VZFileHandleSerialPortAttachment *serial = (VZFileHandleSerialPortAttachment *)console.ports[0].attachment;
        require(config.storageDevices.count == 1 && config.storageDevices[0] == disk && disk.attachment == a &&
                a.isReadOnly == STORAGE_RO && [a.URL isEqual:fixture] &&
                a.cachingMode == VZDiskImageCachingModeUncached && a.synchronizationMode == VZDiskImageSynchronizationModeFull &&
                [disk.blockDeviceIdentifier isEqualToString:@"raxc-g0-sample-v1"] &&
                config.consoleDevices.count == 1 && config.consoleDevices[0] == console && console.ports.maximumPortCount == 1 &&
                !port.isConsole && [port.name isEqualToString:@"org.radishaxiom.ax-b01.g0.storage"] &&
                !serial.fileHandleForReading && serial.fileHandleForWriting == pipe.fileHandleForWriting &&
                config.platform == platform && [platform.machineIdentifier.dataRepresentation isEqual:machineBytes] &&
                !platform.isNestedVirtualizationEnabled && config.CPUCount == 1 && config.memorySize == (512ULL << 20) && config.bootLoader == boot &&
                [boot.kernelURL isEqual:kernel] && [boot.initialRamdiskURL isEqual:initrd] &&
                [boot.commandLine isEqualToString:@"rdinit=/init panic=0 quiet"], @"device graph readback mismatch");
        for (NSArray *devices in @[config.networkDevices, config.directorySharingDevices, config.socketDevices,
             config.serialPorts, config.entropyDevices, config.memoryBalloonDevices, config.audioDevices,
             config.graphicsDevices, config.keyboards, config.pointingDevices, config.usbControllers, config.customVirtioDevices])
            require(devices.count == 0, @"unexpected auxiliary device");
        BOOL valid = [config validateWithError:&err];
#ifndef STORAGE_EXECUTION
        printf("role=%s data_disks=1 read_only=%d mac_to_guest=0 fixture_bytes=4096 validated=%d\n",
               STORAGE_ROLE, STORAGE_RO, (int)valid);
#endif
        require(valid, [NSString stringWithFormat:@"%@ (%ld) %@", err.domain, (long)err.code, err.localizedDescription]);
#ifdef STORAGE_EXECUTION
        return runStorageVM(pipe, ^VZVirtualMachine *{
            return [[VZVirtualMachine alloc] initWithConfiguration:config queue:dispatch_get_main_queue()];
        });
#endif
    }
    return 0;
}

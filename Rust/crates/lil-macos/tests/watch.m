// Exercise native filesystem events in a private directory, without a window.
#import "../native/watch.h"
#include <assert.h>
#include <fcntl.h>
#include <unistd.h>

static void waitForEvents(double seconds) {
    [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:seconds]];
}

static void writeFile(NSString *path) {
    int fd = open(path.fileSystemRepresentation, O_WRONLY | O_CREAT | O_TRUNC, 0600);
    assert(fd >= 0 && write(fd, "test", 4) == 4 && close(fd) == 0);
}

int main(void) {
    @autoreleasepool {
        NSString *dir = [NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
        NSFileManager *files = NSFileManager.defaultManager;
        assert([files createDirectoryAtPath:dir withIntermediateDirectories:NO attributes:nil error:nil]);
        NSString *path = [dir stringByAppendingPathComponent:@"filter.rs"];
        NSString *other = [dir stringByAppendingPathComponent:@"unrelated"];
        __block unsigned changes = 0;
        LilFileWatch *watch = [[LilFileWatch alloc] initWithPath:path.fileSystemRepresentation onChange:^{
            assert(NSThread.isMainThread);
            changes++;
        }];
        assert(watch);
        writeFile(other);
        waitForEvents(0.2);
        assert(changes == 0);
        writeFile(path);
        waitForEvents(0.2);
        assert(changes == 1);

        for (int i = 0; i < 5; i++) {
            writeFile(path);
            waitForEvents(0.03);
            assert(changes == 1);
        }
        waitForEvents(0.2);
        assert(changes == 2);
        assert(rename(other.fileSystemRepresentation, path.fileSystemRepresentation) == 0);
        waitForEvents(0.2);
        assert(changes == 3);
        writeFile(path);
        waitForEvents(0.2);
        assert(changes == 4);

        assert(unlink(path.fileSystemRepresentation) == 0);
        waitForEvents(0.2);
        assert(changes == 5);
        writeFile(path);
        waitForEvents(0.2);
        assert(changes == 6);
        writeFile(other);
        waitForEvents(0.35);
        assert(changes == 6);

        writeFile(path);
        waitForEvents(0.02);
        [watch invalidate];
        writeFile(path);
        waitForEvents(0.2);
        assert(changes == 6);
        assert([files removeItemAtPath:dir error:nil]);
    }
}

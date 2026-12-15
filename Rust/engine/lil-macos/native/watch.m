#import "watch.h"
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

static dispatch_source_t observe(NSString *path, BOOL directory, dispatch_block_t changed) {
    int fd = open(path.fileSystemRepresentation, O_EVTONLY | O_CLOEXEC | (directory ? O_DIRECTORY : 0));
    if (fd < 0) return nil;
    unsigned long mask = DISPATCH_VNODE_WRITE | DISPATCH_VNODE_DELETE |
                         DISPATCH_VNODE_RENAME | DISPATCH_VNODE_REVOKE;
    if (!directory) mask |= DISPATCH_VNODE_EXTEND;
    dispatch_source_t source = dispatch_source_create(DISPATCH_SOURCE_TYPE_VNODE,
        fd, mask, dispatch_get_main_queue());
    if (!source) {
        close(fd);
        return nil;
    }
    dispatch_source_set_event_handler(source, changed);
    // libdispatch still owns the descriptor until cancellation finishes.
    dispatch_source_set_cancel_handler(source, ^{ close(fd); });
    dispatch_activate(source);
    return source;
}

@implementation LilFileWatch {
    NSString *_path;
    dispatch_source_t _directory, _file, _timer;
}

- (instancetype)initWithPath:(const char *)path onChange:(dispatch_block_t)changed {
    self = [super init];
    if (!self || !path || !*path) return nil;
    _path = [NSFileManager.defaultManager stringWithFileSystemRepresentation:path length:strlen(path)];
    NSString *parent = _path.stringByDeletingLastPathComponent;
    __weak LilFileWatch *owner = self;
    _directory = observe(parent.length ? parent : @".", YES, ^{ [owner change:NO]; });
    if (!_directory) return nil;
    struct stat info;
    if (stat(path, &info) == 0) {
        if (!S_ISREG(info.st_mode)) return nil;
        _file = [self observeFile];
        if (!_file) return nil;
    } else if (errno != ENOENT) return nil;

    _timer = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    if (!_timer) return nil;
    dispatch_source_set_event_handler(_timer, changed);
    dispatch_activate(_timer);
    return self;
}

- (dispatch_source_t)observeFile {
    __weak LilFileWatch *owner = self;
    return observe(_path, NO, ^{ [owner change:YES]; });
}

- (void)change:(BOOL)fileEvent {
    // A file descriptor follows the inode. An atomic save gives this path
    // a new one. Ignore directory activity while the same file is in place.
    struct stat current, watched;
    BOOL present = stat(_path.fileSystemRepresentation, &current) == 0 && S_ISREG(current.st_mode);
    BOOL same = present && _file && fstat((int)dispatch_source_get_handle(_file), &watched) == 0 &&
                current.st_dev == watched.st_dev && current.st_ino == watched.st_ino;
    if (!same && (_file || present)) {
        if (_file) dispatch_source_cancel(_file);
        _file = present ? [self observeFile] : nil;
    } else if (!fileEvent) return;

    dispatch_source_set_timer(_timer, dispatch_time(DISPATCH_TIME_NOW, 100 * NSEC_PER_MSEC),
                              DISPATCH_TIME_FOREVER, 5 * NSEC_PER_MSEC);
}

- (void)invalidate {
    if (_file) dispatch_source_cancel(_file);
    if (_directory) dispatch_source_cancel(_directory);
    if (_timer) dispatch_source_cancel(_timer);
    _file = _directory = _timer = nil;
}

- (void)dealloc { [self invalidate]; }
@end

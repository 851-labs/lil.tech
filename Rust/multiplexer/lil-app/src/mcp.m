// Newline-framed MCP over stdio. Foundation owns all JSON parsing and encoding.
// No workspace state lives here. Only a validated tool can reach the CLI client.
#import <Foundation/Foundation.h>

typedef const char *(*Request)(void *client, const char *command);
typedef struct {
    void *client;
    Request request;
    enum { Fresh, AwaitingInitialized, Ready } phase;
} Bridge;

static BOOL object(id value) { return [value isKindOfClass:NSDictionary.class]; }
static BOOL string(id value) { return [value isKindOfClass:NSString.class]; }
static BOOL integer(id value) {
    return [value isKindOfClass:NSNumber.class] &&
        CFGetTypeID((__bridge CFTypeRef)value) != CFBooleanGetTypeID() &&
        !CFNumberIsFloatType((__bridge CFNumberRef)value);
}

// These strings are borrowed from the Rust operation catalog during setup.
// The argument is empty, "id", or a space-separated list of directions.
typedef struct {
    const char *verb, *description, *argument;
    bool readOnly, destructive;
} Tool;

static NSArray *tools(const Tool *entries, size_t count) {
    NSMutableArray *result = [NSMutableArray arrayWithCapacity:count];
    for (size_t i = 0; i < count; i++) {
        Tool entry = entries[i];
        NSString *name = [@(entry.verb) stringByReplacingOccurrencesOfString:@" " withString:@"_"];
        NSString *argument = @(entry.argument);
        NSDictionary *fields = @{};
        if ([argument isEqual:@"id"]) {
            fields = @{@"id": @{@"type": @"integer", @"minimum": @1, @"maximum": @(UINT32_MAX)}};
        } else if (argument.length) {
            NSArray *choices = [argument componentsSeparatedByString:@" "];
            fields = @{@"direction": @{@"type": @"string", @"enum": choices}};
        }
        [result addObject:@{
            @"name": name, @"description": @(entry.description),
            @"inputSchema": @{@"type": @"object", @"properties": fields,
                              @"required": fields.allKeys, @"additionalProperties": @NO},
            @"annotations": @{@"readOnlyHint": @(entry.readOnly),
                              @"destructiveHint": @(entry.destructive), @"openWorldHint": @NO}
        }];
    }
    return result;
}

// The same fields drive discovery and validation. Never forward a caller's raw command.
static NSString *command(NSDictionary *tool, NSDictionary *args) {
    NSDictionary *fields = tool[@"inputSchema"][@"properties"];
    if (args.count != fields.count) return nil;
    NSString *verb = [tool[@"name"] stringByReplacingOccurrencesOfString:@"_" withString:@" "];
    if (!fields.count) return verb;
    if (fields[@"id"]) {
        NSNumber *identifier = args[@"id"];
        if (!integer(identifier) || [identifier compare:@1] == NSOrderedAscending ||
            [identifier compare:fields[@"id"][@"maximum"]] == NSOrderedDescending) return nil;
        return [verb stringByAppendingFormat:@" %u", identifier.unsignedIntValue];
    }
    NSString *side = args[@"direction"];
    if (!string(side) || ![fields[@"direction"][@"enum"] containsObject:side]) return nil;
    return [verb stringByAppendingFormat:@" %@", side];
}

static NSDictionary *toolError(NSString *text) {
    return @{@"isError": @YES, @"content": @[@{@"type": @"text", @"text": text}]};
}

static NSDictionary *workspaceReply(NSData *data) {
    if (!data.length || memchr(data.bytes, 0, data.length)) return nil;
    NSDictionary *body = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    if (!object(body) || ![body[@"ok"] isKindOfClass:NSNumber.class] ||
        CFGetTypeID((__bridge CFTypeRef)body[@"ok"]) != CFBooleanGetTypeID()) return nil;
    return body;
}

bool lil_workspace_reply_ok(const uint8_t *bytes, size_t length) {
    @autoreleasepool {
        NSDictionary *body = workspaceReply([NSData dataWithBytes:bytes length:length]);
        return [body[@"ok"] boolValue];
    }
}

static NSDictionary *execute(Bridge *bridge, NSString *line) {
    const char *reply = bridge->request(bridge->client, line.UTF8String);
    if (!reply) return toolError(@"Workspace request failed. Check status before retrying a change.");
    NSString *text = [NSString stringWithUTF8String:reply];
    NSDictionary *body = workspaceReply([text dataUsingEncoding:NSUTF8StringEncoding]);
    if (!body) return toolError(@"Invalid reply from the lil workspace.");
    return @{@"isError": [body[@"ok"] boolValue] ? @NO : @YES, @"structuredContent": body,
             @"content": @[@{@"type": @"text", @"text": text}]};
}

static NSDictionary *failure(id rid, NSInteger code, NSString *message, NSDictionary *data) {
    NSMutableDictionary *error = [@{@"code": @(code), @"message": message} mutableCopy];
    if (data) error[@"data"] = data;
    return @{@"jsonrpc": @"2.0", @"id": rid ?: NSNull.null, @"error": error};
}

static BOOL clientInfo(id info) {
    return object(info) && string(info[@"name"]) && string(info[@"version"]);
}

static NSDictionary *dispatchMessage(Bridge *bridge, id message, NSArray *catalog) {
    if (!object(message)) return failure(nil, -32600, @"Invalid request", nil);
    id rid = message[@"id"];
    if (rid && !integer(rid) && !string(rid)) return failure(nil, -32600, @"Invalid request ID", nil);
    if (![message[@"jsonrpc"] isEqual:@"2.0"] || !string(message[@"method"]) ||
        message[@"result"] || message[@"error"])
        return failure(rid, -32600, @"Invalid request", nil);
    NSString *method = message[@"method"];
    NSDictionary *params = message[@"params"] ?: @{};
    if (!rid) {
        // A notification never replies or performs a workspace operation.
        if ([method isEqual:@"notifications/initialized"] && object(params) &&
            bridge->phase == AwaitingInitialized) bridge->phase = Ready;
        return nil;
    }
    if (!object(params) || (params[@"_meta"] && !object(params[@"_meta"])))
        return failure(rid, -32602, @"Expected object parameters", nil);

    // The 2026 protocol is stateless. Earlier clients send a handshake instead.
    NSDictionary *meta = params[@"_meta"];
    NSString *version = meta[@"io.modelcontextprotocol/protocolVersion"];
    NSDictionary *capabilities = meta[@"io.modelcontextprotocol/clientCapabilities"];
    id info = meta[@"io.modelcontextprotocol/clientInfo"];
    BOOL discover = [method isEqual:@"server/discover"];
    BOOL modern = discover || version || capabilities || info;
    NSArray *legacy = @[@"2025-11-25", @"2025-06-18"];
    NSArray *versions = [@[@"2026-07-28"] arrayByAddingObjectsFromArray:legacy];
    NSDictionary *server = @{@"name": @"lil", @"version": @LIL_VERSION};
    NSDictionary *features = @{@"tools": @{}};
    NSDictionary *result = nil;
    if (modern) {
        if (!string(version) || !object(capabilities) || (info && !clientInfo(info)))
            return failure(rid, -32602, @"Invalid or missing MCP request metadata", nil);
        if (![version isEqual:versions.firstObject])
            return failure(rid, -32022, @"Unsupported protocol version",
                           @{@"supported": versions, @"requested": version});
    } else if ([method isEqual:@"initialize"]) {
        if (bridge->phase != Fresh) return failure(rid, -32600, @"Already initialized", nil);
        NSString *requested = params[@"protocolVersion"];
        if (!string(requested) || !object(params[@"capabilities"]) || !clientInfo(params[@"clientInfo"]))
            return failure(rid, -32602, @"Expected protocolVersion, capabilities and clientInfo", nil);
        bridge->phase = AwaitingInitialized;
        NSString *selected = [legacy containsObject:requested] ? requested : legacy.firstObject;
        result = @{@"protocolVersion": selected, @"capabilities": features, @"serverInfo": server};
    } else if ([method isEqual:@"ping"]) {
        result = @{};
    } else if (bridge->phase != Ready) {
        return failure(rid, -32602, @"Initialize first or supply MCP request metadata", nil);
    }

    if (discover) {
        result = @{@"supportedVersions": versions, @"capabilities": features};
    } else if ([method isEqual:@"tools/list"]) {
        if (params[@"cursor"]) return failure(rid, -32602, @"Unknown cursor", nil);
        result = @{@"tools": catalog};
    } else if ([method isEqual:@"tools/call"]) {
        NSDictionary *args = params[@"arguments"] ?: @{};
        for (NSString *key in params) {
            if (![@[@"name", @"arguments", @"_meta"] containsObject:key])
                return failure(rid, -32602, @"Unexpected tools/call parameter", nil);
        }
        if (!string(params[@"name"]) || !object(args))
            return failure(rid, -32602, @"Expected tool name and object arguments", nil);
        for (NSDictionary *tool in catalog) {
            if (![tool[@"name"] isEqual:params[@"name"]]) continue;
            NSString *line = command(tool, args);
            result = line ? execute(bridge, line) : toolError(@"Invalid tool arguments. Check tools/list.");
            break;
        }
        if (!result) return failure(rid, -32602, @"Unknown tool", nil);
    }
    if (!result) return failure(rid, -32601, @"Method not found", nil);
    if (modern) {
        NSMutableDictionary *complete = [result mutableCopy];
        complete[@"resultType"] = @"complete";
        complete[@"_meta"] = @{@"io.modelcontextprotocol/serverInfo": server};
        if (discover || [method isEqual:@"tools/list"]) {
            complete[@"ttlMs"] = @60000;
            complete[@"cacheScope"] = @"private";
        }
        result = complete;
    }
    return @{@"jsonrpc": @"2.0", @"id": rid, @"result": result};
}

#if LIL_MAIL_DEMO
// Only an explicit --mail opts into one read-only probe at startup. The host
// also checks availability on every call, including after a socket replacement.
static BOOL hasMail(Bridge *bridge) {
    NSDictionary *probe = execute(bridge, @"mail status");
    NSNumber *revision = probe[@"structuredContent"][@"revision"];
    return ![probe[@"isError"] boolValue] && integer(revision) && [revision compare:@0] != NSOrderedAscending;
}

#endif

int lil_mcp_serve(void *client, Request request, const Tool *entries, size_t count, size_t mailCount) {
    @autoreleasepool {
        Bridge bridge = {client, request, Fresh};
        // Only locally defined operations can enter the catalog.
#if LIL_MAIL_DEMO
        if (mailCount && hasMail(&bridge)) count += mailCount;
#else
        (void)mailCount;
#endif
        NSArray *catalog = tools(entries, count);
        unsigned char bytes[64 * 1024];
        for (;;) @autoreleasepool {
            // Drain the entire frame on overflow. A suffix must never become a new command.
            size_t used = 0;
            BOOL overflow = NO;
            int c;
            while ((c = getchar()) != '\n' && c != EOF) {
                if (used < sizeof bytes) bytes[used++] = (unsigned char)c;
                else overflow = YES;
            }
            if (c == EOF) return ferror(stdin) ? (errno ?: EIO) : 0;
            // NSJSONSerialization also accepts UTF-16/32. MCP permits UTF-8 only.
            id message = nil;
            if (!overflow && used && !memchr(bytes, 0, used)) {
                NSData *data = [NSData dataWithBytesNoCopy:bytes length:used freeWhenDone:NO];
                message = [NSJSONSerialization JSONObjectWithData:data
                    options:NSJSONReadingFragmentsAllowed error:nil];
            }
            NSDictionary *response = message ? dispatchMessage(&bridge, message, catalog)
                : failure(nil, -32700, overflow ? @"MCP message exceeds 64 KiB" : @"Parse error", nil);
            if (!response) continue;
            NSData *json = [NSJSONSerialization dataWithJSONObject:response options:0 error:nil];
            if (!json || fwrite(json.bytes, 1, json.length, stdout) != json.length ||
                putchar('\n') == EOF || fflush(stdout)) return errno ?: EIO;
        }
    }
}

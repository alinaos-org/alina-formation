// Test-only observer for fixed patterns in check_stream_load.py.
// Only accept the private display socket inherited from the fixture. Never
// open a session display. Return numerical counts only, never frame contents.
#define _GNU_SOURCE
#include "sample.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

typedef struct zwlr_screencopy_frame_v1 Frame;

static struct wl_output *output;
static struct zwlr_screencopy_manager_v1 *manager;
static struct wl_shm *shm;
static struct wl_buffer *buffer;
static uint8_t *pixels;
static uint32_t pitch, encoding;
static int pointer, interactive, done;

static void geometry(void *data, struct wl_output *o, int32_t x, int32_t y,
                     int32_t w, int32_t h, int32_t subpixel, const char *make,
                     const char *model, int32_t transform) {}
static void mode(void *data, struct wl_output *o, uint32_t flags, int32_t w,
                 int32_t h, int32_t hz) {}
static void scale(void *data, struct wl_output *o, int32_t s) {}
static void name(void *data, struct wl_output *o, const char *s) {
    if (strcmp(s, "HEADLESS-1") == 0) output = o;
}
static void description(void *data, struct wl_output *o, const char *s) {}
static void completed(void *data, struct wl_output *o) {}
static const struct wl_output_listener screen = {
    geometry, mode, completed, scale, name, description
};

static void global(void *data, struct wl_registry *r, uint32_t id,
                   const char *n, uint32_t version) {
    if (!strcmp(n, "wl_output") && version >= 4) {
        struct wl_output *o = wl_registry_bind(r, id, &wl_output_interface, 4);
        wl_output_add_listener(o, &screen, NULL);
    } else if (!strcmp(n, "wl_shm")) {
        shm = wl_registry_bind(r, id, &wl_shm_interface, 1);
    } else if (!strcmp(n, "zwlr_screencopy_manager_v1")) {
        manager = wl_registry_bind(r, id, &zwlr_screencopy_manager_v1_interface, 1);
    }
}
static void removed(void *data, struct wl_registry *r, uint32_t id) {}

static void prepare(void *data, Frame *f, uint32_t format, uint32_t w,
                    uint32_t h, uint32_t stride) {
    if (w != (pointer ? 104 : interactive ? 1260 : 1172)
        || h != (pointer ? 58 : interactive ? 984 : 744)
        || stride < w * 4 || stride > w * 4 + 256) exit(4);
    if (format != WL_SHM_FORMAT_ARGB8888 && format != WL_SHM_FORMAT_XRGB8888
        && format != WL_SHM_FORMAT_ABGR8888 && format != WL_SHM_FORMAT_XBGR8888) exit(5);
    if (!buffer) {
        encoding = format;
        pitch = stride;
        size_t bytes = stride * h;
        int fd = memfd_create("formation-paint-test", MFD_CLOEXEC);
        if (fd < 0 || ftruncate(fd, bytes)) exit(6);
        pixels = mmap(NULL, bytes, PROT_READ, MAP_SHARED, fd, 0);
        if (pixels == MAP_FAILED) exit(7);
        struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, bytes);
        buffer = wl_shm_pool_create_buffer(pool, 0, w, h, stride, format);
        wl_shm_pool_destroy(pool);
        close(fd);
    }
    if (stride != pitch || format != encoding) exit(8);
    zwlr_screencopy_frame_v1_copy(f, buffer);
}

static void flags(void *data, Frame *f, uint32_t value) {
    if (value) exit(9);
}

// Check a patch in the center of each white marker. Bit k corresponds to
// line k. The foreground glyph spacing is 22.5 logical pixels at 2x scale.
static unsigned markers(int x) {
    unsigned bits = 0;
    int offset = interactive ? 240 : 0;
    for (int i = 0; i < 16; ++i) {
        int white = 0;
        for (int y = 19 + i * 45; y < 35 + i * 45; ++y) {
            for (int j = x; j < x + 8; ++j) {
                const uint8_t *p = pixels + (y + offset) * pitch + 4 * j;
                white += p[0] >= 185 && p[1] >= 185 && p[2] >= 185;
            }
        }
        if (white > 110) bits |= 1u << i;
    }
    return bits;
}

// The private output is at scale 2. The divider is six physical pixels
// wide. During a single drag it can be displaced by at most 51 logical px.
static int displacement(void) {
    for (int dx = -4; dx <= 106; ++dx) {
        int hits = 0;
        for (int y = 28; y < 61; ++y) {
            const uint8_t *p = pixels + y * pitch + 4 * (1088 + dx);
            if (p[1] == 0x67 && ((p[0] == 0x59 && p[2] == 0x75) ||
                                (p[0] == 0x75 && p[2] == 0x59))) hits++;
        }
        if (hits >= 30) return (dx + 3) / 2;
    }
    return -100;
}

static int highlighted(void) {
    int hits = 0;
    for (int y = 204; y < 234; ++y) {
        for (int x = 6; x < 154; ++x) {
            const uint8_t *p = pixels + y * pitch + 4 * x;
            if (p[1] == 0x5a && ((p[0] == 0x31 && p[2] == 0x63) ||
                                (p[0] == 0x63 && p[2] == 0x31))) hits++;
        }
    }
    return hits > 500;
}

static void ready(void *data, Frame *f, uint32_t hi, uint32_t lo, uint32_t ns) {
    if (pointer) {
        int count = 0;
        for (int y = 0; y < 58; ++y) {
            for (int x = 0; x < 104; ++x) {
                const uint8_t *p = pixels + y * pitch + 4 * x;
                if (p[1] == 0x3c && ((p[0] == 0x30 && p[2] == 0x42) ||
                                     (p[0] == 0x42 && p[2] == 0x30))) count++;
            }
        }
        printf("%d\n", count > 1000);
    } else if (interactive) {
        int dx = displacement();
        unsigned right = dx < 0 || dx > 53 ? 0 : markers(1144 + 2 * dx);
        printf("%u %u %d %d\n", markers(8), right, dx, highlighted());
    } else {
        printf("%u %u\n", markers(8), markers(1144));
    }
    fflush(stdout);
    done = 1;
}
static void failed(void *data, Frame *f) { exit(10); }

int main(int argc, char **argv) {
    if (argc != 3 || (strcmp(argv[1], "stream") && strcmp(argv[1], "pointer")
                   && strcmp(argv[1], "interactive"))) return 1;
    pointer = !strcmp(argv[1], "pointer");
    interactive = !strcmp(argv[1], "interactive");
    int fd = atoi(argv[2]);
    if (fd < 3) return 1;
    struct wl_display *display = wl_display_connect_to_fd(fd);
    if (!display) return 2;
    struct wl_registry *r = wl_display_get_registry(display);
    const struct wl_registry_listener registry = {global, removed};
    wl_registry_add_listener(r, &registry, NULL);
    if (wl_display_roundtrip(display) < 0 || wl_display_roundtrip(display) < 0 ||
        !manager || !output || !shm) return 3;
    const struct zwlr_screencopy_frame_v1_listener listener = {
        .buffer = prepare, .flags = flags, .ready = ready, .failed = failed
    };
    // One byte requests one measurement. Regions are in logical pixels.
    while (getchar() == '?') {
        done = 0;
        Frame *f = zwlr_screencopy_manager_v1_capture_output_region(
            manager, 0, output, pointer ? 1842 : 532, pointer ? 1032 : interactive ? 213 : 333,
            pointer ? 52 : interactive ? 630 : 586, pointer ? 29 : interactive ? 492 : 372);
        zwlr_screencopy_frame_v1_add_listener(f, &listener, NULL);
        while (!done) if (wl_display_dispatch(display) < 0) return 11;
        zwlr_screencopy_frame_v1_destroy(f);
    }
    wl_display_disconnect(display);
    return 0;
}

// Give an isolated headless Sway seat a pointer capability for swaymsg clicks.
#include "pointer.h"
#include <stdlib.h>
#include <string.h>
#include <linux/input-event-codes.h>
#include <time.h>
#include <unistd.h>

static struct zwlr_virtual_pointer_manager_v1 *manager;

static void global(void *data, struct wl_registry *registry, uint32_t id,
                   const char *name, uint32_t version) {
    if (!strcmp(name, "zwlr_virtual_pointer_manager_v1"))
        manager = wl_registry_bind(registry, id,
                                   &zwlr_virtual_pointer_manager_v1_interface, 1);
}

static void removed(void *data, struct wl_registry *registry, uint32_t id) {}

static uint32_t now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint32_t)(t.tv_sec * 1000 + t.tv_nsec / 1000000);
}

int main(int argc, char **argv) {
    struct wl_display *display = wl_display_connect(NULL);
    if (!display) return 1;
    struct wl_registry *registry = wl_display_get_registry(display);
    struct wl_registry_listener listener = {global, removed};
    wl_registry_add_listener(registry, &listener, NULL);
    wl_display_roundtrip(display);
    if (!manager) return 1;
    struct zwlr_virtual_pointer_v1 *pointer =
        zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager, NULL);
    // Sway cursor warps suppress motion until button release. Send real drag
    // events on the 1440 x 960 test output to exercise native selection.
    int resize = argc == 2 && !strcmp(argv[1], "resize");
    int local = argc == 2 && !strcmp(argv[1], "local-resize");
    int select = argc == 2 && !strcmp(argv[1], "local-select");
    int wide = argc == 2 && !strcmp(argv[1], "dual-resize");
    int mark = argc == 2 && !strcmp(argv[1], "dual-select");
    if (resize || local || select || wide || mark || (argc == 2 && !strcmp(argv[1], "drag"))) {
        int from = wide ? 1076 : mark ? 533 : local ? 836 : select ? 293 : resize ? 541 : 298;
        int to = from + ((local || wide || resize) ? 51 : (select || mark) ? 85 : 170);
        int y = (local || wide) ? 240 : (select || mark) ? 324 : 377;
        int dual = wide || mark;
        for (int x = from; x <= to; x += 17) {
            zwlr_virtual_pointer_v1_motion_absolute(pointer, now(), x, y,
                                                    dual ? 3840 : 1440, dual ? 1080 : 960);
            zwlr_virtual_pointer_v1_frame(pointer);
            if (x == from || x == to) {
                zwlr_virtual_pointer_v1_button(pointer, now(), BTN_LEFT, x == from);
                zwlr_virtual_pointer_v1_frame(pointer);
            }
            if (wl_display_roundtrip(display) < 0) return 1;
            usleep(30000);
        }
        wl_display_disconnect(display);
        return 0;
    }
    // "path WIDTH HEIGHT X0 Y0 X1 Y1" drags between two points of that output.
    if (argc == 8 && !strcmp(argv[1], "path")) {
        int at[6];
        for (int i = 0; i < 6; i++) at[i] = atoi(argv[i + 2]);
        for (int i = 0; i <= 10; i++) {
            zwlr_virtual_pointer_v1_motion_absolute(pointer, now(),
                                                    at[2] + (at[4] - at[2]) * i / 10,
                                                    at[3] + (at[5] - at[3]) * i / 10, at[0], at[1]);
            zwlr_virtual_pointer_v1_frame(pointer);
            if (i == 0 || i == 10) {
                zwlr_virtual_pointer_v1_button(pointer, now(), BTN_LEFT, i == 0);
                zwlr_virtual_pointer_v1_frame(pointer);
            }
            if (wl_display_roundtrip(display) < 0) return 1;
            usleep(30000);
        }
        wl_display_disconnect(display);
        return 0;
    }
    while (wl_display_dispatch(display) >= 0) {}
    wl_display_disconnect(display);
    return 0;
}

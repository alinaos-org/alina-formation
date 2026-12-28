/* Faults for the offline checks, loaded into the worker with LD_PRELOAD.
 * It is never part of a package. Only the worker itself is changed. Its
 * supervisor, Git and clients start with an empty environment.
 *
 * FAULT_CLOCK  a file with seconds to add to the time of day
 * FAULT_SYNCS  a file that grows by one byte for each durable write
 * FAULT_KILL   end the worker, as a power cut would, after that many of them
 * FAULT_SCOPE  while this file has bytes, starting a sandbox takes one and fails
 * FAULT_FULL   while this file exists, no regular file can be written
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <spawn.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#define REAL(name) ((typeof(&name))dlsym(RTLD_NEXT, #name))

static long shift(void) {
    const char *path = getenv("FAULT_CLOCK");
    char text[32] = {0};
    if (!path) return 0;
    int file = open(path, O_RDONLY | O_CLOEXEC);
    if (file < 0) return 0;
    ssize_t got = REAL(read)(file, text, sizeof text - 1);
    close(file);
    return got > 0 ? atol(text) : 0;
}

int clock_gettime(clockid_t id, struct timespec *at) {
    int done = REAL(clock_gettime)(id, at);
    if (!done && id == CLOCK_REALTIME) at->tv_sec += shift();
    return done;
}

int gettimeofday(struct timeval *restrict at, void *restrict zone) {
    int done = REAL(gettimeofday)(at, zone);
    if (!done) at->tv_sec += shift();
    return done;
}

time_t time(time_t *at) {
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    if (at) *at = now.tv_sec;
    return now.tv_sec;
}

static int synced(int done) {
    const char *path = getenv("FAULT_SYNCS"), *last = getenv("FAULT_KILL");
    if (!path) return done;
    int saved = errno, file = open(path, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600);
    struct stat count = {0};
    if (file >= 0) {
        if (REAL(write)(file, ".", 1) == 1) fstat(file, &count);
        close(file);
    }
    if (last && count.st_size == atol(last)) kill(getpid(), SIGKILL);
    errno = saved;
    return done;
}

int fsync(int file) { return synced(REAL(fsync)(file)); }
int fdatasync(int file) { return synced(REAL(fdatasync)(file)); }

/* The service manager does not answer while it starts itself again. */
static const char *scope(const char *program) {
    const char *path = getenv("FAULT_SCOPE"), *name = strrchr(program, '/');
    struct stat left;
    if (!path || !name || strcmp(name, "/systemd-run") || stat(path, &left) || !left.st_size) return program;
    return truncate(path, left.st_size - 1) ? program : "/proc/self/exe";
}

int posix_spawnp(pid_t *restrict pid, const char *restrict program, const posix_spawn_file_actions_t *files,
                 const posix_spawnattr_t *restrict how, char *const words[restrict], char *const env[restrict]) {
    return REAL(posix_spawnp)(pid, scope(program), files, how, words, env);
}

static int full(int file) {
    const char *path = getenv("FAULT_FULL");
    struct stat what;
    if (!path || access(path, F_OK) || fstat(file, &what) || !S_ISREG(what.st_mode)) return 0;
    errno = ENOSPC;
    return 1;
}

ssize_t write(int file, const void *from, size_t size) {
    return full(file) ? -1 : REAL(write)(file, from, size);
}
ssize_t pwrite(int file, const void *from, size_t size, off_t at) {
    return full(file) ? -1 : REAL(pwrite)(file, from, size, at);
}
ssize_t pwrite64(int file, const void *from, size_t size, off64_t at) {
    return full(file) ? -1 : REAL(pwrite64)(file, from, size, at);
}

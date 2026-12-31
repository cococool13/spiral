/* Reads Wikimedia's published `image` table on stdin and prints every picture that is sharp on a 4K
   screen and lies flat: name, width, height, uploader, day, split by tabs.

   cc -O3 filelist.c -o filelist; curl DUMP | gzip -dc | ./filelist */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { FIELDS = 13, KEEP = 4096 };
static char field[FIELDS][KEEP];
static unsigned char in[1 << 22];
static size_t have, at;
static int next(void) { if (at == have) { have = fread(in, 1, sizeof in, stdin); at = 0; if (!have) return EOF; } return in[at++]; }
/* Between rows the dump breaks lines. */
static int mark(void) { int c; while ((c = next()) == '\n' || c == ' '); return c; }

int main(void) {
    unsigned long long seen = 0, kept = 0; int c;
    for (;;) {
        /* A row starts after "VALUES" or ",". */
        const char *want = "VALUES"; size_t k = 0;
        while ((c = next()) != EOF) { if (c == want[k]) { if (!want[++k]) break; } else k = c == 'V'; }
        if (c == EOF) break;
        while ((c = mark()) == '(') {
            int n = 0; size_t len = 0;
            for (;;) {
                c = next(); if (c == EOF) goto end;
                if (c == '\'') {
                    while ((c = next()) != '\'') {
                        if (c == EOF) goto end;
                        if (c == '\\') { c = next(); }
                        if (len < KEEP - 1) field[n][len++] = (char)c;
                    }
                } else if (c == ',' || c == ')') {
                    field[n][len] = 0; len = 0; if (n < FIELDS - 1) n++;
                    if (c == ')') break;
                } else if (len < KEEP - 1) field[n][len++] = (char)c;
            }
            seen++;
            long w = atol(field[2]), h = atol(field[3]);
            if (w >= 3840 && h >= 2160 && w >= h && !strcmp(field[6], "BITMAP") && (!strcmp(field[8], "jpeg") || !strcmp(field[8], "png") || !strcmp(field[8], "webp"))) {
                kept++; printf("%s\t%ld\t%ld\t%s\t%.8s\n", field[0], w, h, field[10], field[11]);
            }
            if ((c = mark()) != ',') break;
        }
    }
end:
    fprintf(stderr, "%llu files, %llu kept\n", seen, kept); return 0;
}

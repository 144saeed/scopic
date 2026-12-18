#include <stdio.h>
struct vec { double x, y; };
typedef struct vec vec_t;
enum color { RED, GREEN };
static int helper(int a);
static int helper(int a) { return a + 1; }
double norm(const struct vec *v) {
    return v->x * v->x;
}
#define SQUARE(x) ((x)*(x))

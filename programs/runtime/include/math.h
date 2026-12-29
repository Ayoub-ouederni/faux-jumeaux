#pragma once
/* What can be done without tables. There is no sin, exp or sqrt here. */
#define NAN __builtin_nanf("")
#define INFINITY __builtin_inff()
#define HUGE_VAL __builtin_inf()
#define isnan(x) __builtin_isnan(x)
#define isinf(x) __builtin_isinf(x)
#define isfinite(x) __builtin_isfinite(x)
#define signbit(x) __builtin_signbit(x)
#define fabs(x) __builtin_fabs(x)
#define copysign(x, y) __builtin_copysign(x, y)
typedef double double_t;
double frexp(double, int *);
double scalbn(double, int);
double ldexp(double, int);
double fmod(double, double);

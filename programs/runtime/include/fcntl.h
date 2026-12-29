#pragma once
#define O_RDONLY 0
#define O_WRONLY 1
#define O_CREAT 64
#define O_EXCL 128
#define O_TRUNC 512
int open(const char *, int, ...);

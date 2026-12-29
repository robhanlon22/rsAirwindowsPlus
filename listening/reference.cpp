// Offline test host. Compile each original in a separate translation unit
// with the suite's SDK shim. Never include a patched reference here.
#include "reference.hpp"
#include <bit>
#include <iostream>
#ifdef STONEFIRE
#include "Stonefire/Stonefire.cpp"
#include "Stonefire/StonefireProc.cpp"
using Plugin = Stonefire;
#else
#include "Kalman/Kalman.cpp"
#include "Kalman/KalmanProc.cpp"
using Plugin = Kalman;
#endif

int main(int argc, char **argv) {
    static_assert(sizeof(double) == 8 && std::endian::native == std::endian::little);
    if (argc != kNumParameters + 1) return 2;
    Plugin plugin(nullptr);
    plugin.sampleRate = 48000;
    for (int i = 0; i < kNumParameters; ++i) {
        const float v = std::stof(argv[i + 1]);
        if (!(v >= 0 && v <= 1)) return 2;
        plugin.setParameter(i, v);
    }
    constexpr int block = 256;
    double stereo[block * 2], left[block], right[block];
    double *channels[] = {left, right};
    while (std::cin.read(reinterpret_cast<char *>(stereo), sizeof(stereo)) || std::cin.gcount()) {
        if (std::cin.gcount() % (2 * sizeof(double))) return 3;
        const int frames = int(std::cin.gcount() / (2 * sizeof(double)));
        for (int i = 0; i < frames; ++i) {
            left[i] = stereo[i * 2];
            right[i] = stereo[i * 2 + 1];
        }
        plugin.processDoubleReplacing(channels, channels, frames);
        for (int i = 0; i < frames; ++i) {
            stereo[i * 2] = left[i];
            stereo[i * 2 + 1] = right[i];
        }
        std::cout.write(reinterpret_cast<char *>(stereo), frames * 2 * sizeof(double));
    }
    return std::cin.eof() && std::cout.good() ? 0 : 4;
}

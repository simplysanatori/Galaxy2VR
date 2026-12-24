#pragma once
// VR: when each game frame was due, for the in-between frames. A frame is first shown on some
// refresh after it was due, not always after the same wait: at 90 Hz none or half a refresh in turn.
// Measured from the refresh that shows it, Mario's steps at 90 Hz came out as 1, 0, 1 of a game
// frame instead of two thirds each. 60 game frames a second come evenly, so this counts on from
// the last one and lets the refreshes correct it.
namespace vr {
struct FrameClock {
    double due = 0.0, period = 1.0 / 60.0;
    double least = 1.0;
    int count = 0;

    void start(double now) {
        due = now;
        period = 1.0 / 60.0;
        least = 1.0;
        count = 0;
    }
    // The next game frame, first shown at `now`, `since` after the last one was; refreshes are `refresh` apart.
    void next(double now, double since, double refresh) {
        since = since < 1.0 / 144.0 ? 1.0 / 144.0 : since > 0.05 ? 0.05 : since;
        period += (since - period) * 0.01;
        due += period;
        if (due > now) due = now;
        if (due < now - refresh) due = now - refresh;
        // None of the last thirty was shown at once: the game's clock has moved, so follow it.
        double wait = now - due;
        if (wait < least) least = wait;
        if (++count == 30) {
            if (least > 0.001) due += least;
            least = 1.0;
            count = 0;
        }
    }
    // How far the time `now` is past the frame, in game frames.
    double phase(double now) const { return (now - due) / period; }
};
}  // namespace vr

# Changelog

## 0.3.1

- The lattice points of the minor second (16/15) and major sixth (5/3) are now those ratios; the major sixth score changes with it.
- A dashboard client that falls behind misses messages instead of being disconnected.

## 0.3.0

- Serial data is read as a stream: lines and messages split between reads are put back together.
- Only MIDI note-on with velocity above 0 is a note; UTF-8 text is not.
- An interval scores the same in either order, and an octave scores as unison.
- NaN, infinite and non-positive frequencies are ignored instead of hanging the reader.
- Client input is answered with a "read-only" error; stricter origin checks and message size limits.
- The dashboard heatmap is now sent to the page.

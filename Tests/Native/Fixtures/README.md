# Native trailer fixture

`trailer.mp4` is a generated H.264 baseline test pattern (160 × 90, 12 fps,
120 seconds, no audio). It contains no external media and needs no network.
The tvOS UI harness copies it only into its disposable app bundle.
Ordinary catalogue and detail scenarios have no trailer URL; a tvOS remote
scenario opts in with `FLUX_UI_TRAILER=1`.

Reproduce it with FFmpeg:

```sh
ffmpeg -f lavfi -i 'testsrc2=size=160x90:rate=12:duration=120' -an \
  -c:v libx264 -preset veryslow -crf 38 -profile:v baseline -pix_fmt yuv420p \
  -movflags +faststart trailer.mp4
```

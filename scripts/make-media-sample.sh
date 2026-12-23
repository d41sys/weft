#!/usr/bin/env bash
# Makes gallery/assets/sample.mp4 (the clip of the gallery's Captions and microphone page: a second
# and a half of generated test pattern, 12 frames, H.264, with a quiet tone and a caption track)
# and gallery/assets/tone.wav (a short falling beep for platform/tests/media_mac.rs). Both are generated, not
# recorded or copied from anywhere. Needs ffmpeg with libx264 and Python 3; the output is
# checked in, so nobody needs to run this to build.
set -euo pipefail
cd "$(dirname "$0")/.."
out=gallery/assets
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/captions.srt" <<'SRT'
1
00:00:00,000 --> 00:00:00,700
A few generated frames

2
00:00:00,700 --> 00:00:01,500
and a quiet tone
SRT

ffmpeg -y -loglevel error \
  -f lavfi -i "testsrc2=size=192x108:rate=8:duration=1.5" \
  -f lavfi -i "sine=frequency=330:sample_rate=22050:duration=1.5" \
  -i "$tmp/captions.srt" \
  -filter_complex "[1:a]volume=0.2,afade=t=in:d=0.05,afade=t=out:st=1.4:d=0.1[a]" \
  -map 0:v -map "[a]" -map 2:s \
  -c:v libx264 -profile:v baseline -pix_fmt yuv420p -crf 30 -preset veryslow -g 8 \
  -c:a aac -b:a 24k -ac 1 \
  -c:s mov_text -metadata:s:s:0 language=eng -metadata:s:s:0 title=English \
  -movflags +faststart \
  "$out/sample.mp4"

python3 - "$out/tone.wav" <<'PY'
import math, struct, sys, wave

rate, seconds = 16000, 0.3
frames = []
for i in range(int(rate * seconds)):
    t = i / rate
    # A beep that falls from 988 Hz to 659 Hz and dies away.
    freq = 988 - (988 - 659) * (t / seconds)
    gain = math.exp(-9 * t) * min(1.0, t / 0.004)
    frames.append(int(32767 * 0.5 * gain * math.sin(2 * math.pi * freq * t)))
with wave.open(sys.argv[1], "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(rate)
    w.writeframes(struct.pack("<%dh" % len(frames), *frames))
PY
ls -l "$out/sample.mp4" "$out/tone.wav"

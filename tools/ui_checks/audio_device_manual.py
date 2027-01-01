#!/usr/bin/env python3
"""Manual Linux audio-device check: record the default output monitor while the app plays sounds.

Usage: audio_device_manual.py build/Aztek/AppRun

Requires PipeWire/PulseAudio with `parecord` available and an input named `@DEFAULT_MONITOR@`. It is not part of the
normal UI checks and never runs real hardware from tests; run it by hand on a Linux desktop to verify the shared
engine's actual output: two tones mixed, a muted track silent, a source-range slice at the right sample, stop leaving
silence, and `play -wait` emitting the audible range. All generated files live in a temporary directory.
"""
import math
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave

if len(sys.argv) < 2:
    sys.exit("usage: audio_device_manual.py build/Aztek/AppRun")
BIN = os.path.abspath(sys.argv[1])
if not os.path.exists(BIN):
    sys.exit(f"app not found: {BIN}")
if not shutil.which("parecord"):
    sys.exit("parecord is not installed; install PulseAudio/PipeWire tools to run the manual device check")

work = tempfile.mkdtemp(prefix="aztek_audio_device_")


def make_wav(name, seconds, freq, rate=8000, amp=0.3, second_freq=None):
    path = os.path.join(work, name)
    w = wave.open(path, "wb")
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(rate)
    frames = []
    for i in range(int(rate * seconds)):
        f = freq if second_freq is None or i < rate else second_freq
        frames.append(struct.pack("<h", int(math.sin(i * f * math.tau / rate) * amp * 32767)))
    w.writeframes(b"".join(frames))
    w.close()
    return path


A = make_wav("mix_a.wav", 2.0, 440.0)
B = make_wav("mix_b.wav", 2.0, 660.0)
SOURCE = make_wav("source_step.wav", 2.0, 440.0, second_freq=880.0)
STOP = make_wav("stop.wav", 2.0, 440.0)
WAIT = make_wav("wait.wav", 2.0, 440.0)

SCRIPTS = {
    "mix": f"""
import os, time
import maya.cmds as cmds
cmds.file(new=True, force=True)
cmds.playbackOptions(minTime=1, maxTime=49, loop="continuous")
cmds.sound(file={A!r}, offset=1, track=0, name="a")
cmds.sound(file={B!r}, offset=1, track=1, name="b")
if os.environ.get("MUTE_B") == "1":
    cmds.sound("b", edit=True, mute=True)
cmds.currentTime(1)
cmds.play(state=True, forward=True)
time.sleep(1.3)
print("STATUS", cmds.aztekSoundEngineStatus())
cmds.play(state=False)
""",
    "source": f"""
import time
import maya.cmds as cmds
cmds.file(new=True, force=True)
cmds.playbackOptions(minTime=1, maxTime=49, loop="continuous")
# The file is 440 Hz for the first second and 880 Hz for the second: play the 1.0..1.5 s slice.
cmds.sound(file={SOURCE!r}, offset=1, sourceStart=24, sourceEnd=36, track=0, name="slice")
cmds.currentTime(1)
cmds.play(state=True, forward=True)
time.sleep(1.3)
print("STATUS", cmds.aztekSoundEngineStatus())
cmds.play(state=False)
""",
    "stop": f"""
import time
import maya.cmds as cmds
cmds.file(new=True, force=True)
cmds.playbackOptions(minTime=1, maxTime=200, loop="continuous")
cmds.sound(file={STOP!r}, offset=1, track=0, name="tone")
cmds.currentTime(1)
cmds.play(state=True, forward=True)
time.sleep(0.6)
print("before stop", cmds.currentTime(query=True), cmds.aztekSoundEngineStatus()["device"])
cmds.play(state=False)
stopped = cmds.currentTime(query=True)
time.sleep(0.7)
print("after stop", stopped, cmds.currentTime(query=True), cmds.aztekSoundEngineStatus())
""",
    "wait": f"""
import maya.cmds as cmds
cmds.file(new=True, force=True)
cmds.playbackOptions(minTime=1, maxTime=5, by=1, loop="continuous")
cmds.sound(file={WAIT!r}, offset=1, track=0, name="tone")
cmds.currentTime(1)
cmds.play(forward=True, wait=True)
print("WAITDONE", cmds.currentTime(query=True), cmds.play(query=True, state=True), cmds.aztekSoundEngineStatus())
""",
}
for name, body in SCRIPTS.items():
    open(os.path.join(work, name + ".py"), "w").write(body)


def record_and_run(name, extra_env=None, seconds=3.2):
    raw = os.path.join(work, "mon_" + name + ".raw")
    rec_env = dict(os.environ)
    rec_env.update({"XDG_CONFIG_HOME": work + "/cfg", "XDG_DATA_HOME": work + "/data", "AZTEK_PREFS": work + "/prefs", "AZTEK_APP_DIR": work + "/app"})
    rec = subprocess.Popen(
        ["parecord", "--device=@DEFAULT_MONITOR@", "--rate=48000", "--channels=2", "--format=s16le", "--raw", "--latency-msec=20", raw],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        env=rec_env,
    )
    time.sleep(0.4)
    run_env = dict(rec_env)
    if extra_env:
        run_env.update(extra_env)
    out = subprocess.run([BIN, "--batch", "--script", os.path.join(work, name + ".py")], env=run_env, capture_output=True, text=True, timeout=15)
    time.sleep(max(0.0, seconds - (0.4 + 1.0)))
    rec.terminate()
    try:
        rec.wait(timeout=2)
    except subprocess.TimeoutExpired:
        rec.kill()
    data = open(raw, "rb").read()
    frames = len(data) // 4
    left = struct.unpack("<%dh" % (frames * 2), data)[0::2]
    return out.stdout.strip(), left, frames


def active_windows(left, frames, win=2400, threshold=0.005):
    out = []
    for i in range(0, frames - win, win):
        segment = left[i : i + win]
        rms = math.sqrt(sum(x * x for x in segment) / len(segment)) / 32768.0
        if rms > threshold:
            out.append((i / 48000.0, rms))
    return out


def magnitude(segment, freq, rate=48000):
    re = im = 0.0
    for i, x in enumerate(segment):
        angle = 2 * math.pi * freq * i / rate
        re += x * math.cos(angle)
        im -= x * math.sin(angle)
    return math.sqrt(re * re + im * im) / len(segment) / 32768.0


def spectrum(left, active, freqs):
    if not active:
        return {f: 0.0 for f in freqs}
    start = int(active[len(active) // 2][0] * 48000)
    return {f: round(magnitude(left[start : start + 4800], f), 4) for f in freqs}


failed = False


def report(what, ok, detail):
    global failed
    if not ok:
        failed = True
    print(("ok   " if ok else "FAIL ") + what + ": " + detail, flush=True)


out, left, frames = record_and_run("mix")
active = active_windows(left, frames)
peaks = spectrum(left, active, [440, 660])
report("two tracks mixed", peaks[440] > 0.02 and peaks[660] > 0.02, f"active={len(active) * 0.05:.2f}s peaks={peaks}")

out, left, frames = record_and_run("mix", extra_env={"MUTE_B": "1"})
active = active_windows(left, frames)
peaks = spectrum(left, active, [440, 660])
report("muted track silent", peaks[440] > 0.02 and peaks[660] < 0.01, f"active={len(active) * 0.05:.2f}s peaks={peaks}")

out, left, frames = record_and_run("source")
active = active_windows(left, frames)
peaks = spectrum(left, active, [440, 880])
report("source-range slice", peaks[880] > 0.02 and peaks[440] < 0.01, f"active={len(active) * 0.05:.2f}s peaks={peaks}")

out, left, frames = record_and_run("stop")
active = active_windows(left, frames)
after = [a for a in active if a[0] > (active[0][0] + 0.8)] if active else []
report("stop leaves silence", bool(active) and len(after) == 0, f"active={len(active) * 0.05:.2f}s windows_after_stop={len(after)} output={out.splitlines()[-1:] }")

out, left, frames = record_and_run("wait")
active = active_windows(left, frames)
peaks = spectrum(left, active, [440])
report("play -wait audible", "WAITDONE" in out and peaks[440] > 0.02, f"active={len(active) * 0.05:.2f}s peaks={peaks} output={out.splitlines()[-1:]}")

shutil.rmtree(work, ignore_errors=True)
sys.exit(1 if failed else 0)

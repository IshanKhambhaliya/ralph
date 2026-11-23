#!/usr/bin/env python3
"""Drive Ralph in a fake terminal and print what is on screen.

Usage:
    screen.py [--bin PATH] [--cols N] [--rows N] [--config DIR] STEP...

Steps run in order:
    type:TEXT     type TEXT (no Enter)
    key:NAME      press a key: enter esc up down left right tab backspace pgup pgdn home end ctrl-c ctrl-d
    wait:SECS     let the app run and keep reading its output
    dump          print the screen as plain text
    colors        print a colour census of the screen: grey vs coloured cells, and the most used colours

Example:
    screen.py --config /tmp/x type:/market key:enter wait:2 dump colors key:esc

Needs pyte (pip install pyte). pyte has no alternate screen, so text from the chat
can show through a full-screen view; call terminal.clear() when entering one.
--config sets XDG_CONFIG_HOME so the test never touches the real ~/.config/ralph.
"""

import argparse
import collections
import fcntl
import os
import pty
import select
import struct
import sys
import termios
import time

try:
    import pyte
except ImportError:
    sys.exit("screen.py needs pyte: python3 -m venv <dir> && <dir>/bin/pip install pyte")

KEYS = {
    "enter": "\r", "esc": "\x1b", "tab": "\t", "backspace": "\x7f",
    "up": "\x1b[A", "down": "\x1b[B", "right": "\x1b[C", "left": "\x1b[D",
    "home": "\x1b[H", "end": "\x1b[F", "pgup": "\x1b[5~", "pgdn": "\x1b[6~",
    "ctrl-c": "\x03", "ctrl-d": "\x04",
}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--bin", default=os.path.expanduser("~/.cargo/bin/ralph"))
    p.add_argument("--cols", type=int, default=150)
    p.add_argument("--rows", type=int, default=42)
    p.add_argument("--config", help="XDG_CONFIG_HOME for the app (use a scratch dir)")
    p.add_argument("steps", nargs="+")
    args = p.parse_args()

    if not os.path.exists(args.bin):
        sys.exit(f"binary not found: {args.bin} (run cargo install --path . or pass --bin target/debug/ralph)")

    pid, fd = pty.fork()
    if pid == 0:
        os.environ["TERM"] = "xterm-256color"
        if args.config:
            os.environ["XDG_CONFIG_HOME"] = args.config
        os.execv(args.bin, [args.bin])
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", args.rows, args.cols, 0, 0))

    class Screen(pyte.Screen):
        # Answers the app's terminal queries (cursor position) so it doesn't hang.
        def write_process_input(self, data):
            os.write(fd, data.encode())

    screen = Screen(args.cols, args.rows)
    stream = pyte.ByteStream(screen)

    def pump(secs):
        end = time.time() + secs
        while time.time() < end:
            ready, _, _ = select.select([fd], [], [], 0.02)
            if ready:
                try:
                    data = os.read(fd, 1 << 20)
                except OSError:
                    return
                if not data:
                    return
                stream.feed(data)

    pump(1.0)
    for i, step in enumerate(args.steps):
        kind, _, value = step.partition(":")
        if kind == "type":
            os.write(fd, value.encode())
            pump(0.3)
        elif kind == "key":
            if value not in KEYS:
                sys.exit(f"unknown key {value!r}; known: {', '.join(KEYS)}")
            os.write(fd, KEYS[value].encode())
            pump(0.5)
        elif kind == "wait":
            pump(float(value))
        elif kind == "dump":
            lines = [line.rstrip() for line in screen.display]
            while lines and not lines[-1]:
                lines.pop()
            print(f"== screen after: {' '.join(args.steps[:i]) or '(start)'}")
            print("\n".join(lines))
        elif kind == "colors":
            census(screen, args.rows, args.cols)
        else:
            sys.exit(f"unknown step {step!r}")

    try:
        os.write(fd, KEYS["ctrl-c"].encode())
        pump(0.3)
        os.kill(pid, 9)
    except OSError:
        pass


def census(screen, rows, cols):
    kinds, colours = collections.Counter(), collections.Counter()
    for y in range(rows):
        for x in range(cols):
            cell = screen.buffer[y][x]
            if not cell.data.strip():
                continue
            fg = cell.fg
            if len(fg) == 6:
                r, g, b = int(fg[:2], 16), int(fg[2:4], 16), int(fg[4:], 16)
                kinds["grey" if r == g == b else "colour"] += 1
                colours[f"#{fg}"] += 1
            else:
                # Named colours ("white", "black", "default"); count them separately.
                kinds[f"named:{fg}"] += 1
    print(f"== colours: {dict(kinds)}")
    print("   top:", ", ".join(f"{c} x{n}" for c, n in colours.most_common(8)))


if __name__ == "__main__":
    main()

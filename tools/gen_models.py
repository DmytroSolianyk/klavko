#!/usr/bin/env python3
"""Builds the compact word lists embedded in klavko-core.

Input:  build/freq/{en,uk,ru}_50k.txt — "word count" lines from
        hermitdave/FrequencyWords (OpenSubtitles 2018, CC-BY-SA-4.0).
Output: core/data/{en,uk,ru}.txt — top N clean words, "word count" lines.

Usage: python3 -I tools/gen_models.py [N]   (default N = 30000)
Words ranked after N are left out on purpose: `cargo run --example eval`
uses them as held-out words the detector has never seen.
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ALPHABETS = {
    "en": set("abcdefghijklmnopqrstuvwxyz'"),
    "uk": set("абвгґдеєжзиіїйклмнопрстуфхцчшщьюя'"),
    "ru": set("абвгдеёжзийклмнопрстуфхцчшщъыьэюя"),
}
APOSTROPHES = str.maketrans({"’": "'", "ʼ": "'"})


def clean_words(lang):
    alphabet = ALPHABETS[lang]
    seen = set()
    for line in (ROOT / "build/freq" / f"{lang}_50k.txt").read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if len(parts) != 2 or not parts[1].isdigit():
            continue
        word = parts[0].lower().translate(APOSTROPHES)
        if not word or word in seen or not set(word) <= alphabet:
            continue
        if word.startswith("'") or word.endswith("'"):
            continue
        seen.add(word)
        yield word, int(parts[1])


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 30000
    for lang in ALPHABETS:
        words = list(clean_words(lang))
        out = ROOT / "core/data" / f"{lang}.txt"
        out.write_text("".join(f"{w} {c}\n" for w, c in words[:n]), encoding="utf-8")
        held = ROOT / "build/freq" / f"{lang}_heldout.txt"
        held.write_text("".join(f"{w} {c}\n" for w, c in words[n:]), encoding="utf-8")
        print(f"{lang}: {len(words)} clean words, {min(n, len(words))} embedded, "
              f"{max(0, len(words) - n)} held out, {out.stat().st_size // 1024} KiB")


if __name__ == "__main__":
    main()

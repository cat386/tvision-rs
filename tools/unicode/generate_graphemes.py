"""Таблицы UAX #29 и официальный тест Unicode 17; только стандартная библиотека.

Запуск: python tools/unicode/generate_graphemes.py
Rust-сборка не требует Python или доступа к сети.
"""

from pathlib import Path
import hashlib
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
BASE = "https://www.unicode.org/Public/17.0.0/ucd/"
PROPS = {
    "CR": 1, "LF": 2, "Control": 3, "Extend": 4, "ZWJ": 5,
    "Regional_Indicator": 6, "Prepend": 7, "SpacingMark": 8,
    "L": 9, "V": 10, "T": 11,
}


def fetch(path):
    url = BASE + path
    with urllib.request.urlopen(url, timeout=60) as response:
        data = response.read()
    print(path, hashlib.sha256(data).hexdigest())
    return data.decode("utf-8")


def records(text):
    for line in text.splitlines():
        fields = [p.strip() for p in line.split("#")[0].split(";")]
        if len(fields) < 2 or not fields[0]:
            continue
        pair = fields[0].split("..")
        yield int(pair[0], 16), int(pair[-1], 16), fields[1:]


def table(name, rows):
    merged = []
    for lo, hi, value in sorted(rows):
        if merged and merged[-1][1] + 1 == lo and merged[-1][2] == value:
            merged[-1] = (merged[-1][0], hi, value)
        else:
            merged.append((lo, hi, value))
    body = "\n".join(f"    (0x{lo:X}, 0x{hi:X}, {v})," for lo, hi, v in merged)
    return f"pub(super) const {name}: &[(u32, u32, u8)] = &[\n{body}\n];\n"


def main():
    gcb = fetch("auxiliary/GraphemeBreakProperty.txt")
    emoji = fetch("emoji/emoji-data.txt")
    core = fetch("DerivedCoreProperties.txt")
    tests = fetch("auxiliary/GraphemeBreakTest.txt")
    output = "// Сгенерировано tools/unicode/generate_graphemes.py; Unicode 17.0.0.\n"
    output += "// Данные Unicode: tools/unicode/LICENSE-Unicode.txt.\n\n"
    output += table("GCB", [(a, b, PROPS[p[0]]) for a, b, p in records(gcb) if p[0] in PROPS])
    output += "\n" + table("PICTOGRAPHIC", [(a, b, 1) for a, b, p in records(emoji) if p[0] == "Extended_Pictographic"])
    incb = {"Consonant": 1, "Extend": 2, "Linker": 3}
    output += "\n" + table("INCB", [(a, b, incb[p[1]]) for a, b, p in records(core) if p[0] == "InCB"])
    target = ROOT / "src/text/grapheme_data.rs"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(output, encoding="utf-8", newline="\n")
    fixture = ROOT / "tests/data/unicode17-grapheme-break.txt"
    fixture.parent.mkdir(parents=True, exist_ok=True)
    fixture.write_text(tests, encoding="utf-8", newline="\n")
    with urllib.request.urlopen("https://www.unicode.org/license.txt", timeout=60) as response:
        (ROOT / "tools/unicode/LICENSE-Unicode.txt").write_bytes(response.read())


if __name__ == "__main__":
    main()

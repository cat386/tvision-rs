#!/usr/bin/env python3
"""Сборка руководства пользователя (docs/guide/*.md) в один PDF.

    python3 tools/guide-pdf/build.py [выходной.pdf] [--no-shots]

Нужны: Python 3 с пакетами markdown, pygments, pypdf, playwright
(и браузер Chromium для playwright), Rust (cargo) — для снимков экрана.
По умолчанию пишет docs/tvision-rs-guide.pdf.

Сначала пересоздаются снимки экрана docs/guide/shots/*.svg:
`cargo run --example guide_shots` запускает программы-примеры по
сценариям (см. examples/guide_shots.rs). `--no-shots` — взять готовые.

Как устроено: Markdown → один HTML (вёрстка для печати в style.css) →
PDF через Chromium. Номера страниц в оглавлении и указателе ставятся
вторым проходом: с обложки на каждый заголовок ведёт невидимая ссылка,
поэтому Chromium создаёт для него именованное назначение, и по нему
видно, на какой странице заголовок оказался. Шрифты — статические
TrueType (fonts.py), сжатие — qpdf.

Колонтитулы (часть и глава сверху, номер страницы снизу) Chromium по
главам менять не умеет, поэтому они рисуются отдельным PDF и
накладываются на готовые страницы (как и обложка).
"""

import datetime
import html
import os
import pathlib
import re
import subprocess
import sys
import tempfile

import markdown

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fonts import font_css  # noqa: E402
from pypdf import PdfReader

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
GUIDE = os.path.join(ROOT, "docs", "guide")
HERE = os.path.dirname(os.path.abspath(__file__))
REPO_URL = "https://github.com/cat386/tvision-rs"

# ----------------------------------------------------------------------
# Порядок книги
# ----------------------------------------------------------------------

LESSONS = sorted(f for f in os.listdir(GUIDE) if re.match(r"(0\d|1\d)-.*\.md$", f))
REFERENCE = sorted(f for f in os.listdir(GUIDE) if re.match(r"[23]\d-.*\.md$", f))


def slug(text):
    """Якорь как у GitHub: строчные, без знаков, пробелы → дефисы."""
    t = re.sub(r"<[^>]+>", "", text)
    t = html.unescape(t).strip().lower()
    t = re.sub(r"[^\w\- ]", "", t)
    return t.replace(" ", "-")


def file_id(name):
    return "f-" + name[:-3]


SHOTS = os.path.join(GUIDE, "shots")
SCREEN_COLS = 80  # снимок шириной 80 клеток — во всю ширину текста


def figure(m, counter):
    """<p><img …></p> + <p><em>Рис. N. …</em></p> → рисунок со снимком
    внутри страницы (SVG остаётся векторным, буквы — текстом) и подписью.
    Номер рисунка — сквозной по книге (в Markdown он для GitHub)."""
    src, cap = html.unescape(m.group(1)), m.group(2)
    with open(os.path.join(GUIDE, src), encoding="utf-8") as f:
        svg = f.read()
    w = float(re.search(r'viewBox="0 0 ([\d.]+)', svg).group(1))
    cols = w / 9
    width = min(100.0, cols / SCREEN_COLS * 100)
    svg = re.sub(r'(<svg[^>]*?) width="[^"]*" height="[^"]*"', r'\1', svg, count=1)
    counter[0] += 1
    cap = re.sub(r"^Рис\. \d+\.\s*", "", cap)
    return (f'<figure class="shot"><div class="screen" style="width:{width:.1f}%">{svg}</div>'
            f'<figcaption><b>Рис. {counter[0]}.</b> {cap}</figcaption></figure>')


# ----------------------------------------------------------------------
# Markdown → HTML одного файла
# ----------------------------------------------------------------------

MD = markdown.Markdown(
    extensions=["tables", "fenced_code", "codehilite", "sane_lists"],
    extension_configs={"codehilite": {"guess_lang": False, "css_class": "hl"}},
)


def prepare_md(text):
    # ```rust,ignore → ```rust ; блоки ```text и ```toml остаются
    text = re.sub(r"^```(\w+),\w+", r"```\1", text, flags=re.M)
    # Пустая строка перед списками и таблицами после абзаца (markdown-у она нужна).
    # (Нумерованный список — только с «1. »: строка «100. Имена…» внутри
    # абзаца списком не становится.)
    text = re.sub(r"(?m)^([^\n*|#>\-\d ].*)\n(\* |\| |1\. )", r"\1\n\n\2", text)
    return text


def convert(name, text, marks, figs=None):
    """HTML файла: якоря заголовков с префиксом файла, ссылки внутри
    книги; заголовки 1–3 уровня записываются в `marks` (для оглавления,
    закладок и номеров страниц)."""
    MD.reset()
    body = MD.convert(prepare_md(text))
    fid = file_id(name)

    def head(m):
        level, inner = m.group(1), m.group(2)
        anchor = fid if level == "1" else f"{fid}--{slug(inner)}"
        if level in "123":
            key = f"M{len(marks):04d}"
            marks.append((key, anchor, int(level), re.sub(r"<[^>]+>", "", html.unescape(inner))))
        return f'<h{level} id="{anchor}">{inner}</h{level}>'

    body = re.sub(r"<h([1-6])>(.*?)</h\1>", head, body)
    if figs is not None:
        body = re.sub(r'<p><img alt="[^"]*" src="(shots/[^"]+\.svg)" ?/?></p>\s*<p><em>(.*?)</em></p>',
                      lambda m: figure(m, figs), body, flags=re.S)

    def link(m):
        href = html.unescape(m.group(1))
        if href.startswith(("http://", "https://", "mailto:")):
            return f'href="{html.escape(href)}"'
        path, _, frag = href.partition("#")
        if not path:
            target = f"{fid}--{frag}" if frag else fid
            return f'href="#{target}"'
        if "/" not in path and path.endswith(".md") and os.path.exists(os.path.join(GUIDE, path)):
            if path == "README.md":
                # Оглавление руководства в книге — разделы «Введение» и «Указатель».
                return f'href="#{"f-README--" + frag if frag else "f-README"}"'
            target = file_id(path) + (f"--{frag}" if frag else "")
            return f'href="#{target}"'
        # Всё остальное (главы docs/*.md, примеры) — ссылка на GitHub.
        full = os.path.normpath(os.path.join("docs/guide", path))
        return f'href="{REPO_URL}/blob/main/{full}{"#" + frag if frag else ""}"'

    body = re.sub(r'href="([^"]+)"', link, body)
    # Таблицы: шире 3 столбцов — помельче.
    body = re.sub(r"<table>(\s*<thead>\s*<tr>(?:\s*<th[^>]*>.*?</th>){4,})", r'<table class="wide">\1', body, flags=re.S)
    # Короткие блоки кода не разрываем между страницами.
    def pre(m):
        lines = m.group(0).count("\n")
        cls = "keep" if lines <= 60 else "long"  # длиннее страницы — пусть рвётся
        return m.group(0).replace('<div class="hl">', f'<div class="hl {cls}">', 1)

    body = re.sub(r'<div class="hl">.*?</div>', pre, body, flags=re.S)
    return body


# ----------------------------------------------------------------------
# Разделы книги
# ----------------------------------------------------------------------

def read(name):
    with open(os.path.join(GUIDE, name), encoding="utf-8") as f:
        return f.read()


def split_readme():
    """README руководства → «Введение» (до справочника включительно, без
    указателя) и «Указатель» (классы + модули констант)."""
    text = read("README.md")
    text = re.sub(r"(?m)^> Всё руководство одним файлом.*?\n\n", "", text, flags=re.S)
    intro, rest = text.split("### Указатель классов", 1)
    index, tail = rest.split("## Что ещё почитать", 1)
    intro = intro.replace("# Руководство пользователя tvision-rs", "# Введение", 1)
    intro += "\n## Что ещё почитать" + tail
    index = "# Указатель классов\n" + index.replace("### Модули констант", "## Модули констант")
    return intro, index


def build_html(pages=None):
    """pages: якорь → номер страницы (после первого прохода)."""
    marks = []
    intro, index = split_readme()
    parts = []

    figs = [0]
    parts.append(f'<section class="chapter intro">{convert("README.md", intro, marks, figs)}</section>')
    parts.append('<section class="part"><div class="part-no">Часть 1</div><div class="part-title">Уроки</div>'
                 '<p>По порядку, от пустой программы до приложения с данными. '
                 'К каждому уроку — готовая программа <code>cargo run --example …</code>.</p></section>')
    for f in LESSONS:
        parts.append(f'<section class="chapter">{convert(f, read(f), marks, figs)}</section>')
    parts.append('<section class="part"><div class="part-no">Часть 2</div><div class="part-title">Справочник</div>'
                 '<p>Каждый класс библиотеки: что это, когда нужен, как создать, '
                 'что важно знать, главные методы и пример.</p></section>')
    for f in REFERENCE:
        parts.append(f'<section class="chapter">{convert(f, read(f), marks, figs)}</section>')
    idx = convert("index.md", index, marks)  # якоря f-index…, чтобы не совпасть с введением
    parts.append(f'<section class="chapter index">{idx}</section>')

    body = "\n".join(parts)
    pages = pages or {}

    # Номера страниц у ссылок указателя: «Button · с. 57».
    def idx_pages(m):
        sec = m.group(0)

        def a(mm):
            target = mm.group(1)
            pg = pages.get(target)
            return mm.group(0) + (f'<span class="pg">{pg}</span>' if pg else '<span class="pg">000</span>')

        return re.sub(r'<a href="#([^"]+)">.*?</a>', a, sec, flags=re.S)

    body = re.sub(r'<section class="chapter index">.*?</section>', idx_pages, body, flags=re.S)

    toc = build_toc(marks, pages)
    today = datetime.date.today()
    rev = subprocess.run(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    with open(os.path.join(HERE, "style.css"), encoding="utf-8") as f:
        css = f.read()
    cover = f"""
<section class="cover">
  <div class="cover-top">
    <div class="cover-kicker">Библиотека текстового интерфейса для Rust</div>
    <h1 class="cover-title">tvision-rs</h1>
    <div class="cover-sub">Руководство пользователя</div>
  </div>
  <div class="cover-screen">{cover_shot()}</div>
  <div class="dest-links">{"".join(f'<a href="#{a}">.</a>' for _, a, _, _ in marks)}</div>
  <div class="cover-bottom">
    <div>Уроки для начинающих · справочник по каждому классу · данные в JSON и SQLite</div>
    <div class="cover-meta">{today.strftime("%d.%m.%Y")} · ревизия {rev} · {REPO_URL.replace("https://", "")}</div>
  </div>
</section>"""

    return f"""<!doctype html>
<html lang="ru"><head><meta charset="utf-8">
<title>tvision-rs — Руководство пользователя</title>
<style>{font_css()}
{css}</style></head>
<body>
{cover}
{toc}
{body}
</body></html>""", marks


def cover_shot():
    """Снимок «Контактов» для обложки (без размеров — растянет CSS)."""
    with open(os.path.join(SHOTS, "l09_contacts.svg"), encoding="utf-8") as f:
        svg = f.read()
    return re.sub(r'(<svg[^>]*?) width="[^"]*" height="[^"]*"', r'\1', svg, count=1)


def build_toc(marks, pages):
    rows = []
    for key, anchor, level, title in marks:
        if anchor.startswith("f-index--"):
            continue
        if level == 1:
            cls = "toc1"
        elif level == 2 and (anchor.startswith("f-0") or anchor.startswith("f-1")):
            cls = "toc2"  # разделы уроков — в оглавлении; справочник — только главы
        else:
            continue
        pg = pages.get(anchor, "000")
        rows.append(f'<a class="{cls}" href="#{anchor}"><span class="t">{html.escape(title)}</span><span class="dots"></span><span class="pg">{pg}</span></a>')
    # Части перед первым уроком и первым справочником.
    out = []
    for r in rows:
        if 'href="#f-01-' in r and "toc1" in r:
            out.append('<div class="toc-part">Часть 1. Уроки</div>')
        if 'href="#f-20-' in r and "toc1" in r:
            out.append('<div class="toc-part">Часть 2. Справочник</div>')
        if 'href="#f-index"' in r:
            out.append('<div class="toc-part">Приложение</div>')
        out.append(r)
    return '<section class="toc"><h1 class="toc-title">Содержание</h1>' + "\n".join(out) + "</section>"


# ----------------------------------------------------------------------
# PDF
# ----------------------------------------------------------------------

def running_heads(marks, pages, total):
    """Колонтитулы всех страниц: (часть, глава, номер или None).
    Обложка и страницы частей — пустые; первая страница главы — только
    номер; остальные — часть и глава сверху, номер снизу."""
    first_lesson = file_id(LESSONS[0])
    first_ref = file_id(REFERENCE[0])
    starts = sorted((pages[a], a, t) for _, a, lvl, t in marks if lvl == 1 and pages.get(a))
    part_pages = {pages.get(first_lesson, 0) - 1, pages.get(first_ref, 0) - 1}
    chapter_first = {p for p, _, _ in starts}
    out = []
    for p in range(1, total + 1):
        if p == 1 or p in part_pages:
            out.append(None)
            continue
        cur = [(a, t) for s, a, t in starts if s <= p]
        if not cur:
            out.append(("tvision-rs · Руководство пользователя", "Содержание", p))
            continue
        a, t = cur[-1]
        if a.startswith(("f-0", "f-1")):
            part = "Часть 1. Уроки"
        elif a.startswith(("f-2", "f-3")):
            part = "Часть 2. Справочник"
        else:
            part = "tvision-rs · Руководство пользователя"
        out.append((part, None if p in chapter_first else t, p))
    return out


def stamp_pages(heads, out):
    """PDF-«калька» с колонтитулами: по странице A4 на каждую страницу книги."""
    pages = []
    for h in heads:
        if h is None:
            pages.append('<div class="pg"></div>')
            continue
        part, chapter, n = h
        side = "odd" if n % 2 else "even"
        top = ""
        if chapter:
            top = f'<div class="hd {side}"><span>{html.escape(part)}</span><span class="ch">{html.escape(chapter)}</span></div>'
        pages.append(f'<div class="pg">{top}<div class="ft {side}">{n}</div></div>')
    doc = f"""<!doctype html><html><head><meta charset="utf-8"><style>{font_css()}
@page {{ size: A4; margin: 0; }}
body {{ margin: 0; font-family: "BookSans", "DejaVu Sans", sans-serif; color: #8a8f98; }}
.pg {{ width: 210mm; height: 297mm; position: relative; page-break-after: always; overflow: hidden; }}
.hd {{ position: absolute; top: 9mm; left: 20mm; right: 18mm; display: flex; justify-content: space-between;
      font-size: 7.4pt; letter-spacing: 0.02em; border-bottom: 0.5pt solid #d9dde4; padding-bottom: 1.4mm; }}
.hd.even {{ flex-direction: row-reverse; }}
.hd .ch {{ color: #1f3f8f; font-weight: 600; }}
.ft {{ position: absolute; bottom: 9mm; font-size: 8pt; font-weight: 600; color: #6b7280; }}
.ft.odd {{ right: 18mm; }} .ft.even {{ left: 20mm; }}
</style></head><body>{"".join(pages)}</body></html>"""
    render(doc, out, footer=False)


def apply_stamps(pdf, marks, pages):
    from pypdf import PdfWriter

    total = len(PdfReader(pdf).pages)
    stamp = pdf + ".heads.pdf"
    stamp_pages(running_heads(marks, pages, total), stamp)
    st = PdfReader(stamp)
    w = PdfWriter(clone_from=pdf)
    for i, page in enumerate(w.pages):
        if i < len(st.pages):
            page.merge_page(st.pages[i])
            page.compress_content_streams()  # merge_page оставляет поток несжатым
    with open(pdf, "wb") as f:
        w.write(f)
    os.unlink(stamp)


def short_ids(html_text):  # → (html, {якорь: короткий})
    """Длинные (кириллические) якоря → короткие a1, a2… : именованные
    назначения в PDF остаются короткими, просмотрщики не ругаются."""
    ids = {}
    for m in re.finditer(r'id="([^"]+)"', html_text):
        ids.setdefault(m.group(1), f"a{len(ids) + 1}")
    broken = sorted({h for h in re.findall(r'href="#([^"]+)"', html_text) if h not in ids})
    if broken:
        print(f"предупреждение: {len(broken)} ссылок внутри книги ведут в никуда: {broken[:8]}")
    html_text = re.sub(r'id="([^"]+)"', lambda m: f'id="{ids[m.group(1)]}"', html_text)
    return re.sub(r'href="#([^"]+)"', lambda m: f'href="#{ids.get(m.group(1), m.group(1))}"', html_text), ids


def render(html_text, out, footer=False):
    from playwright.sync_api import sync_playwright

    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False, encoding="utf-8") as f:
        f.write(html_text)
        path = f.name
    try:
        with sync_playwright() as p:
            b = p.chromium.launch()
            page = b.new_page()
            page.goto(pathlib.Path(path).as_uri())  # file:///D:/… и в Windows
            page.evaluate("document.fonts.ready")
            page.pdf(
                path=out,
                prefer_css_page_size=True,  # поля — из @page в style.css (обложка без полей)
                print_background=True,
                display_header_footer=footer,
                outline=False,  # закладки строим сами (add_outline)
                tagged=True,
            )
            b.close()
    finally:
        os.unlink(path)


def find_pages(pdf, marks, idmap):
    """Якорь заголовка → номер страницы: по именованным назначениям PDF
    (Chromium создаёт их для всех целей ссылок, а на каждый заголовок
    ведёт невидимая ссылка с обложки)."""
    reader = PdfReader(pdf)
    dests = reader.named_destinations
    out = {}
    for _, anchor, _, _ in marks:
        name = idmap.get(anchor, "")
        d = dests.get("/" + name) or dests.get(name)
        out[anchor] = reader.get_destination_page_number(d) + 1 if d is not None else None
    return out, reader


def add_outline(pdf, marks, pages):
    """Закладки: Введение, Часть 1 (уроки и их разделы), Часть 2 (главы
    справочника и разделы), Указатель. Плюс заголовок документа."""
    from pypdf import PdfWriter

    w = PdfWriter(clone_from=pdf)
    pg = lambda a: (pages.get(a) or 1) - 1
    w.add_outline_item(title="Содержание", page_number=1)
    parent = None
    chapter = None
    for key, anchor, level, title in marks:
        if anchor.startswith("f-index--"):
            continue
        if level == 1:
            if anchor == "f-01-first-program":
                parent = w.add_outline_item(title="Часть 1. Уроки", page_number=pg(anchor) - 1)
            elif anchor.startswith("f-20-"):
                parent = w.add_outline_item(title="Часть 2. Справочник", page_number=pg(anchor) - 1)
            elif anchor in ("f-README", "f-index"):
                parent = None
            chapter = w.add_outline_item(title=title, page_number=pg(anchor), parent=parent)
        elif level == 2 and chapter is not None:
            w.add_outline_item(title=title, page_number=pg(anchor), parent=chapter)
    w.page_mode = "/UseOutlines"
    w.add_metadata({"/Title": "tvision-rs — Руководство пользователя", "/Author": "tvision-rs",
                    "/Subject": "Библиотека текстового интерфейса для Rust: уроки и справочник"})
    with open(pdf, "wb") as f:
        w.write(f)


def compress(pdf):
    """Сжать потоками объектов (qpdf, если установлен): файл меньше в 2–3 раза."""
    import shutil

    if not shutil.which("qpdf"):
        print("qpdf не найден — PDF не сжат")
        return
    tmp = pdf + ".min.pdf"
    r = subprocess.run(["qpdf", "--object-streams=generate", "--compress-streams=y", "--recompress-flate",
                        "--compression-level=9", pdf, tmp])
    if r.returncode in (0, 3) and os.path.exists(tmp):  # 3 — предупреждения
        os.replace(tmp, pdf)


def make_shots():
    """Снимки экрана из программ-примеров (examples/guide_shots.rs)."""
    r = subprocess.run(["cargo", "run", "--quiet", "--example", "guide_shots"], cwd=ROOT)
    if r.returncode != 0:
        sys.exit("снимки экрана не сделаны (cargo run --example guide_shots)")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if "--no-shots" not in sys.argv:
        make_shots()
    out = args[0] if args else os.path.join(ROOT, "docs", "tvision-rs-guide.pdf")
    tmp = out + ".pass.pdf"
    # Проход 1: где оказались заголовки.
    html1, marks = build_html()
    html1, ids1 = short_ids(html1)
    render(html1, tmp)
    pages, _ = find_pages(tmp, marks, ids1)
    missing = [a for a, p in pages.items() if p is None]
    if missing:
        print(f"предупреждение: не найдены страницы {len(missing)} заголовков: {missing[:5]}")
    pages = {a: p for a, p in pages.items() if p}
    # Проход 2: с номерами страниц в оглавлении и указателе.
    html2, marks2 = build_html(pages)
    html2, ids2 = short_ids(html2)
    with open(os.path.join(HERE, "guide.html"), "w", encoding="utf-8") as f:
        f.write(html2)
    render(html2, out)
    pages2, _ = find_pages(out, marks2, ids2)
    moved = [a for a in pages if pages[a] != pages2.get(a)]
    if moved:
        print(f"предупреждение: сдвинулись {len(moved)} заголовков, например {moved[:3]}")
    os.unlink(tmp)
    # Обложку — отдельно, без колонтитула, поверх первой страницы.
    cover_html = re.sub(r"<section class=\"toc\">.*</body>", "</body>", html2, flags=re.S)
    cover_pdf = out + ".cover.pdf"
    render(cover_html, cover_pdf)
    from pypdf import PdfWriter

    w = PdfWriter(clone_from=out)
    w.pages[0].merge_page(PdfReader(cover_pdf).pages[0])
    with open(out, "wb") as f:
        w.write(f)
    os.unlink(cover_pdf)
    apply_stamps(out, marks2, pages2)
    add_outline(out, marks2, pages2)
    compress(out)
    print(f"{out}: страниц {len(PdfReader(out).pages)}, заголовков {len(marks2)}")


if __name__ == "__main__":
    main()

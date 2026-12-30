"""Bounded MathText renderer. No external TeX, shell escapes or evaluation."""

import base64
import io
import json
import re
import sys

if sys.platform == "win32":
    from typing import SupportsInt, cast

    import win32api
    import win32job

    # Windows counts user CPU time in 100 ns units and limits committed memory.
    # Keep the owning PyHANDLE alive. The pywin32 stub incorrectly declares None.
    handle = cast(SupportsInt, win32job.CreateJobObject(None, ""))
    job = int(handle)
    kind = win32job.JobObjectExtendedLimitInformation
    limits = win32job.QueryInformationJobObject(job, kind)
    limits["BasicLimitInformation"].update(
        LimitFlags=win32job.JOB_OBJECT_LIMIT_PROCESS_TIME
        | win32job.JOB_OBJECT_LIMIT_PROCESS_MEMORY,
        PerProcessUserTimeLimit=10 * 10_000_000,
    )
    limits["ProcessMemoryLimit"] = 1024**3
    win32job.SetInformationJobObject(job, kind, limits)
    win32job.AssignProcessToJobObject(job, win32api.GetCurrentProcess())
else:
    import resource

    resource.setrlimit(resource.RLIMIT_CPU, (10, 12))
    limit = 1024**3
    if sys.platform == "darwin":
        import psutil

        # Darwin already maps the shared cache above 1 GiB at startup.
        # Bound additional address space without raising an inherited cap.
        limit = min(
            resource.getrlimit(resource.RLIMIT_AS)[0],
            psutil.Process().memory_info().vms + limit,
        )
    resource.setrlimit(resource.RLIMIT_AS, (limit, limit))
import matplotlib as mpl  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib import mathtext  # noqa: E402
from matplotlib.font_manager import FontProperties  # noqa: E402
from PIL import Image, ImageDraw  # noqa: E402

# STIX ships with Matplotlib. At 144 dpi each point maps to two pixels.
INK = "#e6e6e9"
mpl.rcParams.update({"text.usetex": False, "mathtext.fontset": "stix"})
INLINE = FontProperties(size=20)
DISPLAY = FontProperties(size=22)
parser = mathtext.MathTextParser("agg")


def canvas(width, height):
    if max(width, height) > 8192 or width * height > 4_000_000:
        raise ValueError("Equation too large")
    return Image.new("RGBA", (width, height))


def tile(s, font):
    # Return the ink and its baseline measured from the top of the tile.
    if not s.strip():
        return canvas(1, 1), 0
    # MathText can run a function name directly into a fraction bar or
    # subscript. Add the thin space normally supplied by TeX.
    s = re.sub(r"([})\]a-zA-Z0-9])\s*(?=\\(?:log|ln|exp|sin|cos|tan)\b)", r"\1\\,", s)
    result = parser.parse("$" + s.strip() + "$", dpi=144, prop=font)
    alpha = Image.fromarray(np.asarray(result.image))
    image = canvas(*alpha.size)
    image.paste(INK, (0, 0, *alpha.size))
    image.putalpha(alpha)
    return image, image.height - round(result.depth)


def grid(body, font, matrix=False):
    rows = [
        re.split(r"(?<!\\)&", line.strip())
        for line in re.split(r"\\\\(?:\[\d+(?:\.\d+)?pt\])?|\\newline\b", body)
        if line.strip()
    ]
    if not rows or len(rows) > (12 if matrix else 32):
        raise ValueError("Invalid row count")
    columns = max(map(len, rows))
    if columns > (12 if matrix else 8):
        raise ValueError("Too many columns")
    cells = [[tile(cell, font) for cell in row] for row in rows]
    widths = [
        max(row[j][0].width for row in cells if len(row) > j) for j in range(columns)
    ]
    above = [max(baseline for _, baseline in row) for row in cells]
    below = [max(im.height - b for im, b in row) for row in cells]
    gap = 28 if matrix else 8
    leading = 16
    image = canvas(
        sum(widths) + gap * (columns - 1),
        sum(above) + sum(below) + leading * (len(rows) - 1),
    )
    y = 0
    for row, asc, desc in zip(cells, above, below, strict=True):
        x = 0
        for j, (im, baseline) in enumerate(row):
            spare = widths[j] - im.width
            if matrix or columns == 1:
                pad = spare // 2
            else:
                pad = spare if j % 2 == 0 else 0
            image.paste(im, (x + pad, y + asc - baseline))
            x += widths[j] + gap
        y += asc + desc + leading
    return image


def matrix_tile(match, font):
    kind, body = match[1], match[2]
    cells = grid(body, font, matrix=True)
    if kind == "matrix":
        return cells
    frame = canvas(cells.width + 44, cells.height + 12)
    frame.paste(cells, (22, 6))
    draw = ImageDraw.Draw(frame)
    w, h = frame.width, frame.height
    if kind == "pmatrix":
        draw.arc((1, 0, 41, h - 1), 110, 250, fill=INK, width=3)
        draw.arc((w - 42, 0, w - 2, h - 1), -70, 70, fill=INK, width=3)
    else:
        for x, d in [(2, 12), (w - 3, -12)]:
            draw.line([(x + d, 1), (x, 1), (x, h - 2), (x + d, h - 2)], INK, 3)
    return frame


def centered(s, font, *, inline=False):
    # For matrices, center on the math axis (a quarter em above the
    # baseline). In prose GPUI puts the midpoint at the line center,
    # about 7 logical pixels above the baseline of the 16 px body.
    image, baseline = tile(s, font)
    axis = baseline - (14 if inline else round(font.get_size() * 0.5))
    half = max(axis, image.height - axis)
    frame = canvas(image.width, 2 * half)
    frame.paste(image, (0, half - axis))
    return frame


def expression(s, font):
    matrix = re.search(r"\\begin\{([bp]?matrix)\}(.*?)\\end\{\1\}", s)
    if not matrix:
        return centered(s, font, inline=True) if font is INLINE else tile(s, font)[0]
    parts = []
    if prefix := s[: matrix.start()].strip():
        parts.append(centered(prefix, font))
    parts.append(matrix_tile(matrix, font))
    if suffix := s[matrix.end() :].strip():
        parts.append(centered(suffix, font))
    image = canvas(
        sum(im.width for im in parts) + 8 * (len(parts) - 1),
        max(im.height for im in parts),
    )
    x = 0
    for im in parts:
        image.paste(im, (x, (image.height - im.height) // 2))
        x += im.width + 8
    return image


def display_fractions(s):
    # MathText defaults to compact fractions. Keep that size inside scripts
    # and nested fractions, where a display-size numerator would dominate.
    depth = 0

    def style(match):
        nonlocal depth
        token = match[0]
        if token == r"\frac" and depth == 0:
            return r"\dfrac"
        depth += (token == "{") - (token == "}")
        return token

    return re.sub(r"\\[a-zA-Z]+|\\.|[{}]", style, s)


def render(s):
    display = s.startswith("$$") and s.endswith("$$")
    if display:
        s = s[2:-2]
    s = " ".join(s.strip().splitlines())
    if not s or len(s) > 1024 or "$" in s:
        raise ValueError("Outside math subset")
    s = re.sub(r"\\(?:limits|displaystyle)(?![A-Za-z])", "", s)
    s = re.sub(r"\\tag\{([^{}]{1,32})\}", r"\\qquad(\1)", s)
    boxed = re.fullmatch(r"\\boxed\{(.*)\}", s)
    if boxed:
        s = boxed[1]
    if display:
        s = display_fractions(s)
    font = DISPLAY if display else INLINE
    group = re.fullmatch(r"\\begin\{(aligned|align\*?|gather\*?)\}(.*?)\\end\{\1\}", s)
    image = grid(group[2], font) if group else expression(s, font)
    if boxed:
        frame = canvas(image.width + 44, image.height + 28)
        frame.paste(image, (22, 14))
        ImageDraw.Draw(frame).rounded_rectangle(
            (1, 1, frame.width - 2, frame.height - 2), radius=6, outline=INK, width=2
        )
        image = frame
    buf = io.BytesIO()
    image.save(buf, "png")
    return buf.getvalue()


out = {}
for formula in json.load(sys.stdin)[:64]:
    try:
        out[formula] = base64.b64encode(render(formula)).decode()
    except Exception:
        continue
print(json.dumps(out))

"""A contact sheet of the marks, for checking the drawing: python3 sheet.py out.html"""
import sys

import build as B
import marks as M
import page as P  # noqa: F401  (build needs it)

rows = []
for mark_id, name, *_ in M.MARKS:
    cells = "".join(
        f'<span style="background:{bg};color:{fg};padding:6px 10px;display:inline-flex;gap:14px;align-items:center">'
        f'{B.use("t16-" + mark_id, 16)}{B.use("t-" + mark_id, 32)}{B.use("t-" + mark_id, 96)}</span>'
        for bg, fg in (("#e8e8ea", "#000"), ("#2a2a2c", "#fff")))
    icons = "".join(B.use(f"i{d}-{mark_id}", s) for d in (0, 1) for s in (32, 128))
    rows.append(f'<div style="display:flex;align-items:center;gap:18px;margin:10px 0"><b style="width:150px">{name}</b>{cells}{icons}</div>')
open(sys.argv[1], "w").write(
    '<html><body style="margin:20px;font:12px -apple-system;background:#fff">'
    f'<svg width="0" height="0"><defs>{B.symbols()}</defs></svg>{"".join(rows[:5])}</body></html>')

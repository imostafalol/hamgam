#!/usr/bin/env python3
"""Inline built icons (crates/desktop/ui-icons/*.svg) as <symbol id="i-NAME"> into ui/index.html
between <!--icons--> and <!--/icons-->. Run after adding or editing an icon in ui-icons/ (see icons.yaml for the icon style rules)."""
import re, pathlib
root = pathlib.Path(__file__).resolve().parents[1] / "crates/desktop"
syms = []
for f in sorted((root / "ui-icons").glob("*.svg")):
    s = f.read_text().strip()
    m = re.match(r'<svg([^>]*)>(.*)</svg>$', s, re.S)
    attrs, body = m.group(1), m.group(2)
    keep = " ".join(re.findall(r'(?:viewBox|fill|stroke|stroke-width|stroke-linecap|stroke-linejoin)="[^"]*"', attrs))
    body = re.sub(r'id="([^"]+)"', lambda x: f'id="{f.stem}-{x.group(1)}"', body)
    body = re.sub(r'url\(#([^)]+)\)', lambda x: f'url(#{f.stem}-{x.group(1)})', body)
    syms.append(f'<symbol id="i-{f.stem}" {keep}>{body}</symbol>')
idx = root / "ui/index.html"
html = idx.read_text()
block = '<!--icons--><svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>\n' + "\n".join(syms) + '\n</defs></svg><!--/icons-->'
html = re.sub(r'<!--icons-->.*?<!--/icons-->', lambda _: block, html, flags=re.S)
idx.write_text(html)
print(len(syms), "icons inlined")

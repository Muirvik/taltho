---
name: page-copy-check
description: "List every visible string of a web page (title, headings, buttons, links, alt text) and flag weak copy with a script. Finds English AI cliches with the real Slop Sans font, vague labels, dashes, and missing title, description, lang or alt. Use before delivering or reviewing a website, page or article, and when someone wants to use Slop Sans or a code-highlighting font."
---

# Page Copy Check

Outcome: the words on the finished page are checked, not only the draft. The script reports; you decide what to rewrite.

## Run

```
python3 scripts/page_copy.py setup            # once: 2 pinned, hash-checked downloads (7 MB) to ~/.cache/page-copy-check
python3 scripts/page_copy.py <url|file|->     # add --strings for all text, --json for data
```

The script refuses addresses on this computer or a private network, also after a redirect, so that an unknown link cannot make it read internal pages. For your own local preview, add `--allow-local`. It does not use a proxy.

Without `setup` everything works except the cliche check, and the report says so. `setup` needs Linux x86_64 and Python 3.11 or later. It installs no system package.

## Workflow

1. Run it on the live URL or the built HTML. If it notes very little text, the page is built by JavaScript: save the rendered HTML (`document.documentElement.outerHTML`) from the browser and run it on that file.
2. Read `--strings` from top to bottom once. Headings and buttons alone must tell what the page offers.
3. For Dutch, pipe the strings to the audit of the Humanizer skill when it is installed: `python3 scripts/page_copy.py page.html --text | python3 <humanizer>/scripts/audit_slop.py -`. The font knows only English, and the audit knows a short list of Dutch patterns, so also read Dutch copy yourself.
4. Rewrite each real hit with a fact: who, what, how much, when. Do not swap one cliche for another. If there is no fact, delete the sentence.
5. Give a vague label its object: "Learn more" becomes "See prices". Two links with the same label need the same target.
6. Run it again on the published page.

## Limits

- A hit is a style cue. Never use it as proof that AI, or a certain person, wrote a text. Quotes and pages about cliches give correct but useless hits.
- No hit does not mean good copy. On the 1,080 short test lines of the font project, this script marked 477 of 540 cliches in full and 4 of 540 normal lines by mistake. Those lines come from the makers, so expect less on other text.
- The script does not calculate the passage score of the font.
- CSS-hidden text is still listed. The `hidden` attribute and `aria-hidden` are respected.

Read `references/fonts.md` before you put Slop Sans or a code-highlighting font on a page, or install the browser extension. The extension is not in the font repo: it is a separate project (NousResearch/slop-sans-extension). Live editor: slopsans.vercel.app; the WOFF2 is 681 KB, the TTF 4.9 MB.


## Files of this skill

When a step names one of these files, write it to that path first, in a folder of your own.

### `references/fonts.md`

~~~~~markdown
# Smart fonts: use and safety

Reviewed 2026-12-24 by reading source. Review again when a version changes.

## Slop Sans (github.com/context-dot-dev/slopsans)

- An Inter-based font that draws a red squiggle under English cliches while you type. Useful in an editor or draft view. Do not use it as the body font of a public site: visitors see the squiggles.
- The passage score needs JavaScript that measures glyph widths. The font alone shows only the squiggles.
- The 91.3% against 33.8% claim is for one filtered test set. On six development sources it was 62.8% against 61.0%, with a difference between -11.1 and +8.4 points: no proven advantage.
- Licence: OFL for the font plus an EcoGPT attribution licence. Keep the notices when you redistribute. The repository has no licence at top level.
- No network or tracking code was found in the site and build files that were read. The large `dist/neural.js` and the training scripts were not reviewed.

## Browser extension (github.com/NousResearch/slop-sans-extension, v1.0.1)

- All JavaScript was read: no network calls, no remote code, it stores only on/off choices.
- It still runs on every site and in every frame, and wraps text drawing in Google Docs. Use a separate browser profile, not one with banking or mail.
- Manual install, so there are no store checks and no automatic updates.

## Geist Mono Highlight (geist-mono-highlight.vercel.app)

- Colours code without JavaScript. Good for small static snippets.
- About 860 KB WOFF2: load it only on pages with code, with `font-display: swap` and a normal mono fallback.
- Colours are approximate and can change at line breaks. For docs where accuracy matters, highlight at build time instead.
- Do not run `slack.mjs`: it starts Slack with a debug connection that can read the whole session, messages included.
~~~~~

### `scripts/page_copy.py`

~~~~~python
#!/usr/bin/env python3
"""List every visible string of a page by role and flag weak copy.

Input: an http(s) URL, an .html file, a text/Markdown file, or - for stdin.
English cliches come from the Slop Sans font, read through HarfBuzz (no browser).
Read-only for the page. `setup` downloads two pinned, hash-checked files to a cache.
"""
import argparse, hashlib, html.parser, http.client, io, ipaddress, json, os, pathlib, re, socket, sys
import urllib.error, urllib.request, zipfile

CACHE = pathlib.Path(os.environ.get("XDG_CACHE_HOME", pathlib.Path.home() / ".cache")) / "page-copy-check"
FONT = ("https://raw.githubusercontent.com/context-dot-dev/slopsans/7a1b1f05c76eeb37c98d56ee669c15d8055b04d8/dist/SlopSans.ttf",
        "5f495d20ce53e69676b89c1aaca9e41cd68ac12ef28c388aebfe43002c5aeec4")
WHEEL = ("https://files.pythonhosted.org/packages/be/b7/b94c52e9903da0ebe2cd20874f09770fd1217cf99859bb7e401f552c600c/uharfbuzz-0.57.0-cp311-abi3-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl",
         "72b5251e81fbde5e398ecd5d618c521be8cfde42f281d569e47ab9c9a5e669fe")
SKIP = {"script", "style", "noscript", "template", "svg", "code", "pre", "textarea"}
VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}
BLOCK = {"title", "h1", "h2", "h3", "h4", "h5", "h6", "p", "li", "button", "a", "label", "summary", "option",
         "figcaption", "blockquote", "td", "th", "dt", "dd", "legend", "caption"}
BREAKS = BLOCK | {"div", "section", "article", "header", "footer", "main", "nav", "aside", "ul", "ol", "table", "tr", "form", "body", "head", "html"}
VAGUE = {"click here", "here", "learn more", "read more", "more", "submit", "get started", "discover more", "find out more",
         "klik hier", "hier", "lees meer", "meer", "meer info", "meer informatie", "verzenden", "ontdek meer", "aan de slag"}


def check_address(host, port):
    """Refuse names that lead to this computer or a private network. Return the address to connect to."""
    found = [i[4][0] for i in socket.getaddrinfo(host, port, type=socket.SOCK_STREAM)]
    for ip in found:
        a = ipaddress.ip_address(ip.split("%")[0])
        a = getattr(a, "ipv4_mapped", None) or a
        if not a.is_global or a.is_multicast:
            raise ValueError(f"{host} points to a private or local address. Use --allow-local only for your own page")
    return found[0]


def opener(allow_local):
    """Check every connection, redirects included, and connect to the very address that was checked."""
    def connect(address, *args, **kwargs):
        host, port = address[:2]
        return socket.create_connection((host if allow_local else check_address(host, port), port), *args, **kwargs)

    class Http(http.client.HTTPConnection):
        def __init__(self, *a, **k):
            super().__init__(*a, **k)
            self._create_connection = connect

    class Https(http.client.HTTPSConnection):
        def __init__(self, *a, **k):
            super().__init__(*a, **k)
            self._create_connection = connect

    class HttpHandler(urllib.request.HTTPHandler):
        def http_open(self, req):
            return self.do_open(Http, req)

    class HttpsHandler(urllib.request.HTTPSHandler):
        def https_open(self, req):
            return self.do_open(Https, req, context=self._context)

    # No proxy and no ftp or file handlers: only checked http and https connections.
    o = urllib.request.OpenerDirector()
    for h in (HttpHandler, HttpsHandler, urllib.request.HTTPRedirectHandler, urllib.request.HTTPErrorProcessor,
              urllib.request.HTTPDefaultErrorHandler, urllib.request.UnknownHandler):
        o.add_handler(h())
    return o


def get(url, limit=20_000_000, allow_local=False):
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (page-copy-check)"})
    with opener(allow_local).open(req, timeout=30) as r:
        data = r.read(limit + 1)
        if len(data) > limit:
            raise ValueError("response is too large")
        return data, r.headers.get_content_charset() or "utf-8"


def setup():
    CACHE.mkdir(parents=True, exist_ok=True)
    for (url, digest), kind in ((FONT, "font"), (WHEEL, "wheel")):
        data, _ = get(url)
        if hashlib.sha256(data).hexdigest() != digest:
            sys.exit(f"Refused: {kind} does not match the pinned hash")
        if kind == "font":
            (CACHE / "SlopSans.ttf").write_bytes(data)
        else:
            zipfile.ZipFile(io.BytesIO(data)).extractall(CACHE / "lib")
    print(f"Ready in {CACHE}")


def load_font():
    """Return a function text -> flagged phrases, or None when setup has not run."""
    if not (CACHE / "SlopSans.ttf").is_file():
        return None
    sys.path.insert(0, str(CACHE / "lib"))
    try:
        import uharfbuzz as hb
    except ImportError:
        return None
    font = hb.Font(hb.Face(hb.Blob.from_file_path(str(CACHE / "SlopSans.ttf"))))

    def check(text):
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(font, buf, {"calt": True, "kern": False, "liga": False})
        on = {g.cluster for g in buf.glyph_infos if font.glyph_to_string(g.codepoint).endswith(".flag")}
        out, start = [], None
        for i in range(len(text) + 1):
            if i in on and start is None:
                start = i
            elif i not in on and start is not None:
                out.append(text[start:i].strip())
                start = None
        return [s for s in out if s]
    return check


class Page(html.parser.HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.items, self.stack, self.buf = [], [], []
        self.lang, self.meta, self.no_alt = "", None, 0

    def flush(self):
        text = " ".join("".join(self.buf).split())
        self.buf = []
        if not text:
            return
        role, href = "text", None
        for tag, attrs in reversed(self.stack):
            if tag in BLOCK:
                role, href = tag, attrs.get("href")
                break
        self.items.append({"role": role, "text": text, "href": href})

    def handle_starttag(self, tag, attrs):
        a = {k: v or "" for k, v in attrs}
        if tag in BREAKS or tag == "br":
            # Keep a link inside a sentence in that sentence, so phrases stay whole.
            if tag != "a" or not "".join(self.buf).strip():
                self.flush()
        if tag == "html":
            self.lang = a.get("lang", "")
        if tag == "meta" and a.get("name", "").lower() == "description":
            self.meta = a.get("content", "").strip()
            if self.meta:
                self.items.append({"role": "meta description", "text": self.meta, "href": None})
        if tag == "img" and "alt" not in a:
            self.no_alt += 1
        for key in ("alt", "placeholder", "aria-label", "title"):
            if a.get(key, "").strip():
                self.items.append({"role": key, "text": " ".join(a[key].split()), "href": None})
        if tag not in VOID:
            self.stack.append((tag, a))

    def handle_endtag(self, tag):
        if tag in BREAKS:
            text = "".join(self.buf).strip()
            parent = next((t for t, _ in reversed(self.stack[:-1]) if t in BLOCK), None)
            if tag != "a" or parent not in ("p", "li", "td", "dd", "blockquote", "figcaption") or not text:
                self.flush()
        for i in range(len(self.stack) - 1, -1, -1):
            if self.stack[i][0] == tag:
                del self.stack[i:]
                break

    def handle_data(self, data):
        if not any(t in SKIP or "hidden" in a or a.get("aria-hidden") == "true" for t, a in self.stack):
            self.buf.append(data)


def read(source, allow_local=False):
    if re.match(r"https?://", source):
        data, enc = get(source, allow_local=allow_local)
        return data.decode(enc, "replace"), True
    raw = sys.stdin.read() if source == "-" else pathlib.Path(source).read_text("utf-8", "replace")
    return raw, bool(re.search(r"<(?:!doctype|html|body|div|p|h1)\b", raw, re.I))


def analyse(raw, is_html, phrase_check):
    page = Page()
    if is_html:
        page.feed(raw)
        page.close()
        page.flush()
        items = page.items
    else:
        blocks = re.split(r"\n\s*\n", re.sub(r"```.*?```", "", raw, flags=re.S))
        items = [{"role": "text", "text": " ".join(b.split()), "href": None} for b in blocks if b.strip()]
    found, seen, targets = [], set(), {}
    for it in items:
        text, role = it["text"], it["role"]
        if role in ("a", "button"):
            low = text.lower().strip(" .!>\u2192\u203a\u00bb")
            if low in VAGUE:
                found.append(("vague label", role, text))
            if role == "a" and it["href"]:
                targets.setdefault(low, set()).add(it["href"])
        if (role, text) in seen:
            continue
        seen.add((role, text))
        if re.search("[\u2013\u2014]", text):
            found.append(("dash", role, text))
        if phrase_check:
            found += [("cliche", role, f"{hit}  <<  {text}") for hit in phrase_check(text)]
    found += [("same label, different links", "a", f"{k} ({len(v)} targets)") for k, v in targets.items() if len(v) > 1]
    if is_html:
        h1 = len({i["text"] for i in items if i["role"] == "h1"})
        if h1 != 1:
            found.append(("structure", "page", f"{h1} h1 headings"))
        if not any(i["role"] == "title" for i in items):
            found.append(("structure", "page", "no title"))
        if not page.meta:
            found.append(("structure", "page", "no meta description"))
        if not page.lang:
            found.append(("structure", "page", "no lang on <html>"))
        if page.no_alt:
            found.append(("structure", "page", f"{page.no_alt} images without alt attribute"))
    return items, found, page.lang


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("source", help="URL, file, - for stdin, or the word setup")
    ap.add_argument("--strings", action="store_true", help="also print every visible string")
    ap.add_argument("--text", action="store_true", help="print only the strings, one per line, for another checker")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--allow-local", action="store_true", help="also read a page on this computer or your own network")
    args = ap.parse_args()
    if args.source == "setup":
        return setup()
    check = load_font()
    try:
        raw, is_html = read(args.source, args.allow_local)
    except (OSError, ValueError) as e:
        sys.exit(f"Could not read the page: {getattr(e, 'reason', None) or e}")
    items, found, lang = analyse(raw, is_html, check)
    if args.text:
        print("\n".join(dict.fromkeys(i["text"] for i in items)))
        return
    if args.json:
        print(json.dumps({"lang": lang, "cliche_check": bool(check), "strings": items, "findings": found}, ensure_ascii=False, indent=1))
        return
    words = sum(len(i["text"].split()) for i in items)
    print(f"{len(items)} strings, {words} words, lang={lang or 'unknown'}")
    if not check:
        print("NOTE: cliche check skipped. Run: page_copy.py setup")
    elif not lang.lower().startswith("en"):
        print("NOTE: the cliche check only knows English.")
    if is_html and words < 40:
        print("NOTE: very little text. The page may be built by JavaScript: save the rendered HTML and check that.")
    if args.strings:
        for i in items:
            print(f"  [{i['role']}] {i['text']}")
    print(f"{len(found)} findings (cues to look at, not errors)")
    for kind, role, text in found:
        print(f"  {kind} | {role} | {text[:220]}")


if __name__ == "__main__":
    main()
~~~~~

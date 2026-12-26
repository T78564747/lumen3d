"""Fetch Wikipedia articles (CC BY-SA 4.0) at a fixed revision and convert their wikitext to Markdown.

Usage: python3 -I corpus/tools/fetch_wikipedia.py OUT_DIR "Title" ["Title@REVID" ...]  (@REVID pins an exact revision)
Keeps headings, paragraphs, lists and <math> (as $...$ / $$...$$); drops templates, references, tables,
files and HTML. Prints one JSON line per article: file, title, revision id, URL.
"""
import json, re, subprocess, sys, time, urllib.parse

API = "https://en.wikipedia.org/w/api.php"
UA = "lumen3d-corpus-builder/0.1"


def fetch(title):
    name, _, rev = title.partition("@")
    params = {"action": "parse", "prop": "wikitext|revid", "format": "json", "formatversion": 2}
    params.update({"oldid": rev} if rev else {"page": name, "redirects": 1})
    q = urllib.parse.urlencode(params)
    # curl uses the system certificate store (this Python may have none).
    # Polite: 1.5 s between requests, curl retries dropped connections.
    time.sleep(1.5)
    out = subprocess.run(["curl", "-sSf", "--retry", "4", "--retry-delay", "5", "--retry-all-errors", "--max-time", "60", "-A", UA, f"{API}?{q}"], capture_output=True, check=True).stdout
    p = json.loads(out)["parse"]
    return p["title"], p["revid"], p["wikitext"]


def strip_nested(text, open_, close):
    out, depth, i = [], 0, 0
    while i < len(text):
        if text.startswith(open_, i): depth += 1; i += len(open_); continue
        if depth and text.startswith(close, i): depth -= 1; i += len(close); continue
        if not depth: out.append(text[i])
        i += 1
    return "".join(out)


def to_markdown(title, wt):
    maths = []
    def keep_math(m):
        maths.append(m.group(1).strip()); return f"\x00{len(maths) - 1}\x00"
    wt = re.sub(r"<math[^>]*>(.*?)</math>", keep_math, wt, flags=re.S)
    wt = re.sub(r"<!--.*?-->", "", wt, flags=re.S)
    wt = re.sub(r"<ref[^>/]*/>", "", wt)
    wt = re.sub(r"<ref[^>]*>.*?</ref>", "", wt, flags=re.S)
    wt = strip_nested(wt, "{{", "}}")
    wt = strip_nested(wt, "{|", "|}")  # tables
    wt = re.sub(r"\[\[(?:File|Image|Category):[^\[\]]*(?:\[\[[^\]]*\]\][^\[\]]*)*\]\]", "", wt)
    wt = re.sub(r"\[\[([^|\]]*)\|([^\]]*)\]\]", r"\2", wt)
    wt = re.sub(r"\[\[([^\]]*)\]\]", r"\1", wt)
    wt = re.sub(r"\[https?://\S+ ([^\]]*)\]", r"\1", wt)
    wt = re.sub(r"\[https?://\S+\]", "", wt)
    wt = re.sub(r"<[^>]+>", "", wt)
    lines = []
    for line in wt.splitlines():
        s = line.strip()
        if s.lower().rstrip("= ").lstrip("= ") in ("see also", "references", "notes", "further reading", "external links", "sources", "citations", "bibliography"):
            break  # back matter
        m = re.match(r"^(=+)\s*(.*?)\s*=+$", s)
        if m: lines.append("#" * min(len(m.group(1)), 6) + " " + m.group(2)); continue
        display = re.match(r"^:+\s*\x00(\d+)\x00\s*[,.;]?\s*$", s)
        if display: lines.append(f"$$\n{maths[int(display.group(1))]}\n$$"); continue
        s = re.sub(r"^:+\s*", "", s)
        s = re.sub(r"^[*#]+\s*", "- ", s)  # list items, before bold/italic quotes become asterisks
        lines.append(s.replace("'''", "**").replace("''", "*"))
    md = "\n".join(lines)
    md = re.sub(r"\x00(\d+)\x00", lambda m: f"${maths[int(m.group(1))]}$", md)
    md = re.sub(r"\n{3,}", "\n\n", md).strip()
    return f"# {title}\n\n{md}\n"


if __name__ == "__main__":
    out, seen = sys.argv[1], set()
    for t in sys.argv[2:]:
        try:
            title, rev, wt = fetch(t)
        except (KeyError, subprocess.CalledProcessError) as e:
            print(f"skipped {t!r}: {e!r}", file=sys.stderr); continue
        if title in seen:
            print(f"skipped {t!r}: redirects to {title!r}, already fetched", file=sys.stderr); continue
        seen.add(title)
        name = re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-") + ".md"
        with open(f"{out}/{name}", "w", encoding="utf-8") as f: f.write(to_markdown(title, wt))
        print(json.dumps({"file": name, "title": title, "revid": rev, "url": f"https://en.wikipedia.org/w/index.php?title={urllib.parse.quote(title.replace(' ', '_'))}&oldid={rev}"}))

"""Fetches the fixed ASU corpus the stub Platform searches: Wikipedia articles as plain text, pinned by revision id."""

# why save wikipedia pages instead of searching the web live? because the web changes. if a page
# changes between two runs, i cant tell if the model got better or the page did. so freeze the
# pages, and note the revision id of each one so anyone can get the same text.

import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

API = "https://en.wikipedia.org/w/api.php"
UA = "sparky-bench/1.0 (benchmark corpus fetch)"
TITLES = [
    "Arizona State University",
    "Arizona State University Tempe campus",
    "Arizona State University Polytechnic campus",
    "Arizona State University Downtown Phoenix campus",
    "Arizona State University West Valley campus",
    "Barrett, The Honors College",
    "Ira A. Fulton Schools of Engineering",
    "W. P. Carey School of Business",
    "Walter Cronkite School of Journalism and Mass Communication",
    "Sandra Day O'Connor College of Law",
    "Herberger Institute for Design and the Arts",
    "Hayden Library (Arizona State University)",
    "Mountain America Stadium",
    "Desert Financial Arena",
    "Arizona State Sun Devils",
    "Sparky the Sun Devil",
    "Michael M. Crow",
    "Gammage Memorial Auditorium",
    "ASU Gammage",
    "Thunderbird School of Global Management",
    "Biodesign Institute",
    "Tempe, Arizona",
    "Valley Metro Rail",
    "Mullett Arena",
    "Arizona State Sun Devils football",
    "Arizona State Sun Devils men's basketball",
    "Edson College of Nursing and Health Innovation",
    "ASU Prep Digital",
    "Fight Song (Arizona State University)",
    "Old Main (Arizona State University)",
]


def fetch(title: str) -> dict:
    q = {
        "action": "query", "format": "json", "formatversion": "2", "redirects": "1",
        "prop": "extracts|revisions|info", "explaintext": "1", "rvprop": "ids|timestamp",
        "inprop": "url", "titles": title,
    }
    req = urllib.request.Request(API + "?" + urllib.parse.urlencode(q), headers={"User-Agent": UA})
    # 429 = "slow down". so wait longer each time, and the 0 at the end means that was the last
    # try.
    for wait in (5, 15, 45, 0):
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                page = json.load(r)["query"]["pages"][0]
            break
        except urllib.error.HTTPError as e:
            if e.code != 429 or not wait:
                raise
            time.sleep(wait)
    if "missing" in page:
        raise LookupError(title)
    rev = page["revisions"][0]
    return {
        "title": page["title"], "url": page["fullurl"], "revid": rev["revid"],
        "fetched_at": rev["timestamp"].rstrip("Z"), "text": page["extract"],
    }


def main() -> None:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent / "corpus" / "pages.jsonl")
    pages, seen = [], set()
    for t in TITLES:
        try:
            p = fetch(t)
        except LookupError:
            print(f"missing: {t}", file=sys.stderr)
            continue
        if p["title"] in seen:
            continue
        seen.add(p["title"])
        time.sleep(2)
        pages.append(p)
        print(f"{p['title']}: {len(p['text'])} chars, rev {p['revid']}", file=sys.stderr)
    out.write_text("".join(json.dumps(p) + "\n" for p in pages))


if __name__ == "__main__":
    main()

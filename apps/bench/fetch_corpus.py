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

from common import CORPUS

API = "https://en.wikipedia.org/w/api.php"
USER_AGENT = "sparky-bench/1.0 (benchmark corpus fetch)"
REQUEST_TIMEOUT_SECS = 30
# 429 = "slow down". so wait longer each time.
RETRY_WAITS_SECS = (5, 15, 45)
PAUSE_SECS = 2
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


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else CORPUS
    # by title, because two of our names can lead to the same article.
    pages = {}
    for title in TITLES:
        page = fetch_page(title)
        if page is None:
            print(f"missing: {title}", file=sys.stderr)
        elif page["title"] not in pages:
            pages[page["title"]] = page
            print(f"{page['title']}: {len(page['text'])} chars, rev {page['revid']}", file=sys.stderr)
            time.sleep(PAUSE_SECS)
    out.write_text("".join(json.dumps(page) + "\n" for page in pages.values()))


def fetch_page(title):
    """The article as plain text with its revision id, or None when Wikipedia has none by that name."""
    page = query_api({
        "action": "query",
        "format": "json",
        "formatversion": "2",
        "redirects": "1",
        "prop": "extracts|revisions|info",
        "explaintext": "1",
        "rvprop": "ids|timestamp",
        "inprop": "url",
        "titles": title,
    })["query"]["pages"][0]
    if "missing" in page:
        return None
    revision = page["revisions"][0]
    return {
        "title": page["title"],
        "url": page["fullurl"],
        "revid": revision["revid"],
        "fetched_at": revision["timestamp"].rstrip("Z"),
        "text": page["extract"],
    }


def query_api(params):
    url = API + "?" + urllib.parse.urlencode(params)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    for wait_secs in RETRY_WAITS_SECS:
        try:
            return get_json(request)
        except urllib.error.HTTPError as error:
            if error.code != 429:
                raise
            time.sleep(wait_secs)
    # the last try. a 429 is an error like any other now.
    return get_json(request)


def get_json(request):
    with urllib.request.urlopen(request, timeout=REQUEST_TIMEOUT_SECS) as response:
        return json.load(response)


if __name__ == "__main__":
    main()

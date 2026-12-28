"""Keyword search over the frozen pages: Okapi BM25, k1 1.5, b 0.75."""

import math
import re
from collections import Counter

K1 = 1.5
B = 0.75
#: A passage is closed at the first paragraph break after this many characters.
PASSAGE_CHARS = 700
WORD = re.compile(r"[a-z0-9]+")
# words that are in every passage tell us nothing. "asu" is in all of them, so matching on it
# helps nobody.
STOP_WORDS = set("the a an of and or in on at to for is are was were be by with as from that this it its what when "
                 "where who which how does do did can i my me you your asu arizona state university".split())


# bm25 is the classic keyword search, and the idea is simple. a passage scores higher when:
# 1. it has your words, but the 10th time a word shows up counts way less than the 1st
# 2. those words are rare. "mullett" narrows it down, "campus" doesnt
# 3. its short. one hit in 50 words means more than one hit in 5000
#
# K1 is how fast point 1 flattens out, B is how much point 3 matters. no embeddings, no gpu.
class Bm25:
    """An index over the passages of every page."""

    def __init__(self, pages):
        self.passages = [(page, text) for page in pages for text in cut_passages(page["text"])]
        # for every passage: word -> how often its in there. the title counts as part of the text.
        self.word_counts = [Counter(split_words(f"{page['title']} {text}")) for page, text in self.passages]
        self.lengths = [counts.total() for counts in self.word_counts]
        self.average_length = sum(self.lengths) / len(self.lengths)
        self.rarity = self.rate_words()

    def rate_words(self):
        """word -> how much a hit on it says (the idf). High for a word that only few passages have."""
        total = len(self.passages)
        passages_with = Counter(word for counts in self.word_counts for word in counts)
        return {
            word: math.log(1 + (total - count + 0.5) / (count + 0.5)) for word, count in passages_with.items()
        }

    def search(self, query, limit):
        """The best passages as (score, page, text), best first."""
        words = split_words(query)
        scores = [(self.score(index, words), index) for index in range(len(self.passages))]
        hits = sorted((hit for hit in scores if hit[0] > 0), reverse=True)
        return [(score, *self.passages[index]) for score, index in hits[:limit]]

    def score(self, index, words):
        """How well one passage fits the words of a query. 0 when it has none of them."""
        counts = self.word_counts[index]
        length_penalty = 1 - B + B * self.lengths[index] / self.average_length
        score = 0.0
        for word in words:
            count = counts[word]
            if count:
                score += self.rarity[word] * count * (K1 + 1) / (count + K1 * length_penalty)
        return score


def cut_passages(text):
    """The text in pieces of about PASSAGE_CHARS, cut between paragraphs. Headings stay with what follows."""
    passages, lines = [], []
    for paragraph in text.split("\n"):
        paragraph = paragraph.strip()
        if paragraph.startswith("=="):
            lines.append(paragraph.strip("= ") + ":")
        elif paragraph:
            lines.append(paragraph)
            if len("\n".join(lines)) >= PASSAGE_CHARS:
                passages.append("\n".join(lines))
                lines = []
    if lines:
        passages.append("\n".join(lines))
    return passages


def split_words(text):
    return [word for word in WORD.findall(text.lower()) if word not in STOP_WORDS]

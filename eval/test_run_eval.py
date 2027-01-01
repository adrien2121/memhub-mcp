import unittest
from contextlib import redirect_stdout
from io import StringIO

from run_eval import baseline_gate, query_result


class StrictGateTests(unittest.TestCase):
    def setUp(self):
        # Given two scored queries with an unjudged second hit.
        self.response = dict(keyword_only=False, pending_embeddings=0, failed_embeddings=0,
                             hits=[dict(note_id=1, rank=1, title="A", body="first", version=1),
                                   dict(note_id=2, rank=2, title="B", body="second", version=1)])
        self.rows = [self.result("q1"), self.result("q2")]

    def result(self, qid):
        return query_result(dict(id=qid, kind="agent"), self.response, {1: "a", 2: "b"}, {"a": 2})

    def gate(self, baseline):
        with redirect_stdout(StringIO()):
            return baseline_gate(self.rows, baseline)

    def test_equal_queries(self):
        # When only query order differs, then exact equality passes.
        self.assertEqual(self.gate(self.rows[::-1]), 0)

    def test_single_regression(self):
        # When one query changes, then any metric or ordered hit difference fails.
        a, b = self.rows
        hits = a["hits"]
        for field in ("ndcg10", "recall10", "mrr10"):
            with self.subTest(field=field):
                self.assertEqual(self.gate([dict(a, **{field: 0.5}), b]), 1)
        for changed in (hits[::-1], hits[:1], [hits[0], dict(hits[1], rank=3)]):
            self.assertEqual(self.gate([dict(a, hits=changed), b]), 1)
        for field, value in (("title", "changed"), ("body", "different"), ("version", 2)):
            with self.subTest(field=field):
                hit = self.response["hits"][1]
                old, hit[field] = hit[field], value
                self.assertEqual(self.gate([self.result("q1"), b]), 1)
                hit[field] = old

    def test_incomplete_or_duplicate_queries(self):
        # When IDs are missing, unexpected or repeated, then fail closed.
        a, b = self.rows
        for rows in ([a], [a, a, b], [a, dict(b, id="other")], [a, {}]):
            self.assertEqual(self.gate(rows), 1)

    def test_invalid_search(self):
        # When hybrid results are unavailable or malformed, then stop before recording them.
        for field, value in (("keyword_only", True), ("pending_embeddings", 1),
                             ("failed_embeddings", 1), ("hits", self.response["hits"] * 2)):
            with self.subTest(field=field), self.assertRaises(SystemExit):
                self.response[field] = value
                try:
                    self.result("q")
                finally:
                    self.response[field] = False if field == "keyword_only" else 0


class LegacyCorpusTests(unittest.TestCase):
    def test_full_legacy_fixture(self):
        import os
        import sqlite3
        import tempfile
        from pathlib import Path
        from run_eval import seed_corpus

        # Given a legacy body that new writes would reject.
        with tempfile.TemporaryDirectory() as tmp:
            db = Path(tmp) / "test.db"
            body = "🦀" * 151
            # When preparing a fresh benchmark store.
            ids = seed_corpus(dict(os.environ, MEMHUB_MCP_DB_PATH=str(db)),
                              [{"id": "a", "title": "legacy", "body": body}])
            # Then preserve the document and its corpus ID exactly.
            with sqlite3.connect(db) as conn:
                key, text = conn.execute("SELECT id, body FROM notes").fetchone()
            self.assertEqual((ids, text), ({key: "a"}, body))

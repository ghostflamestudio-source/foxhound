import random
import unittest
from range_model import MAX_ADDRESS, plan


class RangeModelTests(unittest.TestCase):
    def test_empty(self):
        self.assertEqual(plan([]), [])
        self.assertEqual(plan([(7, 7)]), [])

    def test_overlap_adjacent_and_order(self):
        self.assertEqual(plan([(8, 10), (1, 4), (3, 8)]), [(1, 10)])

    def test_sparse(self):
        self.assertEqual(plan([(0, 4), (100, 105)]), [(0, 4), (100, 105)])
        self.assertEqual(plan([(0, 4), (8, 10)], max_gap=4), [(0, 10)])

    def test_budget_joins_smallest_gap(self):
        self.assertEqual(plan([(0, 2), (10, 12), (15, 17)], max_pieces=2),
                         [(0, 2), (10, 17)])

    def test_limits(self):
        self.assertEqual(plan([(MAX_ADDRESS-2, MAX_ADDRESS)]),
                         [(MAX_ADDRESS-2, MAX_ADDRESS)])
        for invalid in [[(-1, 2)], [(4, 3)], [(0, MAX_ADDRESS+1)]]:
            with self.assertRaises(ValueError):
                plan(invalid)
        for options in [{'max_pieces': 0}, {'max_gap': -1}]:
            with self.assertRaises(ValueError):
                plan([], **options)

    def test_random_coverage_and_bounds(self):
        rng = random.Random(42)
        for _ in range(1000):
            ranges = [(a, a+rng.randrange(0, 25))
                      for a in (rng.randrange(0, 200) for _ in range(20))]
            limit = rng.randrange(1, 9)
            gap = rng.randrange(0, 10)
            out = plan(ranges, max_gap=gap, max_pieces=limit)
            self.assertLessEqual(len(out), limit)
            self.assertTrue(all(a < b for a, b in out))
            self.assertTrue(all(b < c for (_, b), (c, _) in zip(out, out[1:])))
            for a, b in ranges:
                if a < b:
                    self.assertTrue(any(x <= a and b <= y for x, y in out))
            self.assertEqual(out, plan(list(reversed(ranges)), max_gap=gap,
                                      max_pieces=limit))


if __name__ == '__main__':
    unittest.main()

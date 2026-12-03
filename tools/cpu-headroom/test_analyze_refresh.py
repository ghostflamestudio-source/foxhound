import unittest
from analyze_refresh import samples

class TestDiagnostics(unittest.TestCase):
    def test_actual_format(self):
        text="INFO refreshes in front of a submission's steps, per frame: 10 copies over spans of 100.0 MB in all; joined only within 64 KiB their ranges are 20.0 MB in 15 pieces"
        row=list(samples(text))[0]
        self.assertEqual(row['gap_pct'],80.)
        self.assertEqual(row['gap_mib'],80.)
        self.assertEqual(row['extra_pieces'],5)
        self.assertEqual(len(list(samples(text+'\n'+text))),2)
    def test_zero(self):
        text="refreshes in front of a submission's steps, per frame: 1 copies over spans of 0.0 MB in all; joined only within 64 KiB their ranges are 0.0 MB in 1 pieces"
        self.assertEqual(list(samples(text))[0]['gap_pct'],0.)
    def test_missing(self):
        self.assertEqual(list(samples('other diagnostic output')),[])

if __name__=='__main__': unittest.main()

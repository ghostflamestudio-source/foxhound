    use super::*;

    #[test]
    fn a_copy_that_continues_the_pending_one_joins_it_and_a_later_lists_counts() {
        let mut batch = Batch::default();
        assert!(!batch.join_copy((100, 200, 16)), "nothing pending");
        batch.list_number = 1;
        batch.copy = Some(((100, 200, 16), 1));
        assert!(batch.join_copy((116, 216, 32)));
        assert_eq!(batch.copy, Some(((100, 200, 48), 1)));
        let before = COPIES_JOINED_ACROSS.load(Ordering::Relaxed);
        batch.list_number = 2;
        assert!(batch.join_copy((148, 248, 8)));
        assert_eq!(batch.copy, Some(((100, 200, 56), 1)));
        assert!(COPIES_JOINED_ACROSS.load(Ordering::Relaxed) > before, "joined across lists, counted");
    }

    #[test]
    fn a_gap_or_an_overlap_keeps_the_pending_copy_as_it_is() {
        let mut batch = Batch { copy: Some(((100, 200, 16), 1)), ..Default::default() };
        assert!(!batch.join_copy((120, 220, 16)), "a gap");
        assert_eq!(batch.copy, Some(((100, 200, 16), 1)));
        // Contiguous, but the joined source and destination would overlap.
        let mut batch = Batch { copy: Some(((100, 110, 8), 1)), ..Default::default() };
        assert!(!batch.join_copy((108, 118, 8)), "an overlap");
        assert_eq!(batch.copy, Some(((100, 110, 8), 1)));
    }

    use super::same_shape;

    /// 16:9 on 16:9 screens, scaled or sold as such, takes no bars; 21:9 and
    /// 16:10 do.
    #[test]
    fn near_shapes_take_no_bars() {
        assert!(same_shape((2560, 1440), (3840, 2160)));
        assert!(same_shape((2560, 1440), (2194, 1234)));
        assert!(same_shape((2560, 1440), (1366, 768)));
        assert!(!same_shape((2560, 1440), (3440, 1440)));
        assert!(!same_shape((2560, 1440), (2560, 1600)));
        assert!(!same_shape((2560, 1440), (5120, 1440)));
    }

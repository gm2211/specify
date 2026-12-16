fn main() {
    for status in ["holds", "fails", "error", "timeout", "unavailable"] {
        for expect in ["holds", "fails"] {
            let actual = verdict::matches(status, expect);
            println!(r#"{{"requirement":"formal-check/Expected outcomes","input":{{"status":"{status}","expect":"{expect}"}},"actual":{actual}}}"#);
        }
    }
    for n in 0..=3 {
        for mask in 0..(1 << n) {
            let flags: Vec<_> = (0..n).map(|i| mask & (1 << i) != 0).collect();
            let actual = verdict::valid(&flags);
            println!(r#"{{"requirement":"formal-check/Report and exit status","input":{{"flags":{flags:?}}},"actual":{actual}}}"#);
        }
    }
}

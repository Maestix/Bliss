//! Public formatting helpers for Android callers.

pub use crate::labels::plural;

#[cfg(test)]
mod tests {
    use super::plural;

    #[test]
    fn russian_numbers_agree() {
        let s = |n| plural(n, "сервер", "сервера", "серверов");
        assert_eq!(s(1), "1 сервер");
        assert_eq!(s(3), "3 сервера");
        assert_eq!(s(5), "5 серверов");
        assert_eq!(s(11), "11 серверов");
        assert_eq!(s(21), "21 сервер");
        assert_eq!(s(112), "112 серверов");
    }
}

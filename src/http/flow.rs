use crate::script::NextRequest;

pub const MAX_STEPS: usize = 10_000;

pub fn next_index(names: &[String], current: usize, next: Option<&NextRequest>) -> Option<usize> {
    match next {
        None => (current + 1 < names.len()).then_some(current + 1),
        Some(NextRequest::Stop) => None,
        Some(NextRequest::Named(target)) => {
            names.iter().position(|name| name == target).or_else(|| {
                names
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(target))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_set_next_request() {
        let names: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert_eq!(next_index(&names, 0, None), Some(1));
        assert_eq!(next_index(&names, 2, None), None);
        assert_eq!(
            next_index(&names, 2, Some(&NextRequest::Named("a".into()))),
            Some(0)
        );
        assert_eq!(
            next_index(&names, 0, Some(&NextRequest::Named("missing".into()))),
            None
        );
        assert_eq!(next_index(&names, 0, Some(&NextRequest::Stop)), None);
    }
}

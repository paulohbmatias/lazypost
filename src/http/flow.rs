use crate::script::NextRequest;

pub const MAX_STEPS: usize = 10_000;

pub fn next_step(
    names: &[String],
    iterations: usize,
    current: (usize, usize),
    next: Option<&NextRequest>,
) -> Option<(usize, usize)> {
    let (iteration, index) = current;
    match next_index(names, index, next) {
        Some(index) => Some((iteration, index)),
        None => (iteration + 1 < iterations && !names.is_empty()).then_some((iteration + 1, 0)),
    }
}

fn next_index(names: &[String], current: usize, next: Option<&NextRequest>) -> Option<usize> {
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

    #[test]
    fn goes_through_every_iteration() {
        let names = vec!["a".to_string(), "b".to_string()];
        assert_eq!(next_step(&names, 2, (0, 0), None), Some((0, 1)));
        assert_eq!(next_step(&names, 2, (0, 1), None), Some((1, 0)));
        assert_eq!(
            next_step(&names, 2, (0, 0), Some(&NextRequest::Stop)),
            Some((1, 0))
        );
        assert_eq!(next_step(&names, 2, (1, 1), None), None);
    }
}

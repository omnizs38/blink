//! Instant calculator. A leading `=` forces evaluation; otherwise only expressions
//! that look like arithmetic are evaluated so app names are never mistaken for math.

pub fn evaluate(query: &str) -> Option<f64> {
    let query = query.trim();
    let (expression, forced) = match query.strip_prefix('=') {
        Some(rest) => (rest.trim(), true),
        None => (query, false),
    };
    if expression.is_empty() || (!forced && !looks_like_math(expression)) {
        return None;
    }
    meval::eval_str(expression).ok()
}

/// Rust's `f64` display already prints `32` for `32.0` and avoids trailing zeros.
pub fn format(value: f64) -> String {
    value.to_string()
}

fn looks_like_math(expression: &str) -> bool {
    let mut digit = false;
    let mut operator = false;
    for c in expression.chars() {
        match c {
            '0'..='9' | '.' => digit = true,
            '+' | '-' | '*' | '/' | '%' | '^' | '=' | '(' | ')' | ' ' | ',' => {
                operator |= c != ' ' && c != ','
            }
            c if c.is_alphabetic() => {}
            _ => return false,
        }
    }
    digit && operator
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_plain_arithmetic() {
        assert_eq!(evaluate("= 24 * 15"), Some(360.0));
        assert_eq!(evaluate("128 / 4"), Some(32.0));
        assert_eq!(evaluate("2 + 2 * 3"), Some(8.0));
    }

    #[test]
    fn forced_evaluation_allows_functions() {
        assert_eq!(evaluate("=sqrt(81)"), Some(9.0));
        assert_eq!(evaluate("= 2^10"), Some(1024.0));
    }

    #[test]
    fn does_not_mistake_app_names_for_math() {
        assert_eq!(evaluate("7-Zip File Manager"), None);
        assert_eq!(evaluate("notepad"), None);
        assert_eq!(evaluate("Visual Studio Code"), None);
        assert_eq!(evaluate("g rust"), None);
    }

    #[test]
    fn rejects_invalid_expressions() {
        assert_eq!(evaluate("="), None);
        assert_eq!(evaluate("= 1 / 0"), Some(f64::INFINITY));
        assert_eq!(evaluate("2 +"), None);
    }

    #[test]
    fn formats_without_trailing_zeroes() {
        assert_eq!(format(32.0), "32");
        assert_eq!(format(0.5), "0.5");
    }
}

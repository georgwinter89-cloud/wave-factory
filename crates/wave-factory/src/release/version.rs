//! Versions and their order.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// `major.minor.patch`, perhaps with `-pre.1`, ordered as semantic versions are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    pre: Vec<String>,
}

impl Version {
    pub fn is_pre(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl FromStr for Version {
    type Err = String;

    fn from_str(text: &str) -> Result<Version, String> {
        let wrong =
            || format!("the version {text:?}: want three numbers like 1.2.3, or 1.2.3-beta.1");
        let (core, pre) = text
            .split_once('-')
            .map_or((text, None), |(core, pre)| (core, Some(pre)));
        let number = |t: &str| {
            let plain = !t.is_empty()
                && t.bytes().all(|b| b.is_ascii_digit())
                && (t == "0" || !t.starts_with('0'));
            plain.then(|| t.parse::<u64>().ok()).flatten()
        };
        let numbers: Vec<u64> = core
            .split('.')
            .map(number)
            .collect::<Option<_>>()
            .ok_or_else(wrong)?;
        let numbers = numbers.try_into().map_err(|_| wrong())?;
        let pre: Vec<String> =
            pre.map_or(Vec::new(), |p| p.split('.').map(str::to_string).collect());
        let word = |w: &String| {
            let digits = w.bytes().all(|b| b.is_ascii_digit());
            !w.is_empty()
                && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && (!digits || number(w).is_some())
        };
        if pre.iter().all(word) {
            Ok(Version { numbers, pre })
        } else {
            Err(wrong())
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")?;
        if self.is_pre() {
            write!(f, "-{}", self.pre.join("."))
        } else {
            Ok(())
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Version) -> Ordering {
        // A pre-release comes before its release, and numbers in it before words.
        let word = |a: &String, b: &String| match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        };
        self.numbers
            .cmp(&other.numbers)
            .then_with(|| match (self.is_pre(), other.is_pre()) {
                (false, false) => Ordering::Equal,
                (false, true) => Ordering::Greater,
                (true, false) => Ordering::Less,
                (true, true) => {
                    let first = self
                        .pre
                        .iter()
                        .zip(&other.pre)
                        .map(|(a, b)| word(a, b))
                        .find(|o| o.is_ne());
                    first.unwrap_or_else(|| self.pre.len().cmp(&other.pre.len()))
                }
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Version) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn versions_are_ordered_as_semantic_ones() {
        let sorted = [
            "0.9.10",
            "1.0.0-1",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0",
            "1.0.1",
            "1.10.0",
            "2.0.0",
        ];
        for pair in sorted.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{pair:?}");
        }
        assert_eq!(v("1.2.3-rc.1").to_string(), "1.2.3-rc.1");
        for bad in [
            "1.2",
            "v1.2.3",
            "1.2.3.4",
            "01.2.3",
            "1.2.3-",
            "1.2.3-a..b",
            "1.2.3+x",
            "1.2.x",
            "",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
    }
}

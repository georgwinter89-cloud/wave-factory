//! How many agents a wave starts, so that the owner knows before saying go. The numbers follow SPEC.md 4.2 and 4.3:
//! an agent that only reads is started a second time when it is lost, a builder, integrator or fixer is not.

use crate::config::Size;

#[derive(Debug, PartialEq, Eq)]
pub struct Agents {
    pub least: usize,
    pub most: usize,
}

/// `lenses` are the project's own.
pub fn agents(size: Size, lanes: usize, lenses: usize) -> Agents {
    // Builder and one checker; at most the checker twice and a fixer.
    let short = Agents { least: 2, most: 4 };
    let (lane, join) = match size {
        Size::Small => (short, Agents { least: 0, most: 0 }),
        // Joining: scope, integrator, branch, checker; at most the three readers twice and a fixer.
        Size::Lean => (short, Agents { least: 4, most: 8 }),
        Size::Full => (
            {
                let checkers = 4 + lenses;
                // Scout, builder, checkers; at most the scout twice, the checkers and second looks twice, a fixer.
                Agents {
                    least: 2 + checkers,
                    most: 4 + 4 * checkers,
                }
            },
            // Scope, scout, integrator, four checkers, branch, two post checkers; at most the readers twice, second
            // looks by all six lenses twice and two fixers.
            Agents {
                least: 10,
                most: 33,
            },
        ),
    };
    Agents {
        least: lanes * lane.least + join.least,
        most: lanes * lane.most + join.most,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_count_as_the_spec_says() {
        assert_eq!(agents(Size::Small, 1, 0), Agents { least: 2, most: 4 });
        assert_eq!(agents(Size::Small, 1, 3), Agents { least: 2, most: 4 });
        assert_eq!(
            agents(Size::Lean, 3, 1),
            Agents {
                least: 10,
                most: 20
            }
        );
        assert_eq!(
            agents(Size::Full, 1, 0),
            Agents {
                least: 16,
                most: 53
            }
        );
        assert_eq!(
            agents(Size::Full, 3, 1),
            Agents {
                least: 31,
                most: 105
            }
        );
    }
}

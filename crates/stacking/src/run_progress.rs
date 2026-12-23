//! Swift: `RunProgress`. How far a run is, from what its steps reported (`StackingEvent::Progress`: frames completed out of
//! the total). Pure math that the Stack step's bars and the step bar's progress ring read.

use std::collections::BTreeMap;

pub struct RunProgress;

impl RunProgress {
    /// How far one step is, 0...1. A step that has not reported, or reports no total, is at 0; more completed than the total is 1.
    pub fn share(completed: usize, total: usize) -> f64 {
        if total == 0 {
            return 0.0;
        }
        (completed as f64 / total as f64).clamp(0.0, 1.0)
    }

    /// The mean of the shares over `steps`: a step that has not reported yet counts as 0, so the value only grows while the list
    /// of steps stands. Names in `progress` that are not in `steps` are ignored; no steps is 0.
    pub fn overall(steps: &[String], progress: &BTreeMap<String, (usize, usize)>) -> f64 {
        if steps.is_empty() {
            return 0.0;
        }
        let total: f64 = steps
            .iter()
            .map(|name| {
                progress
                    .get(name)
                    .map_or(0.0, |&(completed, total)| Self::share(completed, total))
            })
            .sum();
        total / steps.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(entries: &[(&str, (usize, usize))]) -> BTreeMap<String, (usize, usize)> {
        entries
            .iter()
            .map(|(name, value)| (name.to_string(), *value))
            .collect()
    }

    fn names(steps: &[&str]) -> Vec<String> {
        steps.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_step_is_as_far_as_its_completed_share() {
        assert_eq!(RunProgress::share(0, 10), 0.0);
        assert_eq!(RunProgress::share(5, 10), 0.5);
        assert_eq!(RunProgress::share(10, 10), 1.0);
    }

    #[test]
    fn a_step_without_a_total_is_at_zero() {
        assert_eq!(RunProgress::share(0, 0), 0.0);
        assert_eq!(RunProgress::share(3, 0), 0.0);
    }

    #[test]
    fn a_step_never_goes_beyond_its_bounds() {
        assert_eq!(RunProgress::share(12, 10), 1.0);
    }

    #[test]
    fn the_run_is_the_mean_of_its_steps() {
        let steps = names(&["Calibrate", "Align", "Integrate", "Done"]);
        let progress = progress(&[
            ("Calibrate", (10, 10)),
            ("Align", (5, 10)),
            ("Integrate", (0, 0)),
        ]);

        // 1 + 0.5 + 0 + 0 (the last has not reported) over four steps.
        assert_eq!(RunProgress::overall(&steps, &progress), 0.375);
    }

    #[test]
    fn a_step_that_has_not_reported_counts_as_zero() {
        assert_eq!(
            RunProgress::overall(&names(&["A", "B"]), &progress(&[])),
            0.0
        );
        assert_eq!(
            RunProgress::overall(&names(&["A", "B"]), &progress(&[("A", (4, 4))])),
            0.5
        );
    }

    #[test]
    fn a_run_without_steps_is_at_zero() {
        assert_eq!(RunProgress::overall(&[], &progress(&[])), 0.0);
        assert_eq!(RunProgress::overall(&[], &progress(&[("A", (4, 4))])), 0.0);
    }

    #[test]
    fn reports_of_steps_outside_the_list_are_ignored() {
        assert_eq!(
            RunProgress::overall(
                &names(&["A"]),
                &progress(&[("A", (1, 2)), ("Other", (9, 9))])
            ),
            0.5
        );
    }

    #[test]
    fn a_finished_run_is_at_one_and_overshoot_does_not_push_it_beyond() {
        let progress = progress(&[("A", (3, 3)), ("B", (7, 5))]);
        assert_eq!(RunProgress::overall(&names(&["A", "B"]), &progress), 1.0);
    }
}

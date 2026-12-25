//! Which sign-in page is up, and what each thing that happens to it leads to (#1175).
//!
//! The rules alone: one page at a time, each known by the job it belongs to and by a sheet
//! number of its own, so a late word about an old one never touches a newer one. Every method
//! runs on the UI thread and answers with the steps to take, in order; `platform/ios.rs` takes
//! them with UIKit. Android opens the browser and has no sheet to keep.

/// What the platform does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Show `url` in the system's sign-in sheet, as sheet `sheet`.
    SignInSheet { sheet: u64, url: String },
    /// Show `url` in a Safari sheet, as sheet `sheet`.
    SafariSheet { sheet: u64, url: String },
    /// Take sheet `sheet` down, and say `gone` once it is.
    Dismiss { sheet: u64 },
    /// Cancel the sign-in: nobody can finish it any more.
    Cancel { job: u64 },
    /// No sheet can show the page: cancel the sign-in, and say why.
    NoPage { job: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Page {
    job: u64,
    url: String,
    /// The provider has sent the person back: the core finishes without the page.
    answered: bool,
}

#[derive(Debug)]
struct Shown {
    page: Page,
    sheet: u64,
    /// In a Safari sheet, which has nothing to fall back to.
    safari: bool,
}

#[derive(Debug, Default)]
pub struct SignIn {
    shown: Option<Shown>,
    /// The sheet on its way down. Nothing is shown until it is gone.
    leaving: Option<u64>,
    /// The page that waits for it.
    next: Option<Page>,
    /// The last sheet number given out.
    sheets: u64,
}

impl SignIn {
    pub const fn new() -> Self {
        SignIn {
            shown: None,
            leaving: None,
            next: None,
            sheets: 0,
        }
    }

    /// `job`'s page is ready: it takes the place of whatever is up.
    pub fn open(&mut self, job: u64, url: String) -> Vec<Step> {
        let page = Page {
            job,
            url,
            answered: false,
        };
        let mut steps = self.leave();
        if self.leaving.is_some() {
            self.next = Some(page);
        } else {
            steps.push(self.show(page, false));
        }
        steps
    }

    /// The provider sent the person back to `job`: closing the page no longer cancels it.
    pub fn answered(&mut self, job: u64) {
        let shown = self.shown.as_mut().map(|s| &mut s.page);
        for page in shown.into_iter().chain(self.next.as_mut()) {
            if page.job == job {
                page.answered = true;
            }
        }
    }

    /// `job` has ended, connected or not: its page goes, and no other.
    pub fn close(&mut self, job: u64) -> Vec<Step> {
        if self.next.as_ref().is_some_and(|p| p.job == job) {
            self.next = None;
        }
        if self.shown.as_ref().is_some_and(|s| s.page.job == job) {
            self.leave()
        } else {
            Vec::new()
        }
    }

    /// Sheet `sheet` was closed by the person, or has finished being taken down.
    pub fn gone(&mut self, sheet: u64) -> Vec<Step> {
        if self.leaving == Some(sheet) {
            self.leaving = None;
            let next = self.next.take();
            return next.map(|p| self.show(p, false)).into_iter().collect();
        }
        match self.shown.take_if(|s| s.sheet == sheet) {
            Some(s) if !s.page.answered => vec![Step::Cancel { job: s.page.job }],
            _ => Vec::new(),
        }
    }

    /// Sheet `sheet` could not show its page. The sign-in sheet's page moves to a Safari
    /// sheet, and past that there is nowhere left to show it. Once the provider has answered
    /// there is nothing left to show.
    pub fn failed(&mut self, sheet: u64) -> Vec<Step> {
        if self.leaving == Some(sheet) {
            return self.gone(sheet);
        }
        match self.shown.take_if(|s| s.sheet == sheet) {
            Some(s) if s.page.answered => Vec::new(),
            Some(s) if s.safari => vec![Step::NoPage { job: s.page.job }],
            Some(s) => vec![self.show(s.page, true)],
            None => Vec::new(),
        }
    }

    /// Whether `sheet` is the one that should be up, asked just before it is presented.
    pub fn wants(&self, sheet: u64) -> bool {
        self.shown.as_ref().is_some_and(|s| s.sheet == sheet)
    }

    fn show(&mut self, page: Page, safari: bool) -> Step {
        self.sheets += 1;
        let (sheet, url) = (self.sheets, page.url.clone());
        self.shown = Some(Shown {
            page,
            sheet,
            safari,
        });
        if safari {
            Step::SafariSheet { sheet, url }
        } else {
            Step::SignInSheet { sheet, url }
        }
    }

    fn leave(&mut self) -> Vec<Step> {
        let Some(s) = self.shown.take() else {
            return Vec::new();
        };
        self.leaving = Some(s.sheet);
        vec![Step::Dismiss { sheet: s.sheet }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auth(sheet: u64, url: &str) -> Step {
        let url = url.into();
        Step::SignInSheet { sheet, url }
    }

    fn up() -> SignIn {
        let mut s = SignIn::new();
        assert_eq!(s.open(7, "a".into()), [auth(1, "a")]);
        s
    }

    #[test]
    fn closing_the_page_by_hand_cancels_its_job_once() {
        let mut s = up();
        assert_eq!(s.gone(1), [Step::Cancel { job: 7 }]);
        assert_eq!(s.gone(1), []);
        assert_eq!(s.close(7), []);
        assert_eq!(s.open(8, "b".into()), [auth(2, "b")]);
    }

    #[test]
    fn closing_the_page_after_the_provider_answered_cancels_nothing() {
        let mut s = up();
        s.answered(7);
        assert_eq!(s.gone(1), []);
    }

    #[test]
    fn another_jobs_answer_leaves_the_page_cancellable() {
        let mut s = up();
        s.answered(6);
        assert_eq!(s.gone(1), [Step::Cancel { job: 7 }]);
    }

    #[test]
    fn a_page_waits_for_the_old_one_to_be_gone() {
        let mut s = up();
        assert_eq!(s.open(8, "b".into()), [Step::Dismiss { sheet: 1 }]);
        assert!(!s.wants(1));
        // The old job's own end, late, touches nothing.
        assert_eq!(s.close(7), []);
        assert_eq!(s.gone(1), [auth(2, "b")]);
        assert!(s.wants(2));
        assert_eq!(s.gone(1), []);
        assert_eq!(s.close(7), []);
        assert!(s.wants(2));
    }

    #[test]
    fn a_waiting_page_whose_job_ends_is_never_shown() {
        let mut s = up();
        assert_eq!(s.close(7), [Step::Dismiss { sheet: 1 }]);
        assert_eq!(s.open(8, "b".into()), []);
        assert_eq!(s.open(9, "c".into()), []);
        assert_eq!(s.close(8), []);
        assert_eq!(s.close(9), []);
        assert_eq!(s.gone(1), []);
        assert_eq!(s.open(10, "d".into()), [auth(2, "d")]);
    }

    #[test]
    fn a_sign_in_sheet_that_fails_moves_to_safari_once() {
        let mut s = up();
        let url = "a".into();
        assert_eq!(s.failed(1), [Step::SafariSheet { sheet: 2, url }]);
        assert_eq!(s.failed(1), []);
        assert_eq!(s.gone(2), [Step::Cancel { job: 7 }]);
    }

    #[test]
    fn a_page_neither_sheet_can_show_ends_its_job() {
        let mut s = up();
        s.failed(1);
        assert_eq!(s.failed(2), [Step::NoPage { job: 7 }]);
        assert_eq!(s.failed(2), []);
        assert_eq!(s.gone(2), []);
        // The job's own end, after, finds nothing to take down.
        assert_eq!(s.close(7), []);
        assert_eq!(s.open(8, "b".into()), [auth(3, "b")]);
    }

    #[test]
    fn a_page_that_fails_after_the_provider_answered_ends_nothing() {
        let mut s = up();
        s.answered(7);
        assert_eq!(s.failed(1), []);
        let mut s = up();
        s.failed(1);
        s.answered(7);
        assert_eq!(s.failed(2), []);
    }

    #[test]
    fn a_sheet_that_fails_on_its_way_down_still_lets_the_next_one_up() {
        let mut s = up();
        s.open(8, "b".into());
        assert_eq!(s.failed(1), [auth(2, "b")]);
    }
}

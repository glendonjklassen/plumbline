use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::Measure;

pub struct MeasureMemo {
    font: u64,
    widths: HashMap<String, f32>,
}

impl MeasureMemo {
    pub const CAP: usize = 4096;

    pub fn new() -> MeasureMemo {
        MeasureMemo { font: 0, widths: HashMap::new() }
    }

    pub fn entries(&self) -> usize {
        self.widths.len()
    }

    fn retune(&mut self, font: u64) {
        if self.font != font {
            self.widths.clear();
            self.font = font;
        }
    }

    fn get(&self, font: u64, text: &str) -> Option<f32> {
        if self.font != font {
            return None;
        }
        self.widths.get(text).copied()
    }

    fn insert(&mut self, font: u64, text: &str, width: f32) {
        if self.font != font {
            return;
        }
        if self.widths.len() >= Self::CAP {
            self.widths.clear();
        }
        self.widths.insert(text.to_string(), width);
    }
}

impl Default for MeasureMemo {
    fn default() -> Self {
        MeasureMemo::new()
    }
}

pub struct Memoized<'a, M: Measure> {
    inner: &'a M,
    memo: &'a Mutex<MeasureMemo>,
    font: u64,
}

impl<'a, M: Measure> Memoized<'a, M> {
    pub fn new(memo: &'a Mutex<MeasureMemo>, font: u64, inner: &'a M) -> Memoized<'a, M> {
        lock(memo).retune(font);
        Memoized { inner, memo, font }
    }

    pub fn entries(&self) -> usize {
        lock(self.memo).entries()
    }
}

impl<M: Measure> Measure for Memoized<'_, M> {
    fn text_width(&self, text: &str) -> f32 {
        if let Some(w) = lock(self.memo).get(self.font, text) {
            return w;
        }
        let w = self.inner.text_width(text);
        lock(self.memo).insert(self.font, text, w);
        w
    }
}

fn lock(memo: &Mutex<MeasureMemo>) -> MutexGuard<'_, MeasureMemo> {
    memo.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout_chapter, LayoutConfig};
    use plumbline_core::corpus;
    use std::cell::Cell;

    struct Counting {
        char_w: f32,
        calls: Cell<usize>,
    }
    impl Counting {
        fn new(char_w: f32) -> Counting {
            Counting { char_w, calls: Cell::new(0) }
        }
    }
    impl Measure for Counting {
        fn text_width(&self, text: &str) -> f32 {
            self.calls.set(self.calls.get() + 1);
            text.chars().count() as f32 * self.char_w
        }
    }

    const SAMPLE: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0],["","beginning","",["H7225"],0],["","God","",["H430"],0]],"v":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","And","",[],0],["","the","",[],0],["","Spirit","",[],0],["","of","",[],0],["","God","",["H430"],0],["","moved",".",[],0]],"v":2}"#,
    );

    fn wide() -> LayoutConfig {
        LayoutConfig { width: 10_000.0, ..Default::default() }
    }

    #[test]
    fn a_repeated_run_of_text_is_measured_once() {
        let inner = Counting::new(10.0);
        let memo = Mutex::new(MeasureMemo::new());
        let m = Memoized::new(&memo, 1, &inner);

        assert_eq!(m.text_width("God"), 30.0);
        assert_eq!(m.text_width("God"), 30.0);
        assert_eq!(m.text_width("the"), 30.0);
        assert_eq!(m.text_width("God"), 30.0);

        assert_eq!(inner.calls.get(), 2, "only the two DISTINCT runs may cross");
        assert_eq!(m.entries(), 2);
    }

    #[test]
    fn a_second_layout_of_the_same_chapter_measures_nothing() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let verses = c.chapter_verses("Gen", 1);
        let inner = Counting::new(10.0);
        let memo = Mutex::new(MeasureMemo::new());
        let cfg = wide();

        let first = layout_chapter(verses, &Memoized::new(&memo, 7, &inner), &cfg);
        let cold = inner.calls.get();
        assert_eq!(cold, 10, "cold layout crosses once per DISTINCT run");

        let second = layout_chapter(verses, &Memoized::new(&memo, 7, &inner), &cfg);
        assert_eq!(inner.calls.get(), cold, "a re-layout must cross zero times");

        let boxes = |dl: &crate::DisplayList| -> Vec<(String, i32, i32, i32)> {
            dl.items.iter().map(|i| (i.text.clone(), i.x as i32, i.y as i32, i.w as i32)).collect()
        };
        assert_eq!(boxes(&first), boxes(&second));
        assert_eq!(first.height, second.height);
    }

    #[test]
    fn a_new_font_identity_never_reuses_an_old_width() {
        let memo = Mutex::new(MeasureMemo::new());

        let small = Counting::new(10.0);
        let m = Memoized::new(&memo, 1, &small);
        assert_eq!(m.text_width("God"), 30.0);
        assert_eq!(small.calls.get(), 1);

        let big = Counting::new(20.0);
        let m = Memoized::new(&memo, 2, &big);
        assert_eq!(m.entries(), 0, "retuning drops the old font's widths");
        assert_eq!(m.text_width("God"), 60.0, "the new font's width, not the old one");
        assert_eq!(big.calls.get(), 1);

        let m = Memoized::new(&memo, 1, &small);
        assert_eq!(m.text_width("God"), 30.0);
        assert_eq!(small.calls.get(), 2);
    }

    #[test]
    fn two_layouts_in_different_fonts_never_read_each_others_widths() {
        let memo = Mutex::new(MeasureMemo::new());
        let small = Counting::new(10.0);
        let big = Counting::new(20.0);

        let a = Memoized::new(&memo, 1, &small);
        assert_eq!(a.text_width("God"), 30.0);

        let b = Memoized::new(&memo, 2, &big);
        assert_eq!(b.text_width("God"), 60.0);

        assert_eq!(a.text_width("God"), 30.0, "a must not be handed b's width");
        assert_eq!(small.calls.get(), 2, "so it re-measures instead of hitting");

        assert_eq!(b.text_width("God"), 60.0, "b must not be handed a's width");
        assert_eq!(big.calls.get(), 1);
    }

    #[test]
    fn a_layout_longer_than_the_bound_stays_within_it() {
        let inner = Counting::new(3.0);
        let memo = Mutex::new(MeasureMemo::new());
        let m = Memoized::new(&memo, 1, &inner);
        for i in 0..(MeasureMemo::CAP + 500) {
            m.text_width(&format!("w{i}"));
        }
        assert!(m.entries() <= MeasureMemo::CAP, "the memo must stay bounded");
        assert!(m.entries() >= 500);
    }
}

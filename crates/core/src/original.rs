use crate::corpus::Token;
use crate::i18n::CorpusSpec;
use crate::reference::OT_NT_DIVIDE;

pub struct AlignmentSpec {
    pub file: &'static str,
    pub bible_file: &'static str,
    pub bible_tokenization: &'static str,
}

pub struct OriginalSpec {
    pub code: &'static str,
    pub corpus: CorpusSpec,
    pub alignments: &'static [AlignmentSpec],
    pub first_book: usize,
    pub books: usize,
    pub rtl: bool,
    pub romanise: fn(&Token) -> String,
}

pub const ORIGINALS: [OriginalSpec; 2] = [
    OriginalSpec {
        code: "grc",
        corpus: CorpusSpec { file: "tr1894.jsonl", tokenization: "tr1894-tok1", label: "Scrivener 1894" },
        alignments: &[AlignmentSpec {
            file: "tr1894-kjv1769.jsonl",
            bible_file: "kjv.jsonl",
            bible_tokenization: "kjv1769-tok2",
        }],
        first_book: OT_NT_DIVIDE,
        books: crate::canon::BOOKS.len() - OT_NT_DIVIDE,
        rtl: false,
        romanise: crate::greek::romanise_token,
    },
    OriginalSpec {
        code: "hbo",
        corpus: CorpusSpec { file: "wlc.jsonl", tokenization: "wlc-tok1", label: "Westminster Leningrad Codex" },
        alignments: &[AlignmentSpec {
            file: "wlc-kjv1769.jsonl",
            bible_file: "kjv.jsonl",
            bible_tokenization: "kjv1769-tok2",
        }],
        first_book: 0,
        books: OT_NT_DIVIDE,
        rtl: true,
        romanise: crate::hebrew::romanise_token,
    },
];

pub fn original(code: &str) -> Option<&'static OriginalSpec> {
    ORIGINALS.iter().find(|o| o.code == code)
}

pub fn for_tokenization(stamp: &str) -> Option<&'static OriginalSpec> {
    ORIGINALS.iter().find(|o| o.corpus.tokenization == stamp)
}

impl OriginalSpec {
    pub fn book_ids(&self) -> Vec<&'static str> {
        crate::canon::BOOKS[self.first_book..self.first_book + self.books].iter().map(|b| b.id).collect()
    }

    pub fn corpus_role(&self) -> String {
        format!("corpus:{}", self.code)
    }

    pub fn alignment_role(&self) -> String {
        format!("align:{}", self.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_book_of_the_canon_has_exactly_one_original_text() {
        for book in crate::canon::BOOKS.iter() {
            let holders = ORIGINALS.iter().filter(|o| o.book_ids().contains(&book.id)).count();
            assert_eq!(holders, 1, "{}", book.id);
        }
    }

    #[test]
    fn each_shipped_original_holds_the_books_its_row_names_and_no_others() {
        for o in &ORIGINALS {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").join(o.corpus.file);
            let Ok(corpus) = crate::corpus::load_corpus(&path) else {
                continue;
            };
            let mut held: Vec<&str> = Vec::new();
            for v in corpus.verses_iter() {
                if held.last() != Some(&v.book.as_str()) {
                    held.push(v.book.as_str());
                }
            }
            assert_eq!(held, o.book_ids(), "{}", o.code);
        }
    }
}

use crate::i18n::CorpusSpec;

pub struct AlignmentSpec {
    pub file: &'static str,
    pub bible_file: &'static str,
    pub bible_tokenization: &'static str,
}

pub struct OriginalSpec {
    pub code: &'static str,
    pub corpus: CorpusSpec,
    pub alignments: &'static [AlignmentSpec],
}

pub const ORIGINALS: [OriginalSpec; 1] = [OriginalSpec {
    code: "grc",
    corpus: CorpusSpec { file: "tr1894.jsonl", tokenization: "tr1894-tok1", label: "Scrivener 1894" },
    alignments: &[AlignmentSpec {
        file: "tr1894-kjv1769.jsonl",
        bible_file: "kjv.jsonl",
        bible_tokenization: "kjv1769-tok2",
    }],
}];

pub fn original(code: &str) -> Option<&'static OriginalSpec> {
    ORIGINALS.iter().find(|o| o.code == code)
}

impl OriginalSpec {
    pub fn corpus_role(&self) -> String {
        format!("corpus:{}", self.code)
    }

    pub fn alignment_role(&self) -> String {
        format!("align:{}", self.code)
    }
}

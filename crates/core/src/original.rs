use crate::i18n::CorpusSpec;

pub struct OriginalSpec {
    pub code: &'static str,
    pub corpus: CorpusSpec,
}

pub const ORIGINALS: [OriginalSpec; 1] = [OriginalSpec {
    code: "grc",
    corpus: CorpusSpec { file: "tr1894.jsonl", tokenization: "tr1894-tok1", label: "Scrivener 1894" },
}];

pub fn original(code: &str) -> Option<&'static OriginalSpec> {
    ORIGINALS.iter().find(|o| o.code == code)
}

impl OriginalSpec {
    pub fn corpus_role(&self) -> String {
        format!("corpus:{}", self.code)
    }
}

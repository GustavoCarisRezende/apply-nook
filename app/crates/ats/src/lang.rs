//! pt-BR / en-US detection by stopwords and diacritics.

use crate::text::{fold, words};
use crate::{Lang, LangDetection};

const PT_WORDS: &[&str] = &[
    "de", "da", "do", "das", "dos", "em", "para", "com", "que", "nao", "uma", "um", "os", "na", "nas", "nos", "e", "ou",
    "pelo", "pela", "ao", "aos", "se", "mais", "como", "sua", "seu", "voce", "nossa", "nosso", "sobre", "ser", "sao",
    "esta", "experiencia", "conhecimento", "desenvolvimento", "anos", "requisitos", "desejavel", "vaga", "equipe",
    "trabalho", "empresa", "atividades", "projetos", "tambem", "muito", "entre", "pessoas", "sistemas", "dados",
];
const EN_WORDS: &[&str] = &[
    "the", "and", "of", "to", "in", "with", "for", "is", "are", "you", "we", "our", "an", "or", "on", "at", "be",
    "will", "have", "has", "this", "that", "your", "from", "by", "experience", "knowledge", "years", "team", "work",
    "required", "requirements", "preferred", "skills", "strong", "ability", "about", "us", "role", "who", "what",
    "using", "building", "development", "plus", "it", "they", "their", "which", "into",
];

/// Minimum number of signal words for a confident decision.
const MIN_SIGNALS: usize = 4;
/// Share of signals one language needs to win.
const DOMINANCE: f32 = 0.7;

/// Detects whether a text is in Brazilian Portuguese or American English.
///
/// Counts language-specific function words and words with Portuguese
/// diacritics; technical terms (Spring Boot, Node.js) carry no weight, so an
/// English stack inside Portuguese prose is still `pt-BR`. Short or mixed
/// texts are `Undetermined`.
pub fn detect_language(text: &str) -> LangDetection {
    let lower = text.to_lowercase();
    let folded = fold(&lower);
    let mut pt = 0usize;
    let mut en = 0usize;
    for (orig, w) in words(&lower).iter().zip(words(&folded)) {
        if PT_WORDS.contains(&w) || orig.chars().any(|c| "ãõçáéíóúâêô".contains(c)) {
            pt += 1;
        } else if EN_WORDS.contains(&w) {
            en += 1;
        }
    }
    let total = pt + en;
    if total < MIN_SIGNALS {
        return LangDetection::Undetermined;
    }
    let share = pt as f32 / total as f32;
    if share >= DOMINANCE {
        LangDetection::Detected(Lang::PtBr)
    } else if share <= 1.0 - DOMINANCE {
        LangDetection::Detected(Lang::EnUs)
    } else {
        LangDetection::Undetermined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_portuguese_with_english_tech_terms() {
        let t = "Buscamos pessoa desenvolvedora com experiência em Spring Boot, Node.js e AWS para atuar no time de pagamentos.";
        assert_eq!(detect_language(t), LangDetection::Detected(Lang::PtBr));
    }

    #[test]
    fn detects_english() {
        let t = "We are looking for a backend engineer with strong experience in Java and the AWS ecosystem.";
        assert_eq!(detect_language(t), LangDetection::Detected(Lang::EnUs));
    }

    #[test]
    fn short_or_mixed_is_undetermined() {
        assert_eq!(detect_language("Java, Kotlin, AWS"), LangDetection::Undetermined);
        assert_eq!(detect_language("Senior Java developer - remoto"), LangDetection::Undetermined);
        let mixed = "We need experience with Java e conhecimento em SQL para the team and os dados";
        assert_eq!(detect_language(mixed), LangDetection::Undetermined);
    }
}

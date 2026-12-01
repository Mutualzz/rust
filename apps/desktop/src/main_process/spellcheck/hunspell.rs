use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;
use unicode_segmentation::UnicodeSegmentation;

use super::bdict;
use super::languages::{Dictionary, dictionary_for};

const DIRECTORY: &str = "Mutualzz/Dictionaries";
const CUSTOM_WORDS_FILE: &str = "Custom Dictionary.txt";
const MAX_DICTIONARY_BYTES: usize = 16 * 1024 * 1024;
const MAX_SUGGESTIONS: usize = 5;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);

pub struct Engine {
    dictionary: Dictionary,
    words: spellbook::Dictionary,
    custom_words: HashSet<String>,
}

impl Engine {
    pub fn new(dictionary: Dictionary, data: &[u8], custom_words: HashSet<String>) -> Option<Self> {
        let source = bdict::read(data)?;
        let words = spellbook::Dictionary::new(&source.aff, &source.dic)
            .inspect_err(|error| eprintln!("failed to read the spelling dictionary: {error}"))
            .ok()?;
        Some(Self {
            dictionary,
            words,
            custom_words,
        })
    }

    fn is_known(&self, word: &str) -> bool {
        self.custom_words.contains(word) || self.words.check(word)
    }

    fn is_correct(&self, word: &str) -> bool {
        if self.is_known(word) {
            return true;
        }
        let mut parts = word
            .split(|character: char| !self.dictionary.contains_letter(character))
            .filter(|part| !part.is_empty())
            .peekable();
        let is_contraction = word
            .chars()
            .any(|character| !self.dictionary.contains_letter(character));
        is_contraction && parts.peek().is_some() && parts.all(|part| self.is_known(part))
    }

    fn is_checkable(&self, word: &str) -> bool {
        let letters = |character: char| self.dictionary.contains_letter(character);
        word.chars().any(letters)
            && word
                .chars()
                .all(|character| letters(character) || is_contraction_mark(character))
    }

    pub fn check(&self, text: &str) -> Vec<Range<usize>> {
        text.unicode_word_indices()
            .filter(|(_start, word)| self.is_checkable(word) && !self.is_correct(&normalized(word)))
            .map(|(start, word)| start..start + word.len())
            .collect()
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        let mut suggestions = Vec::new();
        self.words.suggest(&normalized(word), &mut suggestions);
        suggestions.truncate(MAX_SUGGESTIONS);
        suggestions
    }
}

fn is_contraction_mark(character: char) -> bool {
    matches!(character, '\'' | '\u{2019}' | '\u{b7}' | '.' | ':')
}

fn normalized(word: &str) -> String {
    word.replace('\u{2019}', "'")
}

fn directory() -> Option<PathBuf> {
    dirs::data_dir().map(|directory| directory.join(DIRECTORY))
}

fn custom_words() -> HashSet<String> {
    directory()
        .and_then(|directory| std::fs::read_to_string(directory.join(CUSTOM_WORDS_FILE)).ok())
        .map(|words| words.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn download(url: &str) -> anyhow::Result<Vec<u8>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            tokio::time::timeout(
                DOWNLOAD_TIMEOUT,
                mutualzz_client::download::download_public(url, MAX_DICTIONARY_BYTES),
            )
            .await?
        })
}

fn load(dictionary: Dictionary) -> Option<Engine> {
    let directory = directory()?;
    let path = directory.join(dictionary.file_name());
    if let Ok(data) = std::fs::read(&path)
        && let Some(engine) = Engine::new(dictionary, &data, custom_words())
    {
        return Some(engine);
    }
    let data = download(&dictionary.url())
        .inspect_err(|error| eprintln!("failed to download the spelling dictionary: {error:#}"))
        .ok()?;
    let engine = Engine::new(dictionary, &data, custom_words())?;
    let partial = path.with_extension("partial");
    let saved = std::fs::create_dir_all(&directory)
        .and_then(|()| std::fs::write(&partial, &data))
        .and_then(|()| std::fs::rename(&partial, &path));
    if let Err(error) = saved {
        eprintln!("failed to keep the spelling dictionary: {error}");
    }
    Some(engine)
}

struct Spellchecker {
    engine: Mutex<Option<Engine>>,
    ready: Mutex<Option<UnboundedSender<()>>>,
    loading: OnceLock<()>,
}

static SPELLCHECKER: Spellchecker = Spellchecker {
    engine: Mutex::new(None),
    ready: Mutex::new(None),
    loading: OnceLock::new(),
};

pub fn notify_when_ready(sender: UnboundedSender<()>) {
    if let Ok(mut ready) = SPELLCHECKER.ready.lock() {
        *ready = Some(sender);
    }
}

fn start_loading() {
    SPELLCHECKER.loading.get_or_init(|| {
        let dictionary = dictionary_for(crate::i18n::system_language().as_deref());
        let _ = std::thread::Builder::new()
            .name("spelling-dictionary".to_owned())
            .spawn(move || {
                let Some(engine) = load(dictionary) else {
                    return;
                };
                if let Ok(mut slot) = SPELLCHECKER.engine.lock() {
                    *slot = Some(engine);
                }
                if let Ok(ready) = SPELLCHECKER.ready.lock()
                    && let Some(ready) = ready.as_ref()
                {
                    let _ = ready.send(());
                }
            });
    });
}

fn with_engine<Output: Default>(action: impl FnOnce(&mut Engine) -> Output) -> Output {
    start_loading();
    SPELLCHECKER
        .engine
        .lock()
        .ok()
        .and_then(|mut engine| engine.as_mut().map(action))
        .unwrap_or_default()
}

pub fn check(text: &str) -> Vec<Range<usize>> {
    with_engine(|engine| engine.check(text))
}

pub fn suggest(word: &str) -> Vec<String> {
    with_engine(|engine| engine.suggest(word))
}

pub fn add_to_dictionary(word: &str) {
    let word = normalized(word);
    let words = with_engine(|engine| {
        engine.custom_words.insert(word);
        let mut words: Vec<String> = engine.custom_words.iter().cloned().collect();
        words.sort();
        Some(words)
    });
    let (Some(words), Some(directory)) = (words, directory()) else {
        return;
    };
    let saved = std::fs::create_dir_all(&directory)
        .and_then(|()| std::fs::write(directory.join(CUSTOM_WORDS_FILE), words.join("\n")));
    if let Err(error) = saved {
        eprintln!("failed to save the custom dictionary: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine {
            dictionary: dictionary_for(Some("en_US")),
            words: spellbook::Dictionary::new(
                "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\nSFX S Y 1\nSFX S 0 s .\n",
                "5\nhello/S\nworld\ndon't\nrock\nroll\n",
            )
            .expect("dictionary"),
            custom_words: HashSet::from(["Mutualzz".to_owned()]),
        }
    }

    #[test]
    fn misspelled_words_are_reported_as_byte_ranges() {
        assert_eq!(engine().check("hello wrold"), vec![6..11]);
        assert_eq!(engine().check("héllo world"), vec![0..6]);
        assert!(engine().check("hellos Mutualzz Hello HELLO").is_empty());
    }

    #[test]
    fn contractions_and_curly_apostrophes_are_words() {
        assert!(engine().check("don't don\u{2019}t").is_empty());
        assert!(engine().check("rock'roll").is_empty());
        assert_eq!(engine().check("rock'rol"), vec![0..8]);
    }

    #[test]
    fn numbers_emoji_and_other_scripts_are_skipped() {
        assert!(
            engine()
                .check("2026 abc123 😀 привет こんにちは")
                .is_empty()
        );
    }

    #[test]
    fn suggestions_are_limited() {
        let suggestions = engine().suggest("helo");
        assert!(suggestions.contains(&"hello".to_owned()));
        assert!(suggestions.len() <= MAX_SUGGESTIONS);
    }
}

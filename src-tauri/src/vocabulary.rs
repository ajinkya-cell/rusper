use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabularyEntry {
    pub id: String,
    pub word: String,
    pub category: Option<String>,
    pub sounds_like: Option<String>,
    pub enabled: bool,
    /// Bias Whisper / the LLM toward this word, but never force-replace it in
    /// text. For words that are also ordinary English ("React", "Slack").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prompt_only: bool,
}

// ---------------------------------------------------------------------------
// Bundled packs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackEntry {
    pub word: String,
    #[serde(default)]
    pub sounds_like: Option<String>,
    #[serde(default)]
    pub prompt_only: bool,
}

/// A curated word list shipped with the app. Entry order is priority order:
/// the first entries are the ones most worth spending Whisper's prompt on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabPack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub entries: Vec<PackEntry>,
}

const PACK_SOURCES: &[&str] = &[
    include_str!("../packs/dev.json"),
    include_str!("../packs/devops.json"),
    include_str!("../packs/ai_ml.json"),
    include_str!("../packs/indian_names.json"),
    include_str!("../packs/daily_work.json"),
    include_str!("../packs/business.json"),
    include_str!("../packs/medical.json"),
    include_str!("../packs/legal.json"),
];

pub fn packs() -> &'static [VocabPack] {
    static PACKS: OnceLock<Vec<VocabPack>> = OnceLock::new();
    PACKS.get_or_init(|| {
        PACK_SOURCES
            .iter()
            .filter_map(|src| match serde_json::from_str::<VocabPack>(src) {
                Ok(pack) => Some(pack),
                Err(e) => {
                    eprintln!("Invalid bundled vocabulary pack: {}", e);
                    None
                }
            })
            .collect()
    })
}

fn find_pack(id: &str) -> Option<&'static VocabPack> {
    packs().iter().find(|p| p.id == id)
}

// ---------------------------------------------------------------------------
// Modes
// ---------------------------------------------------------------------------

pub const AUTO_MODE: &str = "auto";

/// A named combination of packs the user switches between.
#[derive(Debug, Clone, Serialize)]
pub struct VocabMode {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub packs: &'static [&'static str],
}

pub const MODES: &[VocabMode] = &[
    VocabMode {
        id: AUTO_MODE,
        name: "Auto",
        description: "Picks packs from the app you're dictating into.",
        packs: &[],
    },
    VocabMode {
        id: "coding",
        name: "Developer",
        description: "Code, DevOps and AI terms.",
        packs: &["dev", "devops", "ai_ml"],
    },
    VocabMode {
        id: "office",
        name: "Office",
        description: "Workplace apps, business terms and Indian names.",
        packs: &["daily_work", "business", "indian_names"],
    },
    VocabMode {
        id: "india",
        name: "Indian Names",
        description: "Indian names, places and everyday work terms.",
        packs: &["indian_names", "daily_work"],
    },
    VocabMode {
        id: "medical",
        name: "Medical",
        description: "Clinical terms and drug names.",
        packs: &["medical", "daily_work"],
    },
    VocabMode {
        id: "legal",
        name: "Legal",
        description: "Contract language and legal Latin.",
        packs: &["legal", "business", "daily_work"],
    },
    VocabMode {
        id: "none",
        name: "My Words Only",
        description: "No packs, just your own dictionary.",
        packs: &[],
    },
];

/// Which packs Auto mode turns on for each app category from `context.rs`.
#[derive(Debug, Clone, Serialize)]
pub struct AutoRule {
    pub category: &'static str,
    pub label: &'static str,
    pub packs: &'static [&'static str],
}

pub const AUTO_RULES: &[AutoRule] = &[
    AutoRule { category: "code", label: "Code editors", packs: &["dev", "devops", "ai_ml"] },
    AutoRule { category: "terminal", label: "Terminals", packs: &["dev", "devops", "ai_ml"] },
    AutoRule { category: "chat", label: "Chat apps", packs: &["daily_work", "indian_names", "dev"] },
    AutoRule { category: "email", label: "Email", packs: &["daily_work", "business", "indian_names"] },
    AutoRule { category: "document", label: "Documents", packs: &["daily_work", "business", "indian_names"] },
    AutoRule { category: "general", label: "Everything else", packs: &["daily_work", "indian_names"] },
];

fn auto_packs_for(category: Option<&str>) -> &'static [&'static str] {
    let category = category.unwrap_or("general");
    AUTO_RULES
        .iter()
        .find(|r| r.category == category)
        .or_else(|| AUTO_RULES.iter().find(|r| r.category == "general"))
        .map(|r| r.packs)
        .unwrap_or(&[])
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VocabSettings {
    #[serde(default = "default_mode")]
    pub mode: String,
    /// Packs that stay on in every mode, on top of the mode's own packs.
    #[serde(default)]
    pub extra_packs: Vec<String>,
}

fn default_mode() -> String {
    AUTO_MODE.to_string()
}

impl Default for VocabSettings {
    fn default() -> Self {
        Self { mode: default_mode(), extra_packs: Vec::new() }
    }
}

fn get_settings_file_path() -> PathBuf {
    crate::commands::get_config_dir().join("flow_dictate_vocab_settings.json")
}

pub fn get_vocab_settings() -> VocabSettings {
    let path = get_settings_file_path();
    match std::fs::read_to_string(&path) {
        Ok(data) => serde_json::from_str(&data).unwrap_or_default(),
        Err(_) => {
            // First run with packs: move old preset copies out of the user list.
            let settings = migrate_legacy_presets();
            let _ = save_vocab_settings(&settings);
            settings
        }
    }
}

pub fn save_vocab_settings(settings: &VocabSettings) -> Result<(), String> {
    if !MODES.iter().any(|m| m.id == settings.mode) {
        return Err(format!("Unknown vocabulary mode '{}'", settings.mode));
    }
    let cleaned = VocabSettings {
        mode: settings.mode.clone(),
        extra_packs: dedup_known_packs(settings.extra_packs.iter().map(String::as_str)),
    };
    let json = serde_json::to_string_pretty(&cleaned)
        .map_err(|e| format!("Failed to serialize vocabulary settings: {}", e))?;
    std::fs::write(get_settings_file_path(), json)
        .map_err(|e| format!("Failed to write vocabulary settings: {}", e))
}

fn dedup_known_packs<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.filter(|id| find_pack(id).is_some() && seen.insert(*id))
        .map(str::to_string)
        .collect()
}

/// Packs active for this mode and app category, in priority order: the mode's
/// packs first, then the always-on extras.
pub fn active_pack_ids(settings: &VocabSettings, category: Option<&str>) -> Vec<String> {
    let mode_packs: &[&str] = if settings.mode == AUTO_MODE {
        auto_packs_for(category)
    } else {
        MODES.iter().find(|m| m.id == settings.mode).map(|m| m.packs).unwrap_or(&[])
    };
    dedup_known_packs(
        mode_packs
            .iter()
            .copied()
            .chain(settings.extra_packs.iter().map(String::as_str)),
    )
}

/// Ids the pre-pack versions seeded into every user's dictionary.
const LEGACY_DEFAULT_IDS: &[&str] = &[
    "fastapi", "typescript", "postgresql", "kubernetes", "kubectl", "tailwind", "oauth2", "docker", "github",
];

/// Older versions copied presets and tech defaults into the user's own list.
/// Drop those copies (they now live in packs) and keep their packs always on,
/// so nothing the user relied on disappears. Disabled or edited entries stay.
fn migrate_legacy_presets() -> VocabSettings {
    let mut settings = VocabSettings::default();
    let Some(entries) = read_vocabulary_file() else {
        return settings;
    };

    let mut migrated_packs: Vec<&str> = Vec::new();
    let kept: Vec<VocabularyEntry> = entries
        .iter()
        .filter(|e| {
            let legacy = e.id.starts_with("preset_") || LEGACY_DEFAULT_IDS.contains(&e.id.as_str());
            let home = packs()
                .iter()
                .find(|p| p.entries.iter().any(|pe| pe.word.eq_ignore_ascii_case(&e.word)));
            match (legacy && e.enabled, home) {
                (true, Some(pack)) => {
                    migrated_packs.push(&pack.id);
                    false
                }
                _ => true,
            }
        })
        .cloned()
        .collect();

    if kept.len() != entries.len() {
        settings.extra_packs = dedup_known_packs(migrated_packs.into_iter());
        let _ = save_vocabulary_to_disk(&kept);
    }
    settings
}

// ---------------------------------------------------------------------------
// User dictionary
// ---------------------------------------------------------------------------

pub fn get_vocabulary_file_path() -> PathBuf {
    crate::commands::get_config_dir().join("flow_dictate_vocabulary.json")
}

pub fn get_default_entries() -> Vec<VocabularyEntry> {
    vec![VocabularyEntry {
        id: "rusper".to_string(),
        word: "Rusper".to_string(),
        category: Some("Brand".to_string()),
        sounds_like: Some("Raspur, Raspar, Rosper, Rasper".to_string()),
        enabled: true,
        prompt_only: false,
    }]
}

fn read_vocabulary_file() -> Option<Vec<VocabularyEntry>> {
    let data = std::fs::read_to_string(get_vocabulary_file_path()).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn get_saved_vocabulary() -> Vec<VocabularyEntry> {
    if let Some(entries) = read_vocabulary_file() {
        return entries;
    }
    let defaults = get_default_entries();
    let _ = save_vocabulary_to_disk(&defaults);
    defaults
}

pub fn save_vocabulary_to_disk(entries: &[VocabularyEntry]) -> Result<(), String> {
    let path = get_vocabulary_file_path();
    let json = serde_json::to_string_pretty(entries)
        .map_err(|e| format!("Failed to serialize vocabulary: {}", e))?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to write vocabulary file: {}", e))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Active vocabulary
// ---------------------------------------------------------------------------

/// Everything in effect for a dictation into an app of `category`: the user's
/// enabled words first, then the active packs' words in priority order.
pub fn resolve_active_vocabulary(category: Option<&str>) -> Vec<VocabularyEntry> {
    let settings = get_vocab_settings();
    merge_vocabulary(get_saved_vocabulary(), &active_pack_ids(&settings, category))
}

/// A user entry always wins over a pack word with the same spelling, so
/// unticking a word in "My Words" also silences it when a pack has it.
fn merge_vocabulary(user: Vec<VocabularyEntry>, pack_ids: &[String]) -> Vec<VocabularyEntry> {
    let mut seen: HashSet<String> = user.iter().map(|e| e.word.to_lowercase()).collect();
    let mut merged: Vec<VocabularyEntry> = user.into_iter().filter(|e| e.enabled).collect();

    for pack in pack_ids.iter().filter_map(|id| find_pack(id)) {
        for pe in &pack.entries {
            if seen.insert(pe.word.to_lowercase()) {
                merged.push(VocabularyEntry {
                    id: format!("pack:{}:{}", pack.id, pe.word),
                    word: pe.word.clone(),
                    category: Some(pack.name.clone()),
                    sounds_like: pe.sounds_like.clone(),
                    enabled: true,
                    prompt_only: pe.prompt_only,
                });
            }
        }
    }
    merged
}

/// Whisper reads at most 224 prompt tokens and ignores the rest. Names and
/// jargon tokenize poorly (~3 chars per token), so this stays well under.
const WHISPER_PROMPT_CHAR_BUDGET: usize = 480;
/// The LLM prompt has room for far more, but there is no point in thousands.
const LLM_TERM_LIMIT: usize = 250;

/// Comma-separated terms for Whisper's `prompt`, highest priority first,
/// cut at a whole term once the budget is spent.
pub fn whisper_prompt(entries: &[VocabularyEntry]) -> String {
    let mut prompt = String::from("Rusper");
    for entry in entries {
        if entry.word.eq_ignore_ascii_case("rusper") {
            continue;
        }
        if prompt.len() + 2 + entry.word.len() > WHISPER_PROMPT_CHAR_BUDGET {
            break;
        }
        prompt.push_str(", ");
        prompt.push_str(&entry.word);
    }
    prompt
}

/// Terms listed in the LLM cleanup / smart-edit prompts.
pub fn llm_term_list(entries: &[VocabularyEntry]) -> String {
    entries
        .iter()
        .take(LLM_TERM_LIMIT)
        .map(|e| e.word.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn apply_vocabulary_replacements(text: &str, category: Option<&str>) -> String {
    VocabularyMatcher::new(&resolve_active_vocabulary(category)).apply(text)
}

/// Rewrites sound-alikes to their registered spelling and enforces casing, in
/// a single pass. Longer terms win ("kube ctl" before "kube"), and replaced
/// text is never matched again, so entries cannot rewrite each other's output.
/// Build once and reuse when applying many times (e.g. per streamed phrase).
pub struct VocabularyMatcher {
    re: Option<regex::Regex>,
    targets: HashMap<String, String>,
}

impl VocabularyMatcher {
    pub fn new(entries: &[VocabularyEntry]) -> Self {
        let mut targets: HashMap<String, String> = HashMap::new();
        for entry in entries.iter().filter(|e| e.enabled && !e.prompt_only) {
            let aliases = entry.sounds_like.as_deref().unwrap_or("").split(',');
            for term in aliases.chain(std::iter::once(entry.word.as_str())) {
                let term = term.trim();
                if !term.is_empty() {
                    // Earlier entries (user words, then higher-priority packs) win.
                    targets.entry(term.to_lowercase()).or_insert_with(|| entry.word.clone());
                }
            }
        }

        let mut terms: Vec<&String> = targets.keys().collect();
        terms.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then(a.cmp(b)));
        let re = if terms.is_empty() {
            None
        } else {
            let alternation = terms.iter().map(|t| regex::escape(t)).collect::<Vec<_>>().join("|");
            regex::Regex::new(&format!(r"(?i)\b(?:{})\b", alternation)).ok()
        };

        Self { re, targets }
    }

    pub fn apply(&self, text: &str) -> String {
        let Some(re) = &self.re else {
            return text.to_string();
        };
        re.replace_all(text, |caps: &regex::Captures| {
            let matched = &caps[0];
            match self.targets.get(&matched.to_lowercase()) {
                Some(word) => keep_leading_capital(matched, word),
                None => matched.to_string(),
            }
        })
        .into_owned()
    }
}

/// "Frontend is done" must not become "frontend is done": a lowercase target
/// keeps the capital the speaker's sentence already had.
fn keep_leading_capital(matched: &str, word: &str) -> String {
    let matched_upper = matched.chars().next().is_some_and(char::is_uppercase);
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if matched_upper && first.is_lowercase() => first.to_uppercase().chain(chars).collect(),
        _ => word.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(word: &str, sounds_like: Option<&str>, enabled: bool) -> VocabularyEntry {
        VocabularyEntry {
            id: word.to_lowercase(),
            word: word.to_string(),
            category: None,
            sounds_like: sounds_like.map(str::to_string),
            enabled,
            prompt_only: false,
        }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn all_bundled_packs_parse_with_unique_ids() {
        assert_eq!(packs().len(), PACK_SOURCES.len());
        let unique: HashSet<_> = packs().iter().map(|p| &p.id).collect();
        assert_eq!(unique.len(), packs().len());
        for pack in packs() {
            assert!(!pack.entries.is_empty(), "{} is empty", pack.id);
        }
    }

    #[test]
    fn modes_and_auto_rules_only_reference_real_packs() {
        let referenced = MODES.iter().flat_map(|m| m.packs).chain(AUTO_RULES.iter().flat_map(|r| r.packs));
        for id in referenced {
            assert!(find_pack(id).is_some(), "unknown pack '{}'", id);
        }
    }

    #[test]
    fn pack_aliases_never_collide_with_another_word() {
        // An alias that is itself a registered word would silently rewrite it.
        let words: HashSet<String> = packs().iter().flat_map(|p| &p.entries).map(|e| e.word.to_lowercase()).collect();
        for pack in packs() {
            for e in &pack.entries {
                for alias in e.sounds_like.as_deref().unwrap_or("").split(',').map(str::trim).filter(|a| !a.is_empty()) {
                    let alias = alias.to_lowercase();
                    assert!(
                        alias == e.word.to_lowercase() || !words.contains(&alias),
                        "alias '{}' of '{}' in {} is another registered word",
                        alias, e.word, pack.id
                    );
                }
            }
        }
    }

    #[test]
    fn auto_mode_follows_app_category() {
        let s = VocabSettings::default();
        assert_eq!(active_pack_ids(&s, Some("code")), ids(&["dev", "devops", "ai_ml"]));
        assert_eq!(active_pack_ids(&s, Some("email")), ids(&["daily_work", "business", "indian_names"]));
        assert_eq!(active_pack_ids(&s, None), ids(&["daily_work", "indian_names"]));
        assert_eq!(active_pack_ids(&s, Some("something-new")), ids(&["daily_work", "indian_names"]));
    }

    #[test]
    fn fixed_mode_ignores_category_and_extras_are_appended_once() {
        let s = VocabSettings { mode: "india".into(), extra_packs: ids(&["medical", "daily_work", "nope"]) };
        assert_eq!(active_pack_ids(&s, Some("code")), ids(&["indian_names", "daily_work", "medical"]));
        let none = VocabSettings { mode: "none".into(), extra_packs: vec![] };
        assert!(active_pack_ids(&none, Some("code")).is_empty());
    }

    #[test]
    fn user_entries_come_first_and_override_pack_words() {
        let merged = merge_vocabulary(
            vec![user("Zebra", None, true), user("Docker", None, false)],
            &ids(&["devops"]),
        );
        assert_eq!(merged[0].word, "Zebra");
        // The user disabled Docker, so the pack copy must not sneak back in.
        assert!(!merged.iter().any(|e| e.word == "Docker"));
        assert!(merged.iter().any(|e| e.word == "kubectl"));
    }

    #[test]
    fn whisper_prompt_respects_budget_and_handles_non_ascii() {
        let mut entries: Vec<VocabularyEntry> = (0..200).map(|i| user(&format!("Térm{}", i), None, true)).collect();
        entries.insert(0, user("Ajinkya", None, true));
        let prompt = whisper_prompt(&entries);
        assert!(prompt.len() <= WHISPER_PROMPT_CHAR_BUDGET);
        assert!(prompt.starts_with("Rusper, Ajinkya, Térm0"));
        assert!(!prompt.ends_with(", "));
    }

    #[test]
    fn matcher_prefers_longest_alias_and_does_not_chain() {
        let entries = merge_vocabulary(vec![], &ids(&["devops"]));
        let m = VocabularyMatcher::new(&entries);
        assert_eq!(m.apply("run kube ctl get pods on k8s"), "run kubectl get pods on Kubernetes");
    }

    #[test]
    fn matcher_fixes_casing_without_breaking_sentence_starts() {
        let entries = merge_vocabulary(vec![user("Rusper", Some("raspur"), true)], &ids(&["dev"]));
        let m = VocabularyMatcher::new(&entries);
        assert_eq!(
            m.apply("Front end uses type script and raspur. push to git hub"),
            "Frontend uses TypeScript and Rusper. push to GitHub"
        );
    }

    #[test]
    fn prompt_only_words_are_never_rewritten() {
        let entries = merge_vocabulary(vec![], &ids(&["dev", "daily_work"]));
        let m = VocabularyMatcher::new(&entries);
        let text = "how did they react when the rust on the slack line showed";
        assert_eq!(m.apply(text), text);
        assert!(whisper_prompt(&entries).contains("React"));
    }

    #[test]
    fn disabled_and_empty_inputs_are_noops() {
        let m = VocabularyMatcher::new(&[user("Rusper", Some("raspur"), false)]);
        assert_eq!(m.apply("raspur"), "raspur");
        assert_eq!(VocabularyMatcher::new(&[]).apply(""), "");
    }
}

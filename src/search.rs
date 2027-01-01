//! Search: which entities hold the words asked for, in what order, and what to show
//! of each.

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "nothing calls search until a query can name words"
    )
)]

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use rust_stemmers::{Algorithm, Stemmer};
use serde_json::Value;

use crate::entity::{ENTITY_ID, Entities, is_reference, is_reserved_time};
use crate::id::Id;

/// The English stem of a lowercased word. The one place the stemmer is called.
fn stem(word: &str) -> String {
    Stemmer::create(Algorithm::English).stem(word).into_owned()
}

/// A word as it is matched, and where it sits in the text it came from.
struct Token {
    text: String,
    span: Range<usize>,
}

/// The maximal runs of alphanumeric characters in `text`, lowercased.
///
/// Each span measures the original text, because lowercasing can change how many
/// bytes a character takes.
fn tokens(text: &str) -> impl Iterator<Item = Token> {
    let mut rest = text.char_indices().peekable();

    std::iter::from_fn(move || {
        let (start, first) = rest.find(|(_, character)| character.is_alphanumeric())?;
        let mut end = start + first.len_utf8();

        while let Some((at, character)) = rest.next_if(|(_, next)| next.is_alphanumeric()) {
            end = at + character.len_utf8();
        }

        Some(Token {
            text: text[start..end].to_lowercase(),
            span: start..end,
        })
    })
}

/// The fewest characters a word needs before it also matches as a prefix: shorter
/// ones begin too many unrelated words.
const PREFIX_MINIMUM: usize = 3;

/// The words of one search, grouped into terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Query {
    /// Each stem and the words that have it: a term. Words with one stem are one
    /// term, so repeating a word in another form cannot count it twice.
    terms: BTreeMap<String, BTreeSet<String>>,
}

impl Query {
    /// The query `text` asks for, split as stored text is. `None`: it holds no word.
    pub(crate) fn parse(text: &str) -> Option<Query> {
        let mut terms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for token in tokens(text) {
            terms
                .entry(stem(&token.text))
                .or_default()
                .insert(token.text);
        }

        (!terms.is_empty()).then_some(Query { terms })
    }

    /// The terms `token` matches, by their position in stem order. It matches a term
    /// by having its stem, or by beginning with one of its longer words.
    fn matching(&self, token: &str) -> Vec<usize> {
        let stemmed = stem(token);

        self.terms
            .iter()
            .enumerate()
            .filter(|(_, (term, words))| {
                **term == stemmed
                    || words.iter().any(|word| {
                        word.chars().count() >= PREFIX_MINIMUM && token.starts_with(word.as_str())
                    })
            })
            .map(|(position, _)| position)
            .collect()
    }
}

/// The strings an entity holds, in reading order: members by field name, items by
/// position, depth first. Scores and snippets both read this, so nothing is shown
/// that was not searched.
///
/// The root's `rec_id` and reserved times are left out. Below the root those names
/// of times are the caller's own data.
fn strings(entity: &Value) -> Vec<&str> {
    let mut found = Vec::new();

    for (field, value) in entity.as_object().into_iter().flatten() {
        if field != ENTITY_ID && !is_reserved_time(field) {
            collect_strings(value, &mut found);
        }
    }

    found
}

/// The strings of one embedded value. A reference is passed over whole: the entity
/// it names is searched in its own right.
fn collect_strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| collect_strings(item, found)),
        Value::Object(fields) if !is_reference(value) => fields
            .values()
            .for_each(|child| collect_strings(child, found)),
        _ => {}
    }
}

/// Which terms each token matches, worked out once per distinct token: a store
/// repeats its words many times over, and stemming is the costly part.
struct Matcher<'q> {
    query: &'q Query,
    seen: HashMap<String, Vec<usize>>,
}

impl<'q> Matcher<'q> {
    fn new(query: &'q Query) -> Self {
        Matcher {
            query,
            seen: HashMap::new(),
        }
    }

    fn terms(&mut self, token: String) -> &[usize] {
        let query = self.query;

        self.seen
            .entry(token)
            .or_insert_with_key(|token| query.matching(token))
    }
}

/// What one entity's text holds of a query.
struct Tally {
    /// How many tokens the text has.
    length: usize,
    /// How many of them match each term, in stem order.
    matches: Vec<usize>,
}

impl Tally {
    /// Counts the entity's text: its id and its strings.
    fn of(id: &Id, entity: &Value, matcher: &mut Matcher) -> Tally {
        let mut tally = Tally {
            length: 0,
            matches: vec![0; matcher.query.terms.len()],
        };

        for text in std::iter::once(id.as_str()).chain(strings(entity)) {
            for token in tokens(text) {
                tally.length += 1;
                for &term in matcher.terms(token.text) {
                    tally.matches[term] += 1;
                }
            }
        }

        tally
    }

    fn holds_any_term(&self) -> bool {
        self.matches.iter().any(|&count| count > 0)
    }
}

/// How fast repeats of a term stop adding to a score.
const K1: f64 = 1.2;
/// How much a long text is marked down.
const B: f64 = 0.75;

/// What Okapi BM25 needs to know of the store as a whole.
struct Statistics {
    entities: usize,
    average_length: f64,
    /// How many entities hold each term.
    holding: Vec<usize>,
}

impl Statistics {
    fn over<'a>(tallies: impl Iterator<Item = &'a Tally>, terms: usize) -> Statistics {
        let mut entities = 0;
        let mut tokens = 0;
        let mut holding = vec![0; terms];

        for tally in tallies {
            entities += 1;
            tokens += tally.length;
            for (held, &count) in holding.iter_mut().zip(&tally.matches) {
                *held += usize::from(count > 0);
            }
        }

        Statistics {
            entities,
            average_length: tokens as f64 / entities as f64,
            holding,
        }
    }

    /// The BM25 score of one entity. The terms are summed in stem order, so one
    /// query gives the same bits however its words were written.
    fn score(&self, tally: &Tally) -> f64 {
        let relative_length = tally.length as f64 / self.average_length;
        let damping = K1 * (1.0 - B + B * relative_length);

        tally
            .matches
            .iter()
            .zip(&self.holding)
            .map(|(&count, &holding)| {
                let (count, holding) = (count as f64, holding as f64);
                let rarity = (1.0 + (self.entities as f64 - holding + 0.5) / (holding + 0.5)).ln();

                rarity * count * (K1 + 1.0) / (count + damping)
            })
            .sum()
    }
}

/// A score as it is compared. Rounding keeps the order the same on platforms whose
/// logarithms differ in the last bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Millionths(u64);

impl From<f64> for Millionths {
    fn from(score: f64) -> Self {
        Millionths((score * 1_000_000.0).round() as u64)
    }
}

/// The higher score first, then the lower id, so the order is total.
fn best_first(left: &(Millionths, &Id), right: &(Millionths, &Id)) -> Ordering {
    right.0.cmp(&left.0).then_with(|| left.1.cmp(right.1))
}

/// The score of each of `ids` that matches, in the order given. The statistics are
/// the whole store's, so a score does not move when fewer entities are asked about.
fn scores<'a>(store: &Entities, query: &Query, ids: &[&'a Id]) -> Vec<(Millionths, &'a Id)> {
    let mut matcher = Matcher::new(query);
    let tallies: BTreeMap<&Id, Tally> = store
        .iter()
        .map(|(id, entity)| (id, Tally::of(id, entity, &mut matcher)))
        .collect();
    let statistics = Statistics::over(tallies.values(), query.terms.len());

    ids.iter()
        .filter_map(|&id| {
            // `ids` are drawn from `store`, so each has a tally.
            let tally = &tallies[id];

            tally
                .holds_any_term()
                .then(|| (Millionths::from(statistics.score(tally)), id))
        })
        .collect()
}

/// The ids of `ids` that match, best first. Each must be an id of `store`.
pub(crate) fn rank<'a>(store: &Entities, query: &Query, ids: &[&'a Id]) -> Vec<&'a Id> {
    let mut scored = scores(store, query, ids);
    scored.sort_by(best_first);

    scored.into_iter().map(|(_, id)| id).collect()
}

/// The characters a snippet keeps on each side of the match it shows.
const CONTEXT: usize = 80;

/// One string of an entity that holds a match, and how much of it does.
struct Excerpt<'a> {
    text: &'a str,
    /// Where the first matching token sits.
    first: Range<usize>,
    /// How many tokens match. One that matches two terms is still one.
    count: usize,
}

impl<'a> Excerpt<'a> {
    /// `None`: nothing in `text` matches.
    fn of(text: &'a str, matcher: &mut Matcher) -> Option<Excerpt<'a>> {
        let mut matching = tokens(text)
            .filter_map(|token| (!matcher.terms(token.text).is_empty()).then_some(token.span));
        let first = matching.next()?;

        Some(Excerpt {
            text,
            first,
            count: 1 + matching.count(),
        })
    }

    /// The first matching token with its context, cut between characters, with
    /// `…` at each end where text was left out.
    fn window(&self) -> String {
        let Excerpt { text, first, .. } = self;
        let start = text[..first.start]
            .char_indices()
            .nth_back(CONTEXT - 1)
            .map_or(0, |(at, _)| at);
        let end = text[first.end..]
            .char_indices()
            .nth(CONTEXT)
            .map_or(text.len(), |(at, _)| first.end + at);

        let before = if start > 0 { "…" } else { "" };
        let after = if end < text.len() { "…" } else { "" };

        format!("{before}{}{after}", &text[start..end])
    }
}

/// The string of `entity` with the most matching tokens, the first in reading
/// order among equals.
fn best_string<'a>(entity: &'a Value, query: &Query) -> Option<Excerpt<'a>> {
    let mut matcher = Matcher::new(query);

    strings(entity)
        .into_iter()
        .filter_map(|text| Excerpt::of(text, &mut matcher))
        .reduce(|best, next| if next.count > best.count { next } else { best })
}

/// The text to show beside a match. Empty when only the entity's id matched.
pub(crate) fn snippet(entity: &Value, query: &Query) -> String {
    best_string(entity, query).map_or_else(String::new, |excerpt| excerpt.window())
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    #[test]
    fn the_stems_the_design_relies_on() {
        assert_eq!(stem("agree"), stem("agreed"));
        assert_eq!(stem("agree"), stem("agrees"));
        assert_ne!(stem("agree"), stem("agreement"));
        assert_eq!(stem("agent"), stem("agents"));
        assert_eq!(stem("agent"), stem("agentic"));
        assert_eq!(stem("do"), stem("doing"));
        assert_ne!(stem("do"), stem("dog"));
        assert_ne!(stem("vocab"), stem("vocabulary"));
    }

    fn words(text: &str) -> Vec<String> {
        tokens(text).map(|token| token.text).collect()
    }

    #[test]
    fn a_span_slices_the_original_text() {
        // `İ` is two bytes and its lowercase is three, so a span measured in the
        // lowercased text would drift from here on.
        let text = "İstanbul, Café—NAÏVE 42";
        let found: Vec<Token> = tokens(text).collect();

        let slices: Vec<&str> = found
            .iter()
            .map(|token| &text[token.span.clone()])
            .collect();

        assert_eq!(slices, ["İstanbul", "Café", "NAÏVE", "42"]);
        assert_eq!(words(text), ["i\u{307}stanbul", "café", "naïve", "42"]);
    }

    #[test]
    fn a_token_is_a_run_of_letters_and_digits() {
        assert_eq!(words("src/memory.rs"), ["src", "memory", "rs"]);
        assert_eq!(words("c-merge"), ["c", "merge"]);
        assert!(words("-- … !").is_empty());
    }

    fn query(text: &str) -> Query {
        Query::parse(text).expect("the text holds a word")
    }

    /// Whether `token` matches any term of the query `text`.
    fn hits(text: &str, token: &str) -> bool {
        !query(text).matching(token).is_empty()
    }

    #[test]
    fn a_short_word_matches_by_stem_and_never_by_prefix() {
        assert!(hits("do", "doing"));
        assert!(!hits("do", "dog"));
        assert!(!hits("me", "merge"));
        assert!(hits("mer", "merge"));
        // Characters, not bytes: `né` is three bytes and two characters.
        assert!(!hits("né", "née"));
    }

    #[test]
    fn words_with_one_stem_are_one_term() {
        let both = query("agree agreed");

        assert_eq!(both.terms.len(), 1);
        assert_eq!(both, query("Agreed, agree agreed!"));
        for spelling in ["agree", "agree agreed", "agreed agree"] {
            for token in ["agree", "agreed", "agrees", "agreement"] {
                assert!(hits(spelling, token), "{spelling} should match {token}");
            }
        }
        assert!(!hits("agreed", "agreement"));
    }

    #[test]
    fn a_token_can_match_two_terms() {
        assert_eq!(query("vocab vocabulary").matching("vocabulary"), [0, 1]);
        assert_eq!(query("vocab vocabulary").matching("vocab"), [0]);
    }

    #[test]
    fn the_query_is_split_as_the_text_is() {
        assert_eq!(query("c-merge"), query("merge c"));
        assert_eq!(query("c-merge").terms.len(), 2);
        assert_eq!(Query::parse(""), None);
        assert_eq!(Query::parse(" -- "), None);
    }

    #[test]
    fn the_strings_of_the_orchid_entity_are_its_one_word() {
        let entity = json!({
            "rec_id": "x",
            "rec_updated": "2027-01-01T00:00:00Z",
            "source": {"rec_updated": "orchid"},
            "cites": {"rec_id": "y"},
        });

        assert_eq!(strings(&entity), ["orchid"]);
    }

    #[test]
    fn a_reserved_time_is_text_below_the_root() {
        let entity = json!({
            "rec_id": "x",
            "rec_created": "root created",
            "rec_updated": "root updated",
            "a": {"rec_created": "nested created", "rec_updated": "nested updated"},
        });

        assert_eq!(strings(&entity), ["nested created", "nested updated"]);
    }

    #[test]
    fn a_reference_is_not_text_at_any_depth() {
        let entity = json!({
            "rec_id": "x",
            "a": [["kept", {"rec_id": "y", "title": "theirs"}]],
            "b": {"c": {"rec_id": "z"}},
        });

        assert_eq!(strings(&entity), ["kept"]);
    }

    #[test]
    fn strings_come_in_reading_order_without_names_or_other_values() {
        let entity = json!({
            "rec_id": "x",
            "z": "last",
            "b": [{"second name": "second", "first name": "first"}, "third", 4, true, null],
            "a": "zeroth",
        });

        assert_eq!(
            strings(&entity),
            ["zeroth", "first", "second", "third", "last"]
        );
    }

    fn store(entities: &[Value]) -> Entities {
        entities
            .iter()
            .map(|entity| {
                let id = entity["rec_id"]
                    .as_str()
                    .expect("every fixture names its rec_id");
                (Id::new(id), entity.clone())
            })
            .collect()
    }

    /// The ids of `store` that match `words`, best first.
    fn ranked<'a>(store: &'a Entities, words: &str) -> Vec<&'a str> {
        let ids: Vec<&Id> = store.keys().collect();

        rank(store, &query(words), &ids)
            .into_iter()
            .map(Id::as_str)
            .collect()
    }

    /// The score, in millionths, of each entity of `asked` that matches `words`.
    fn scored<'a>(store: &'a Entities, words: &str, asked: &[&str]) -> Vec<(&'a str, u64)> {
        let ids: Vec<&Id> = store
            .keys()
            .filter(|id| asked.contains(&id.as_str()))
            .collect();

        scores(store, &query(words), &ids)
            .into_iter()
            .map(|(score, id)| (id.as_str(), score.0))
            .collect()
    }

    #[test]
    fn an_entity_is_found_by_its_strings_and_its_id_alone() {
        let store = store(&[json!({
            "rec_id": "x",
            "rec_updated": "2027-01-01T00:00:00Z",
            "source": {"rec_updated": "orchid"},
            "cites": {"rec_id": "y"},
            "count": 7,
        })]);

        assert_eq!(ranked(&store, "orchid"), ["x"]);
        assert_eq!(ranked(&store, "x"), ["x"]);
        for unheld in ["2027", "y", "source", "cites", "7"] {
            assert!(ranked(&store, unheld).is_empty(), "{unheld} is not text");
        }
    }

    #[test]
    fn more_matches_rank_higher() {
        let store = store(&[
            json!({"rec_id": "a", "t": "merge other other"}),
            json!({"rec_id": "b", "t": "merge merge merge"}),
            json!({"rec_id": "c", "t": "other"}),
        ]);

        assert_eq!(ranked(&store, "merge"), ["b", "a"]);
    }

    #[test]
    fn a_rare_word_outranks_a_common_one() {
        let store = store(&[
            json!({"rec_id": "a", "t": "common"}),
            json!({"rec_id": "b", "t": "common"}),
            json!({"rec_id": "c", "t": "common"}),
            json!({"rec_id": "d", "t": "rare"}),
        ]);

        assert_eq!(ranked(&store, "common rare"), ["d", "a", "b", "c"]);
    }

    #[test]
    fn equal_scores_order_by_id() {
        let store = store(&[
            json!({"rec_id": "a", "t": "merge"}),
            json!({"rec_id": "b", "t": "merge"}),
        ]);
        let descending: Vec<&Id> = store.keys().rev().collect();

        let found = rank(&store, &query("merge"), &descending);

        assert_eq!(found, [&Id::new("a"), &Id::new("b")]);
    }

    #[test]
    fn the_statistics_are_the_whole_stores() {
        // Over all five, `scarce` is the rarer word, so `b` leads. Over `a` and `b`
        // alone the two words are equally rare, and `a` would lead by its id.
        let store = store(&[
            json!({"rec_id": "a", "t": "common word"}),
            json!({"rec_id": "b", "t": "scarce word"}),
            json!({"rec_id": "c", "t": "common word"}),
            json!({"rec_id": "d", "t": "common word"}),
            json!({"rec_id": "e", "t": "common word"}),
        ]);
        let (a, b) = (Id::new("a"), Id::new("b"));

        let found = rank(&store, &query("common scarce"), &[&a, &b]);

        assert_eq!(found, [&b, &a]);
        assert_eq!(
            scored(&store, "common scarce", &["a", "b"]),
            scored(&store, "common scarce", &["a", "b", "c", "d", "e"])[..2]
        );
    }

    #[test]
    fn the_score_is_the_formulas() {
        // idf(w) = ln(1 + (N - n + 0.5) / (n + 0.5)), and each term adds
        // idf * f * 2.2 / (f + 1.2 * (0.25 + 0.75 * length / average)).
        // An entity's id is one of its tokens.
        //
        // N = 4, lengths 4, 2, 7 and 2, average 3.75. `merge` is in a and b and
        // `scope` in a and c, so each has n = 2 and idf = ln 2.
        let whole = store(&[
            json!({"rec_id": "a", "t": "merge merge scope"}),
            json!({"rec_id": "b", "t": "merge"}),
            json!({"rec_id": "c", "t": "scope one two three four five"}),
            json!({"rec_id": "d", "t": "other"}),
        ]);

        assert_eq!(
            scored(&whole, "merge scope", &["a", "b", "c", "d"]),
            [("a", 1_610_281), ("b", 856_699), ("c", 511_719)]
        );

        // N = 3, lengths 2, 3 and 2, average 7/3. `vocab` is matched in x and y, so
        // idf = ln 1.6; `vocabulary` in x alone, so idf = ln(8/3). The one token of
        // x counts for both terms.
        let shared = store(&[
            json!({"rec_id": "x", "t": "vocabulary"}),
            json!({"rec_id": "y", "t": "vocab other"}),
            json!({"rec_id": "z", "t": "other"}),
        ]);

        assert_eq!(
            scored(&shared, "vocab vocabulary", &["x", "y", "z"]),
            [("x", 1_540_885), ("y", 420_817)]
        );
    }

    #[test]
    fn scores_compare_as_whole_millionths() {
        let (earlier, later) = (Id::new("a"), Id::new("b"));

        // Both round to 1000000, so the id decides, against the raw numbers.
        let lower = (Millionths::from(1.000_000_1), &earlier);
        let higher = (Millionths::from(1.000_000_3), &later);
        assert_eq!(best_first(&lower, &higher), Ordering::Less);

        // A whole millionth apart is a difference.
        let less = (Millionths::from(1.0), &earlier);
        let more = (Millionths::from(1.000_001), &later);
        assert_eq!(best_first(&more, &less), Ordering::Less);
    }

    #[test]
    fn every_spelling_of_one_term_scores_alike() {
        let store = store(&[
            json!({"rec_id": "m", "t": "agree agreed agrees"}),
            json!({"rec_id": "n", "t": "agreement in one long line of many other words"}),
            json!({"rec_id": "o", "t": "agreed"}),
            json!({"rec_id": "p", "t": "other"}),
        ]);
        let all = ["m", "n", "o", "p"];
        let alone = scored(&store, "agree", &all);

        assert_eq!(ranked(&store, "agree"), ["m", "o", "n"]);
        for spelling in ["agree agreed", "agreed agree"] {
            assert_eq!(scored(&store, spelling, &all), alone, "{spelling}");
            assert_eq!(ranked(&store, spelling), ["m", "o", "n"], "{spelling}");
        }
        assert_eq!(ranked(&store, "agreed"), ["m", "o"]);
    }

    fn shown(entity: Value, words: &str) -> String {
        snippet(&entity, &query(words))
    }

    #[test]
    fn a_snippet_keeps_eighty_characters_either_side_of_the_first_match() {
        // Two bytes each, so a window measured in bytes would come out short.
        let (before, after) = ("ü".repeat(100), "ö".repeat(100));
        let entity = json!({"rec_id": "a", "t": format!("{before} merge {after} merge")});

        let expected = format!("…{} merge {}…", "ü".repeat(79), "ö".repeat(79));

        assert_eq!(shown(entity, "merge"), expected);
    }

    #[test]
    fn an_ellipsis_marks_only_an_end_that_was_cut() {
        let (fits, over) = ("é".repeat(79), "é".repeat(80));
        let around = |before: &str, after: &str| {
            let text = format!("{before} merge {after}");
            shown(json!({"rec_id": "a", "t": text}), "merge")
        };

        assert_eq!(around(&fits, &fits), format!("{fits} merge {fits}"));
        assert_eq!(around(&over, &fits), format!("…{fits} merge {fits}"));
        assert_eq!(around(&fits, &over), format!("{fits} merge {fits}…"));
    }

    #[test]
    fn the_snippet_is_of_the_string_with_the_most_matches() {
        let entity = json!({"rec_id": "x", "a": "merge once", "b": "merge and merge"});

        assert_eq!(shown(entity, "merge"), "merge and merge");
    }

    #[test]
    fn the_first_string_in_reading_order_wins_a_tie() {
        let entity = json!({"rec_id": "x", "z": "merge last", "a": "merge first"});

        assert_eq!(shown(entity, "merge"), "merge first");
    }

    #[test]
    fn a_token_matching_two_terms_counts_once_in_a_snippet() {
        let entity = json!({"rec_id": "x", "a": "vocabulary", "b": "vocab and vocab"});

        assert_eq!(shown(entity, "vocab vocabulary"), "vocab and vocab");
    }

    #[test]
    fn a_stem_match_has_a_snippet() {
        let entity = json!({"rec_id": "x", "a": "quiet", "b": "we are doing it"});

        assert_eq!(shown(entity, "do"), "we are doing it");
    }

    #[test]
    fn an_embedded_time_can_be_the_snippet() {
        let entity = json!({
            "rec_id": "x",
            "rec_updated": "orchid at the root",
            "source": {"rec_updated": "orchid"},
        });

        assert_eq!(shown(entity, "orchid"), "orchid");
    }

    #[test]
    fn a_match_in_the_id_alone_has_an_empty_snippet() {
        let entity = json!({"rec_id": "merge", "t": "other", "cites": {"rec_id": "merge-2"}});

        assert_eq!(
            ranked(&store(std::slice::from_ref(&entity)), "merge"),
            ["merge"]
        );
        assert_eq!(shown(entity, "merge"), "");
    }

    #[test]
    fn every_spelling_of_one_term_counts_alike_behind_the_snippet() {
        let entity = json!({"rec_id": "x", "t": "agree agreed agrees agreement agent"});

        for spelling in ["agree", "agree agreed", "agreed agree"] {
            let found = best_string(&entity, &query(spelling));

            assert_eq!(found.map(|excerpt| excerpt.count), Some(4), "{spelling}");
        }
    }
}

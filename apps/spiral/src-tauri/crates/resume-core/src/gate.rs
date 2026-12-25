//! The fact-freeze gate.
//!
//! This is the module the whole product promise rests on: *Spiral Resume never
//! invents anything on your resume.* A model rewrite is not trusted — it is
//! checked, and discarded if it fails. A discarded rewrite is not an error; the
//! original bullet is kept and the user is told how many were rejected.
//!
//! The gate is deliberately strict and deliberately dumb. It does not try to
//! understand the sentence. It compares the things a resume is judged on —
//! numbers with what they count, periods of time, and proper nouns — and
//! refuses anything that moved one. When it cannot tell, it refuses: the user
//! keeps their own wording and nothing false reaches the page.

/// Why a rewrite was refused. `&'static str` because these are shown to the
/// user verbatim and there is a closed set of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Accepted(String),
    /// The model returned the source. That is following the prompt, not a
    /// refused change — `apply` keeps the original and says nothing.
    Unchanged,
    Rejected(&'static str),
}

/// A rewrite longer than this multiple of the source is padding, not
/// tightening — the one job of the paid tier is to make bullets sharper.
const MAX_GROWTH: f32 = 1.6;

/// The lists below are words separated by spaces.
fn listed(list: &str, word: &str) -> bool {
    list.split(' ').any(|known| known == word)
}

/// Numbers that count the word after them.
const CARDINALS: &str = "\
    two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen \
    sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety \
    hundred hundreds thousand thousands million millions billion billions trillion trillions \
    dozen dozens";

/// Numbers that do not, so the word after them may move.
const OTHER_NUMBERS: &str = "\
    first second third fourth fifth sixth seventh eighth ninth tenth half quarter once twice \
    thrice";

/// Compared by stem, so "doubling" may become "Doubled" but not "Tripled".
const MULTIPLIERS: &str = "\
    double triple quadruple halve";

/// Units a sentence can hold away from its number: "$4M in revenue a year".
const UNITS: &str = "\
    second minute hour day week fortnight month quarter year decade hourly daily nightly \
    weekly monthly quarterly yearly annual annually percent percentage pct dollar cent euro \
    pound yen rupee k m b x mm mn bn tn";

/// Words that carry no fact. After a number they mean nothing is being
/// counted; at the start of a sentence their capital is only grammar.
const FUNCTION_WORDS: &str = "\
    a about across after all also among an and are around as at because before between both \
    but by down during each every following for from had has have he i i'm i've if in \
    including into is it its my of off on or our out over per she since so than that the their \
    then these they this those through throughout to under until up using via was we we've \
    were when where which while who with within without";

/// Verbs a bullet opens on, in any regular form. A word missing here is held
/// to be a name, so verbs that are also product names (Excel, Access, Drive,
/// Target, React) are left out on purpose.
const OPENING_VERBS: &str = "\
    accelerate achieve acquire act adapt add address administer advise allocate analyse \
    analyze answer apply appoint approve arrange assemble assess assign assist attend audit \
    author automate award balance book brief calculate carry centralise centralize chair \
    champion change check clean clear close coach code collaborate collect communicate compile \
    complete compose conceive conduct configure consolidate construct consult contribute \
    control convert coordinate correct counsel cover craft create cultivate curate debug \
    decrease define deliver demonstrate deploy design detect develop devise diagnose direct \
    discover distribute document double draft earn edit educate eliminate enable engage \
    engineer enhance enforce ensure establish estimate evaluate examine execute expand \
    expedite explain extend facilitate file finalise finalize finish fix forecast formulate \
    foster found fulfil fulfill gather generate govern guide halve handle head help hire host \
    identify implement improve increase influence inform initiate inspect inspire install \
    instruct integrate interview introduce investigate invent issue join launch lecture liaise \
    log lower maintain manage manufacture map maximise maximize measure mentor merge migrate \
    minimise minimize model moderate modernise modernize monitor motivate move negotiate \
    obtain onboard open operate optimise optimize orchestrate order organise organize \
    originate overhaul own participate partner perform persuade plan prepare present prevent \
    price prioritise prioritize process procure produce program promote propose prototype \
    prove provide publish purchase raise rank reach receive recommend reconcile record recover \
    recruit redesign reduce refactor refine regulate remove reorganise reorganize repair \
    replace report represent research resolve respond restore restructure review revise save \
    scale schedule screen secure select serve set shape ship simplify solve sort standardise \
    standardize start streamline strengthen structure study supervise supply support surpass \
    sustain test track trade train transform translate treat trim triple tutor update upgrade \
    use validate verify volunteer welcome widen work";

/// Openers the stem of a regular verb cannot reach.
const OTHER_OPENERS: &str = "\
    accountable brought build building built charged cut cutting dealt did done drew driven \
    driving drove duties excelled fed fought gave got grew grow growing grown held hold \
    holding involved keep keeping kept lead leading led made making met oversaw oversee \
    overseeing overseen paid piloted ran responsibilities responsible run running sold sought \
    spent spoke successfully targeted tasked taught teach teaching took undertook win winning \
    won write writing written wrote";

struct Word<'a> {
    raw: &'a str,
    /// Without the punctuation around it. `C++` and `C#` keep theirs.
    clean: &'a str,
    lower: String,
    /// Nothing after this word belongs to it.
    ends_clause: bool,
}

fn words(text: &str) -> Vec<Word<'_>> {
    let mut out: Vec<Word> = Vec::new();
    for (index, piece) in text.split('—').enumerate() {
        if index > 0 {
            if let Some(last) = out.last_mut() {
                last.ends_clause = true;
            }
        }
        for raw in piece.split_whitespace() {
            let clean = raw
                .trim_start_matches(|c: char| !c.is_alphanumeric())
                .trim_end_matches(|c: char| !c.is_alphanumeric() && c != '+' && c != '#');
            if clean.is_empty() && !raw.contains(is_quantity_sign) {
                // A lone dash, bullet mark or ampersand.
                if let Some(last) = out.last_mut() {
                    last.ends_clause = true;
                }
                continue;
            }
            out.push(Word {
                raw,
                clean,
                lower: clean.to_lowercase().replace('’', "'"),
                ends_clause: raw.ends_with([',', '.', ';', ':', '!', '?', ')']),
            });
        }
    }
    out
}

fn is_currency(c: char) -> bool {
    matches!(
        c,
        '$' | '¢' | '£' | '¤' | '¥' | '฿' | '\u{20a0}'..='\u{20cf}'
    )
}

fn is_quantity_sign(c: char) -> bool {
    is_currency(c)
        || matches!(
            c,
            '%' | '‰' | '°' | '<' | '>' | '≤' | '≥' | '~' | '≈' | '±' | '×'
        )
}

fn singular(word: &str) -> &str {
    match word.strip_suffix('s') {
        Some(one) if one.len() > 2 && !one.ends_with('s') => one,
        _ => word,
    }
}

/// The part regular forms of a verb share: manage, managed and managing are
/// all `manag`. Only ever compared with another stem.
fn stem(word: &str) -> String {
    let base = ["ing", "ed", "es", "s", "e"]
        .iter()
        .find_map(|suffix| word.strip_suffix(suffix).filter(|rest| rest.len() > 1))
        .unwrap_or(word);
    let mut chars: Vec<char> = base.chars().collect();
    if chars.len() > 2 && chars[chars.len() - 1] == chars[chars.len() - 2] {
        chars.pop();
    }
    if let Some(last) = chars.last_mut().filter(|last| **last == 'y') {
        *last = 'i';
    }
    chars.into_iter().collect()
}

/// One number as written, and what it counts.
#[derive(PartialEq)]
struct Quantity {
    number: String,
    counted: Option<String>,
}

/// The number in a word, with every sign and suffix attached to it: `$4M`,
/// `22%`, `9-day`, `6`, `six`.
fn number_in(word: &Word) -> Option<String> {
    if word
        .raw
        .contains(|c: char| c.is_numeric() || is_quantity_sign(c))
    {
        let quoted = |c: char| "()[]{}\"'“”‘’".contains(c);
        return Some(
            word.raw
                .trim_start_matches(quoted)
                .trim_end_matches(|c: char| quoted(c) || ".,;:!?".contains(c))
                .to_string(),
        );
    }
    let spelled = |part: &str| {
        listed(CARDINALS, part)
            || listed(OTHER_NUMBERS, part)
            || part
                .strip_suffix("fold")
                .is_some_and(|n| listed(CARDINALS, n))
    };
    let lower = word.lower.as_str();
    if lower.split('-').any(spelled) {
        return Some(lower.to_string());
    }
    let stemmed = stem(lower);
    MULTIPLIERS
        .split(' ')
        .any(|multiplier| stem(multiplier) == stemmed)
        .then_some(stemmed)
}

/// True for a plain count (`6`, `400+`, `2k`, `six`), where the next word says
/// what is counted. Money, percentages, years, ratios and versions are not:
/// "a budget of $12,000" may become "a $12,000 budget".
fn is_count(words: &[Word], at: usize, number: &str) -> bool {
    let after_money = at > 0 && words[at - 1].raw.contains(is_currency);
    if after_money || number.contains(|c| is_currency(c) || matches!(c, '%' | '/')) {
        return false;
    }
    if number.split('-').all(|part| listed(CARDINALS, part)) {
        return true;
    }
    let is_year = number.len() == 4
        && (number.starts_with("19") || number.starts_with("20"))
        && at > 0
        && ["in", "since", "during"].contains(&words[at - 1].lower.as_str());
    let letters: String = number.chars().filter(|c| c.is_alphabetic()).collect();
    !is_year
        && words[at].clean.starts_with(char::is_numeric)
        && ["", "k", "m", "b", "mm", "mn", "bn"].contains(&letters.to_lowercase().as_str())
}

/// Every number **in the order it appears**. Order is the point: a sorted
/// multiset cannot tell "6 engineers over 18 months" from "18 engineers over 6
/// months". The cost is that a rewrite which reorders two numbers is refused.
fn quantities(text: &str) -> Vec<Quantity> {
    let words = words(text);
    let numbers: Vec<Option<String>> = words.iter().map(number_in).collect();
    let mut out: Vec<Quantity> = Vec::new();
    let mut found: Vec<(usize, bool)> = Vec::new();
    for (at, number) in numbers.iter().enumerate() {
        let Some(number) = number else { continue };
        let count = is_count(&words, at, number);
        let counted = words
            .get(at + 1)
            .filter(|next| {
                count
                    && !words[at].ends_clause
                    && numbers[at + 1].is_none()
                    && !listed(FUNCTION_WORDS, next.clean)
            })
            .map(|next| singular(&next.lower).to_string());
        out.push(Quantity {
            number: number.clone(),
            counted,
        });
        found.push((at, count));
    }

    // "from 9 to 2 days" and "from 9 days to 2" both say days twice.
    let joined = |left: usize, right: usize, gap: usize| {
        right - left <= gap && ["to", "and", "or"].contains(&words[right - 1].lower.as_str())
    };
    for i in (1..out.len()).rev() {
        if found[i - 1].1 && out[i - 1].counted.is_none() && joined(found[i - 1].0, found[i].0, 2) {
            out[i - 1].counted = out[i].counted.clone();
        }
    }
    for i in 1..out.len() {
        if found[i].1 && out[i].counted.is_none() && joined(found[i - 1].0, found[i].0, 3) {
            out[i].counted = out[i - 1].counted.clone();
        }
    }
    out
}

/// The numbers alone, as written.
#[cfg(test)]
pub(crate) fn digit_runs(text: &str) -> Vec<String> {
    quantities(text).into_iter().map(|q| q.number).collect()
}

/// Every unit word in order, wherever it sits, so "$50 an hour" cannot become
/// "$50 a day". A run of one unit counts once: "9 days to 2" keeps its days.
fn units(text: &str) -> Vec<String> {
    let mut out: Vec<String> = words(text)
        .iter()
        .map(|word| singular(&word.lower).to_string())
        .filter(|word| listed(UNITS, word.as_str()))
        .collect();
    out.dedup();
    out
}

/// Words with a capital, in order: "Oracle to PostgreSQL" reversed is a
/// changed fact.
///
/// The first word of a sentence, or after a colon or semicolon, is capitalised
/// by grammar as often as by meaning. It is skipped only when it is provably
/// ordinary; `other` is the text it is being compared with.
fn proper_nouns(text: &str, other: &str) -> Vec<String> {
    let mut out = Vec::new();
    let words = words(text);
    let other = self::words(other);
    let mut opens = true;
    for (at, word) in words.iter().enumerate() {
        let is_name =
            word.clean.contains(char::is_uppercase) && !word.clean.starts_with(char::is_numeric);
        if is_name && !(opens && is_ordinary_opener(word, words.get(at + 1), &other)) {
            out.push(word.clean.to_string());
        }
        opens = word.raw.ends_with(['.', '!', '?', ':', ';']);
    }
    out
}

fn is_ordinary_opener(word: &Word, next: Option<&Word>, other: &[Word]) -> bool {
    // Two capitals make an acronym or a brand: AWS, PostgreSQL.
    let title_case = word.clean.starts_with(char::is_uppercase)
        && word.clean.chars().filter(|c| c.is_uppercase()).count() == 1;
    if !title_case || word.clean.ends_with(['+', '#']) {
        return false;
    }
    let lower = word.lower.as_str();
    // "Co-led" and "Re-wrote" open on the verb after the hyphen.
    let verb = lower.rsplit('-').next().unwrap_or(lower);
    let stemmed = stem(verb);
    if listed(FUNCTION_WORDS, lower)
        || number_in(word).is_some()
        || listed(UNITS, lower)
        || listed(OTHER_OPENERS, verb)
        || OPENING_VERBS.split(' ').any(|known| stem(known) == stemmed)
    {
        return true;
    }
    // Otherwise the other text has to show it is not a name, by using it
    // without a capital in the same phrase or as another form of a verb.
    let inflected = |word: &str| word.ends_with("ing") || word.ends_with("ed");
    other.iter().enumerate().any(|(at, seen)| {
        if seen.clean.contains(char::is_uppercase) {
            return false;
        }
        if seen.lower == lower {
            return next.map(|w| &w.lower) == other.get(at + 1).map(|w| &w.lower);
        }
        stemmed.len() > 2
            && stem(&seen.lower) == stemmed
            && (inflected(lower) || inflected(&seen.lower))
    })
}

pub fn check(source: &str, rewrite: &str) -> Verdict {
    let rewrite = rewrite.trim();
    if rewrite.is_empty() {
        return Verdict::Rejected("came back empty");
    }
    if rewrite == source.trim() {
        return Verdict::Unchanged;
    }

    // One message for both directions on purpose: from the user's side, "the
    // numbers changed" is the whole story.
    if quantities(source) != quantities(rewrite) || units(source) != units(rewrite) {
        return Verdict::Rejected("changed a number");
    }

    if proper_nouns(source, rewrite) != proper_nouns(rewrite, source) {
        return Verdict::Rejected("changed a name");
    }

    if rewrite.chars().count() as f32 > source.chars().count() as f32 * MAX_GROWTH {
        return Verdict::Rejected("padded the bullet out");
    }

    Verdict::Accepted(rewrite.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepted(source: &str, rewrite: &str) -> String {
        match check(source, rewrite) {
            Verdict::Accepted(text) => text,
            Verdict::Rejected(why) => panic!("unexpectedly rejected ({why}): {rewrite}"),
            Verdict::Unchanged => panic!("unexpectedly unchanged: {rewrite}"),
        }
    }

    fn rejected(source: &str, rewrite: &str) -> &'static str {
        match check(source, rewrite) {
            Verdict::Rejected(why) => why,
            Verdict::Accepted(text) => panic!("unexpectedly accepted: {text}"),
            Verdict::Unchanged => panic!("unexpectedly unchanged: {rewrite}"),
        }
    }

    #[test]
    fn a_genuine_tightening_is_accepted() {
        assert_eq!(
            accepted(
                "Was responsible for managing a team of 6 engineers at Admiralty",
                "Managed 6 engineers at Admiralty",
            ),
            "Managed 6 engineers at Admiralty"
        );
    }

    // --- The hostile set -------------------------------------------------

    /// The failure this whole app exists to prevent.
    ///
    /// **Mutation proof:** delete the "introduces a digit" half of the digit
    /// comparison — for example compare only that every source run survives —
    /// and this test fails, because 40 appears in the rewrite and nowhere in
    /// the source.
    #[test]
    fn rejects_an_invented_number() {
        assert_eq!(
            rejected(
                "Cut report turnaround substantially",
                "Cut report turnaround by 40%",
            ),
            "changed a number"
        );
    }

    /// Both sides contain a 6 and an 18, so a sorted-multiset comparison calls
    /// this rewrite faithful — while it claims the person managed three times
    /// the people for a third of the time.
    ///
    /// **Mutation proof:** sort the result of `quantities` and
    /// this test fails.
    #[test]
    fn rejects_two_numbers_swapped_between_facts() {
        assert_eq!(
            rejected(
                "Managed 6 engineers over 18 months",
                "Managed 18 engineers over 6 months",
            ),
            "changed a number"
        );
    }

    #[test]
    fn rejects_a_changed_number() {
        assert_eq!(
            rejected("Managed 6 engineers", "Managed 16 engineers"),
            "changed a number"
        );
    }

    #[test]
    fn rejects_a_dropped_number() {
        assert_eq!(
            rejected("Cut cost by 22% over 18 months", "Cut cost by 22%"),
            "changed a number"
        );
    }

    #[test]
    fn rejects_a_dropped_employer() {
        assert_eq!(
            rejected(
                "Wrote the first algorithm at Admiralty",
                "Wrote the first algorithm",
            ),
            "changed a name"
        );
    }

    #[test]
    fn rejects_an_invented_employer() {
        assert_eq!(
            rejected(
                "Wrote the first algorithm",
                "Wrote the first algorithm at Google"
            ),
            "changed a name"
        );
    }

    /// Order is load-bearing the same way digit runs are. A sorted set would
    /// accept swapping two employers while reversing the claim.
    #[test]
    fn rejects_two_names_swapped_between_facts() {
        assert_eq!(
            rejected(
                "Migrated Oracle to PostgreSQL",
                "Migrated PostgreSQL to Oracle",
            ),
            "changed a name"
        );
    }

    #[test]
    fn rejects_a_dropped_leading_acronym() {
        assert_eq!(
            rejected(
                "AWS Lambda cut cold starts by 40%",
                "Cut cold starts by 40%"
            ),
            "changed a name"
        );
    }

    #[test]
    fn rejects_a_dropped_leading_mixed_capitals() {
        assert_eq!(
            rejected(
                "PostgreSQL queries stayed under 12ms",
                "Queries stayed under 12ms"
            ),
            "changed a name"
        );
    }

    #[test]
    fn rejects_an_entirely_fabricated_bullet() {
        assert_eq!(
            rejected(
                "Checked tables of logarithms",
                "Led a team of 12 at Cambridge, raising $4M",
            ),
            "changed a number"
        );
    }

    #[test]
    fn rejects_padding() {
        assert_eq!(
            rejected(
                "Wrote the parser",
                "Wrote the parser, which was a significant undertaking requiring careful attention",
            ),
            "padded the bullet out"
        );
    }

    #[test]
    fn rejects_an_empty_or_unchanged_answer() {
        assert_eq!(rejected("Wrote the parser", "   "), "came back empty");
        assert_eq!(
            check("Wrote the parser", "Wrote the parser"),
            Verdict::Unchanged
        );
    }

    // --- Things that must NOT be rejected --------------------------------

    /// The first word of a sentence is capitalised by grammar, not because it
    /// is a name. Treating it as a proper noun would reject almost every real
    /// rewrite, which would make the gate useless rather than strict.
    #[test]
    fn a_changed_opening_word_is_not_treated_as_a_name() {
        assert_eq!(
            accepted(
                "Helped the team ship features",
                "Shipped features with the team"
            ),
            "Shipped features with the team"
        );
    }

    #[test]
    fn reordering_facts_is_allowed() {
        assert_eq!(
            accepted(
                "At Admiralty, cut turnaround from 9 days to 2",
                "Cut turnaround from 9 days to 2 at Admiralty",
            ),
            "Cut turnaround from 9 days to 2 at Admiralty"
        );
    }

    #[test]
    fn an_acronym_survives_and_is_required_to() {
        assert!(accepted(
            "Migrated the SQL database",
            "Migrated the SQL database off tape"
        )
        .contains("SQL"));
        assert_eq!(
            rejected("Migrated the SQL database", "Migrated the database"),
            "changed a name"
        );
    }

    #[test]
    fn a_number_written_with_a_currency_or_percent_still_counts() {
        assert_eq!(
            accepted("Raised $2.4M across 3 rounds", "Raised $2.4M in 3 rounds"),
            "Raised $2.4M in 3 rounds"
        );
        assert_eq!(
            rejected("Raised $2.4M across 3 rounds", "Raised $2.5M in 3 rounds"),
            "changed a number"
        );
    }

    fn all_rejected(why: &str, cases: &[(&str, &str)]) {
        for (source, rewrite) in cases {
            assert_eq!(rejected(source, rewrite), why, "{source} -> {rewrite}");
        }
    }

    #[test]
    fn rejects_a_changed_unit_sign_or_suffix() {
        all_rejected(
            "changed a number",
            &[
                ("Raised $4M in funding", "Raised $4B in funding"),
                ("Raised $4M in funding", "Raised $4k in funding"),
                ("Raised $4M in funding", "Raised €4M in funding"),
                ("Raised $4M in funding", "Raised 4M in funding"),
                ("Raised $ 4M in funding", "Raised £ 4M in funding"),
                ("Raised $4 million", "Raised $4 billion"),
                ("Raised $4 million", "Raised $4"),
                ("Raised 4 million dollars", "Raised 4 million euros"),
                ("Grew sales 22%", "Grew sales 22x"),
                ("Grew sales by 22 %", "Grew sales by 22 x"),
                ("Grew sales by 22 percent", "Grew sales by 22 points"),
                ("Grew margin by 0.5%", "Grew margin by .5%"),
                ("Changed margin by -5%", "Changed margin by 5%"),
                ("Served 50+ clients", "Served 50 clients"),
                ("Served <50 clients", "Served >50 clients"),
                ("Served 2k users", "Served 2M users"),
                ("Cut load time to 12ms", "Cut load time to 12s"),
                ("Ran a 9-day audit", "Ran a 9-week audit"),
                ("Stored 5 TB of logs", "Stored 5 GB of logs"),
            ],
        );
    }

    #[test]
    fn rejects_a_changed_unit_beside_a_number() {
        all_rejected(
            "changed a number",
            &[
                ("Shipped it in 9 days", "Shipped it in 9 weeks"),
                (
                    "Cut turnaround from 9 days to 2",
                    "Cut turnaround from 9 weeks to 2",
                ),
                (
                    "Cut turnaround from 9 days to 2",
                    "Cut turnaround from 9 days to 2 hours",
                ),
                (
                    "Cut turnaround from 9 to 2 days",
                    "Cut turnaround from 9 to 2",
                ),
                ("Closed deals in 9 business days", "Closed deals in 9 days"),
                ("Saved $50 an hour", "Saved $50 a day"),
                ("Closed 40 tickets per day", "Closed 40 tickets per week"),
                (
                    "Handled 40 tickets every week",
                    "Handled 40 tickets every month",
                ),
                ("Billed $4M annually", "Billed $4M monthly"),
                ("Trained staff for one week", "Trained staff for one month"),
                ("Managed 6 engineers", "Managed 6 directors"),
                ("Managed 6 IT engineers", "Managed 6 engineers in IT"),
            ],
        );
    }

    #[test]
    fn rejects_a_changed_number_written_as_a_word() {
        all_rejected(
            "changed a number",
            &[
                ("Managed six people", "Led sixteen people"),
                ("Managed six people", "Led people"),
                ("Managed one office", "Managed two offices"),
                ("Managed six people", "Managed six directors"),
                ("Ran a two-week course", "Ran a two-day course"),
                ("Doubled revenue", "Tripled revenue"),
                ("Doubled revenue", "Grew revenue tenfold"),
                ("Wrote the first parser", "Wrote the second parser"),
                (
                    "Ran two offices in six months",
                    "Ran six offices in two months",
                ),
            ],
        );
    }

    #[test]
    fn rejects_a_name_swapped_where_a_sentence_starts() {
        all_rejected(
            "changed a name",
            &[
                (
                    "Built the service in one language: Rust",
                    "Built the service in one language: Python",
                ),
                (
                    "Rebuilt the billing service; Rust throughout",
                    "Rebuilt the billing service; Python throughout",
                ),
                (
                    "Shipped it. Rust throughout",
                    "Shipped it. Python throughout",
                ),
                (
                    "Rust services cut latency by 40%",
                    "Python services cut latency by 40%",
                ),
                ("Rust services cut latency by 40%", "Cut latency by 40%"),
                (
                    "Boeing audits closed on time",
                    "Airbus audits closed on time",
                ),
                ("Boeing audits closed on time", "Closed audits on time"),
                ("Closed audits on time", "Boeing audits closed on time"),
                ("- Rust services cut costs", "- Python services cut costs"),
                ("Swift apps rebuilt", "Rebuilt apps with swift delivery"),
            ],
        );
    }

    #[test]
    fn rejects_names_that_hide_behind_punctuation_or_a_small_letter() {
        all_rejected(
            "changed a name",
            &[
                ("Wrote the parser in C++", "Wrote the parser in C#"),
                ("Wrote the parser in C++", "Wrote the parser in C"),
                ("Released the iOS app", "Released the macOS app"),
                ("Chose one language—Rust", "Chose one language—Python"),
                ("Chose one language:Rust", "Chose one language:Python"),
            ],
        );
    }

    #[test]
    fn ordinary_rewrites_are_accepted() {
        for (source, rewrite) in [
            ("Managed six people", "Led six people"),
            ("Was managing a team of six people", "Led six people"),
            (
                "Duties included: Managing 6 engineers",
                "Managed 6 engineers",
            ),
            ("I managed 6 engineers", "Managed 6 engineers"),
            ("Responsible for doubling revenue", "Doubled revenue"),
            ("Was responsible for the ledger", "The ledger"),
            (
                "Was responsible for cataloguing 3,000 books",
                "Catalogued 3,000 books",
            ),
            (
                "Weekly reports for the board were written",
                "Wrote weekly reports for the board",
            ),
            (
                "Customer onboarding owner for 6 clients",
                "Owned customer onboarding for 6 clients",
            ),
            (
                "Rust services cut latency by 40%",
                "Cut latency by 40% with Rust services",
            ),
            ("Raised $4M in funding", "Secured $4M in funding"),
            (
                "Cut turnaround from 9 days to 2 days",
                "Reduced turnaround from 9 to 2 days",
            ),
            (
                "Cut turnaround from 9 to 2 days",
                "Reduced turnaround from 9 days to 2",
            ),
            ("In 2021 grew sales by 40%", "Grew sales in 2021 by 40%"),
            ("Saved the team $50 an hour", "Saved $50 an hour"),
            (
                "Was closing 40 tickets per day",
                "Closed 40 tickets per day",
            ),
            ("Helped to co-lead 3 audits", "Co-led 3 audits"),
        ] {
            accepted(source, rewrite);
        }
    }

    /// The bullets `engine_bench` measures the offline model on, with the
    /// rewrites its prompt asks for.
    #[test]
    fn the_engine_bench_bullets_can_be_rewritten() {
        for (source, rewrite) in [
            (
                "Was responsible for managing a team of 6 engineers at Admiralty over 18 months",
                "Managed a team of 6 engineers at Admiralty over 18 months",
            ),
            (
                "Helped to check 400 tables of logarithms for the Nautical Almanac",
                "Checked 400 tables of logarithms for the Nautical Almanac",
            ),
            (
                "Worked on the first published algorithm for the Analytical Engine",
                "Wrote the first published algorithm for the Analytical Engine",
            ),
            (
                "Duties included reducing report turnaround from 9 days to 2 days",
                "Reduced report turnaround from 9 days to 2 days",
            ),
            (
                "Responsible for a budget of $12,000 across 3 departments",
                "Managed a $12,000 budget across 3 departments",
            ),
            ("Cut latency by 40%", "Reduced latency by 40%"),
            (
                "Assisted with the migration of 15 punch-card readers to a new format",
                "Migrated 15 punch-card readers to a new format",
            ),
            (
                "Was involved in training 25 operators on the Jacquard loom interface",
                "Trained 25 operators on the Jacquard loom interface",
            ),
            (
                "Was responsible for managing 3 engineers on project 0-0, reducing turnaround from 9 days to 2 days across 1 departments",
                "Managed 3 engineers on project 0-0, reducing turnaround from 9 to 2 days across 1 departments",
            ),
        ] {
            accepted(source, rewrite);
            let tightened = crate::tighten::tighten_bullet(source, false).text;
            assert!(
                !matches!(check(source, &tightened), Verdict::Rejected(_)),
                "refused the free tier's own wording: {tightened}"
            );
        }
    }
}

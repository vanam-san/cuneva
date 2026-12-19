//! Rule matching. Pure and unit-tested; the database side is in
//! [`crate::database::repo::rules`].
//!
//! Rules run in their list order, in two steps (D19):
//! 1. **Payee:** the first matching rule that sets a payee wins. Bank text such as
//!    `UPI/ZOMATO/4471…` becomes the payee "Zomato".
//! 2. **Category and tags:** rules are matched again, now also against the cleaned payee's name.
//!    The first matching rule that sets a category wins; tags from every matching rule add up.
//!
//! The payee's usual category fills a category still empty afterwards (done by the caller).
//! In [`Mode::FillEmpty`] rules only fill fields that are empty, so they never overwrite what
//! the user chose. Tags are only ever added.

use serde::{Deserialize, Serialize};

use crate::models::{
    AmountDirection, AmountOp, MatchMode, Rule, RuleAction, RuleCondition, TextOp,
};

/// What a rule looks at.
#[derive(Debug, Clone, Default)]
pub struct Subject {
    /// Texts a payee condition is matched against: the payee's name and, for an imported
    /// line, the bank's own text.
    pub payee_texts: Vec<String>,
    pub notes: String,
    /// Signed minor units: negative is money out.
    pub amount: i64,
    pub account_id: String,
}

/// The fields a rule may change, as they are now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Current {
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub tag_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Only fill a payee or category that is empty (manual entry, import, the default).
    #[default]
    FillEmpty,
    /// Replace the payee and category the rule sets.
    Overwrite,
}

/// What the rules change. Empty when no rule changed anything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    /// Tags to add (none of them is on the transaction yet).
    pub tag_ids: Vec<String>,
    /// The rules that changed something, in order, without repeats.
    pub rule_ids: Vec<String>,
}

impl Outcome {
    pub fn is_empty(&self) -> bool {
        self.payee_id.is_none() && self.category_id.is_none() && self.tag_ids.is_empty()
    }

    fn credit(&mut self, rule: &Rule) {
        if !self.rule_ids.contains(&rule.id) {
            self.rule_ids.push(rule.id.clone());
        }
    }
}

/// Lower case, trimmed, with runs of spaces made one: bank text is often padded.
pub fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn text_matches(op: TextOp, haystack: &str, needle: &str) -> bool {
    let (h, n) = (normalize(haystack), normalize(needle));
    if n.is_empty() {
        return false;
    }
    match op {
        TextOp::Is => h == n,
        TextOp::Contains => h.contains(&n),
        TextOp::StartsWith => h.starts_with(&n),
        TextOp::EndsWith => h.ends_with(&n),
    }
}

fn compare(op: AmountOp, left: i64, right: i64) -> bool {
    match op {
        AmountOp::Eq => left == right,
        AmountOp::Lt => left < right,
        AmountOp::Lte => left <= right,
        AmountOp::Gt => left > right,
        AmountOp::Gte => left >= right,
    }
}

/// With a direction the size of the amount is compared (`> 500` is more than ₹500 spent, or
/// received); without one, the signed amount, as rules made before Phase 6 were saved.
pub fn amount_matches(
    op: AmountOp,
    value: i64,
    direction: Option<AmountDirection>,
    amount: i64,
) -> bool {
    match direction {
        None => compare(op, amount, value),
        Some(AmountDirection::Expense) => amount < 0 && compare(op, -amount, value),
        Some(AmountDirection::Income) => amount > 0 && compare(op, amount, value),
    }
}

pub fn condition_matches(condition: &RuleCondition, subject: &Subject) -> bool {
    match condition {
        RuleCondition::Payee { op, value } => subject
            .payee_texts
            .iter()
            .any(|text| text_matches(*op, text, value)),
        RuleCondition::Notes { op, value } => text_matches(*op, &subject.notes, value),
        RuleCondition::Amount {
            op,
            value,
            direction,
        } => amount_matches(*op, value.minor(), *direction, subject.amount),
        RuleCondition::Account { account_id } => *account_id == subject.account_id,
    }
}

pub fn rule_matches(rule: &Rule, subject: &Subject) -> bool {
    if rule.conditions.is_empty() {
        return false;
    }
    match rule.match_mode {
        MatchMode::All => rule
            .conditions
            .iter()
            .all(|c| condition_matches(c, subject)),
        MatchMode::Any => rule
            .conditions
            .iter()
            .any(|c| condition_matches(c, subject)),
    }
}

fn sets_payee(rule: &Rule) -> Option<&str> {
    rule.actions.iter().find_map(|a| match a {
        RuleAction::SetPayee { payee_id } => Some(payee_id.as_str()),
        _ => None,
    })
}

fn sets_category(rule: &Rule) -> Option<&str> {
    rule.actions.iter().find_map(|a| match a {
        RuleAction::SetCategory { category_id } => Some(category_id.as_str()),
        _ => None,
    })
}

/// Run `rules` (in list order; disabled ones are skipped) on one transaction.
/// `can_categorize` is false for split parents and transfers, which take no category here.
/// `payee_name` looks up a payee's name for the second step.
pub fn run(
    rules: &[Rule],
    subject: &Subject,
    current: &Current,
    mode: Mode,
    can_categorize: bool,
    payee_name: &dyn Fn(&str) -> Option<String>,
) -> Outcome {
    let mut out = Outcome::default();
    let enabled: Vec<&Rule> = rules.iter().filter(|r| r.enabled).collect();

    // Step 1: the payee.
    let mut subject = subject.clone();
    if (mode == Mode::Overwrite || current.payee_id.is_none())
        && let Some((rule, payee_id)) = enabled
            .iter()
            .filter(|r| rule_matches(r, &subject))
            .find_map(|r| sets_payee(r).map(|p| (*r, p)))
        && current.payee_id.as_deref() != Some(payee_id)
    {
        out.payee_id = Some(payee_id.to_string());
        out.credit(rule);
        if let Some(name) = payee_name(payee_id) {
            subject.payee_texts.push(name);
        }
    }

    // Step 2: the category and tags, matched against the cleaned payee as well.
    let category_open =
        can_categorize && (mode == Mode::Overwrite || current.category_id.is_none());
    let mut category_taken = !category_open;
    for rule in enabled.iter().filter(|r| rule_matches(r, &subject)) {
        if !category_taken && let Some(category_id) = sets_category(rule) {
            category_taken = true;
            if current.category_id.as_deref() != Some(category_id) {
                out.category_id = Some(category_id.to_string());
                out.credit(rule);
            }
        }
        for action in &rule.actions {
            if let RuleAction::AddTags { tag_ids } = action {
                for tag in tag_ids {
                    if !current.tag_ids.contains(tag) && !out.tag_ids.contains(tag) {
                        out.tag_ids.push(tag.clone());
                        out.credit(rule);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Money;
    use serde::Deserialize;

    fn rule(
        id: &str,
        mode: MatchMode,
        conditions: Vec<RuleCondition>,
        actions: Vec<RuleAction>,
    ) -> Rule {
        Rule {
            id: id.into(),
            name: id.into(),
            position: 0,
            enabled: true,
            match_mode: mode,
            conditions,
            actions,
        }
    }

    fn payee_is(op: TextOp, value: &str) -> RuleCondition {
        RuleCondition::Payee {
            op,
            value: value.into(),
        }
    }

    fn set_category(id: &str) -> RuleAction {
        RuleAction::SetCategory {
            category_id: id.into(),
        }
    }

    fn set_payee(id: &str) -> RuleAction {
        RuleAction::SetPayee {
            payee_id: id.into(),
        }
    }

    fn tags(ids: &[&str]) -> RuleAction {
        RuleAction::AddTags {
            tag_ids: ids.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn subject(payee: &str, amount: i64) -> Subject {
        Subject {
            payee_texts: vec![payee.into()],
            notes: String::new(),
            amount,
            account_id: "bank".into(),
        }
    }

    fn names(id: &str) -> Option<String> {
        match id {
            "p-zomato" => Some("Zomato".into()),
            "p-uber" => Some("Uber".into()),
            _ => None,
        }
    }

    // ---- shared cases, also run by Vitest against the TypeScript copy

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TextCase {
        op: TextOp,
        haystack: String,
        needle: String,
        expect: bool,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct AmountCase {
        op: AmountOp,
        value: i64,
        #[serde(default)]
        direction: Option<AmountDirection>,
        amount: i64,
        expect: bool,
    }

    #[derive(Deserialize)]
    struct Cases {
        text: Vec<TextCase>,
        amount: Vec<AmountCase>,
    }

    fn cases() -> Cases {
        serde_json::from_str(include_str!(
            "../../tests/fixtures/rules-schedules-cases.json"
        ))
        .unwrap()
    }

    #[test]
    fn shared_text_cases() {
        for (i, c) in cases().text.iter().enumerate() {
            assert_eq!(
                text_matches(c.op, &c.haystack, &c.needle),
                c.expect,
                "text case {i}: {:?} {:?} {:?}",
                c.op,
                c.haystack,
                c.needle
            );
        }
    }

    #[test]
    fn shared_amount_cases() {
        for (i, c) in cases().amount.iter().enumerate() {
            assert_eq!(
                amount_matches(c.op, c.value, c.direction, c.amount),
                c.expect,
                "amount case {i}"
            );
        }
    }

    // ---- the engine

    #[test]
    fn all_and_any() {
        let conditions = vec![
            payee_is(TextOp::Contains, "swiggy"),
            RuleCondition::Amount {
                op: AmountOp::Gt,
                value: Money::new(50_000).unwrap(),
                direction: Some(AmountDirection::Expense),
            },
        ];
        let all = rule(
            "all",
            MatchMode::All,
            conditions.clone(),
            vec![set_category("food")],
        );
        let any = rule(
            "any",
            MatchMode::Any,
            conditions,
            vec![set_category("food")],
        );
        let small = subject("SWIGGY  Bangalore", -20_000);
        let big = subject("Swiggy", -60_000);
        assert!(!rule_matches(&all, &small) && rule_matches(&all, &big));
        assert!(rule_matches(&any, &small));
        assert!(
            !rule_matches(&any, &subject("Rent", 60_000)),
            "income is not an expense"
        );
        let empty = rule("none", MatchMode::Any, vec![], vec![set_category("x")]);
        assert!(!rule_matches(&empty, &big), "no conditions never matches");
    }

    #[test]
    fn account_and_notes_conditions() {
        let r = rule(
            "r",
            MatchMode::All,
            vec![
                RuleCondition::Account {
                    account_id: "bank".into(),
                },
                RuleCondition::Notes {
                    op: TextOp::StartsWith,
                    value: "neft".into(),
                },
            ],
            vec![set_category("transfer-in")],
        );
        let mut s = subject("", 100);
        s.notes = "NEFT CR 1234".into();
        assert!(rule_matches(&r, &s));
        s.account_id = "card".into();
        assert!(!rule_matches(&r, &s));
    }

    #[test]
    fn first_category_wins_and_tags_add_up() {
        let rules = [
            rule(
                "a",
                MatchMode::All,
                vec![payee_is(TextOp::Contains, "uber")],
                vec![set_category("travel"), tags(&["work"])],
            ),
            rule(
                "b",
                MatchMode::All,
                vec![payee_is(TextOp::Contains, "uber")],
                vec![set_category("food"), tags(&["work", "taxi"])],
            ),
        ];
        let out = run(
            &rules,
            &subject("UBER TRIP", -30_000),
            &Current::default(),
            Mode::FillEmpty,
            true,
            &names,
        );
        assert_eq!(out.category_id.as_deref(), Some("travel"));
        assert_eq!(out.tag_ids, ["work", "taxi"]);
        assert_eq!(out.rule_ids, ["a", "b"]);
    }

    #[test]
    fn fill_empty_never_overwrites() {
        let rules = [rule(
            "a",
            MatchMode::All,
            vec![payee_is(TextOp::Contains, "uber")],
            vec![set_category("travel"), set_payee("p-uber"), tags(&["taxi"])],
        )];
        let chosen = Current {
            payee_id: Some("p-mine".into()),
            category_id: Some("mine".into()),
            tag_ids: vec!["taxi".into()],
        };
        let s = subject("Uber", -1);
        let out = run(&rules, &s, &chosen, Mode::FillEmpty, true, &names);
        assert!(out.is_empty(), "{out:?}");
        assert!(out.rule_ids.is_empty());
        let out = run(&rules, &s, &chosen, Mode::Overwrite, true, &names);
        assert_eq!(out.payee_id.as_deref(), Some("p-uber"));
        assert_eq!(out.category_id.as_deref(), Some("travel"));
        assert!(out.tag_ids.is_empty(), "the tag is already there");
    }

    #[test]
    fn payee_step_runs_first_and_category_matches_the_cleaned_payee() {
        // The category rule is listed first but only matches the cleaned name.
        let rules = [
            rule(
                "food",
                MatchMode::All,
                vec![payee_is(TextOp::Is, "zomato")],
                vec![set_category("food")],
            ),
            rule(
                "clean",
                MatchMode::All,
                vec![payee_is(TextOp::StartsWith, "upi/zmt")],
                vec![set_payee("p-zomato")],
            ),
        ];
        let out = run(
            &rules,
            &subject("UPI/ZMT/4471882", -45_000),
            &Current::default(),
            Mode::FillEmpty,
            true,
            &names,
        );
        assert_eq!(out.payee_id.as_deref(), Some("p-zomato"));
        assert_eq!(out.category_id.as_deref(), Some("food"));
        assert_eq!(out.rule_ids, ["clean", "food"]);
    }

    #[test]
    fn disabled_rules_and_uncategorizable_rows() {
        let mut r = rule(
            "a",
            MatchMode::All,
            vec![payee_is(TextOp::Contains, "x")],
            vec![set_category("c"), tags(&["t"])],
        );
        let s = subject("x", -1);
        let out = run(
            &[r.clone()],
            &s,
            &Current::default(),
            Mode::FillEmpty,
            false,
            &names,
        );
        assert_eq!(
            out.category_id, None,
            "a transfer or split parent gets no category"
        );
        assert_eq!(out.tag_ids, ["t"]);
        r.enabled = false;
        assert!(run(&[r], &s, &Current::default(), Mode::Overwrite, true, &names).is_empty());
    }

    #[test]
    fn earlier_category_rule_takes_the_field_even_without_change() {
        // Rule a would set the category the row already has; rule b must not win in Overwrite.
        let rules = [
            rule(
                "a",
                MatchMode::All,
                vec![payee_is(TextOp::Is, "x")],
                vec![set_category("c1")],
            ),
            rule(
                "b",
                MatchMode::All,
                vec![payee_is(TextOp::Is, "x")],
                vec![set_category("c2")],
            ),
        ];
        let current = Current {
            category_id: Some("c1".into()),
            ..Current::default()
        };
        let out = run(
            &rules,
            &subject("x", 1),
            &current,
            Mode::Overwrite,
            true,
            &names,
        );
        assert!(out.is_empty());
    }
}

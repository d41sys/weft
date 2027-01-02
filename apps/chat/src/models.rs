//! The models the picker offers, of all those the agent has.

use serde_json::Value;
use weft::kit::{AgentOption, Brand};

/// The families the app offers, the one it starts with first.
const FAMILIES: [&str; 2] = ["sonnet", "opus"];

/// The most models of a family.
const EACH: usize = 3;

/// A model as the agent names it (`anthropic/claude-sonnet-5-6`): whose it is, which of
/// `FAMILIES`, and its version. `None` for another family, and for a name that is not a plain
/// version (a dated copy, a larger window).
fn read(id: &str) -> Option<(&str, usize, Vec<u32>)> {
    let (provider, name) = id.split_once('/')?;
    let (family, version) = FAMILIES
        .iter()
        .enumerate()
        .find_map(|(i, family)| Some((i, name.split_once(family)?.1)))?;
    let version: Option<Vec<u32>> = version
        .trim_start_matches('-')
        .split(['-', '.'])
        .map(|n| n.parse().ok().filter(|n| *n < 1_000))
        .collect();
    Some((provider, family, version?))
}

/// The newest models of each family, from Anthropic itself when the agent can reach it. When it
/// has none of them, all it has.
pub fn offered(options: &Value) -> Vec<AgentOption> {
    let all = || options.as_array().into_iter().flatten().filter_map(option);
    let mut known: Vec<(bool, usize, Vec<u32>, AgentOption)> = all()
        .filter_map(|o| {
            let (provider, family, version) = read(&o.id)?;
            Some((provider != "anthropic", family, version, o))
        })
        .collect();
    let Some(elsewhere) = known.iter().map(|m| m.0).min() else {
        return all().collect();
    };
    known.retain(|m| m.0 == elsewhere);
    known.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| b.2.cmp(&a.2)));
    (0..FAMILIES.len())
        .flat_map(|family| known.iter().filter(move |m| m.1 == family).take(EACH))
        .map(|m| m.3.clone())
        .collect()
}

/// A choice of one of the agent's settings.
pub fn option(value: &Value) -> Option<AgentOption> {
    let id = value["value"].as_str()?;
    let option = AgentOption::new(id, value["name"].as_str().unwrap_or(id));
    Some(if id.contains("claude") {
        option.mark(Brand::Anthropic)
    } else {
        option
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(names: &[&str]) -> Vec<String> {
        let options = names
            .iter()
            .map(|n| json!({"value": n, "name": n}))
            .collect();
        offered(&Value::Array(options))
            .into_iter()
            .map(|o| o.id)
            .collect()
    }

    #[test]
    fn the_newest_sonnet_is_first_then_the_rest_then_opus() {
        let have = [
            "github-copilot/claude-sonnet-9",
            "anthropic/claude-opus-5",
            "anthropic/claude-opus-5-6",
            "anthropic/claude-sonnet-4-5-20250929",
            "anthropic/claude-sonnet-5",
            "anthropic/claude-sonnet-5-10",
            "anthropic/claude-sonnet-4-6",
            "anthropic/claude-sonnet-5-6",
            "openai/gpt-6",
        ];
        assert_eq!(
            ids(&have),
            [
                "anthropic/claude-sonnet-5-10",
                "anthropic/claude-sonnet-5-6",
                "anthropic/claude-sonnet-5",
                "anthropic/claude-opus-5-6",
                "anthropic/claude-opus-5",
            ]
        );
    }

    #[test]
    fn another_provider_has_them_when_anthropic_does_not() {
        let have = [
            "github-copilot/claude-haiku-5.5",
            "github-copilot/claude-sonnet-5.5",
            "github-copilot/claude-sonnet-5.5-1m",
        ];
        assert_eq!(ids(&have), ["github-copilot/claude-sonnet-5.5"]);
    }

    #[test]
    fn with_none_of_them_all_there_are_is_offered() {
        assert_eq!(ids(&["openai/gpt-6"]), ["openai/gpt-6"]);
        assert!(ids(&[]).is_empty());
    }
}

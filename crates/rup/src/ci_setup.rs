//! HU21: `rup ci setup [--secret <name>]` writes `.github/workflows/roundup-ci.yml` in the current
//! repo and commits nothing.

use std::path::Path;

use serde_json::Value;

const TEMPLATE: &str = include_str!("ci_setup/roundup-ci.yml");
const DEFAULT_SECRET: &str = "CLAUDE_CODE_OAUTH_TOKEN";
const COMMIT: &str = env!("ROUNDUP_BUILD_COMMIT");

/// The words a secret, plugin or marketplace name may hold: they go into YAML and a shell line.
fn plain(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with('-')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-@/:".contains(c))
}

/// The `claude plugin` lines for what `.claude/settings.json` enables.
fn plugin_lines(settings: &Value) -> Result<String, String> {
    let enabled = settings
        .get("enabledPlugins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, on)| on.as_bool() == Some(true))
        .map(|(name, _)| name.as_str());
    let (mut markets, mut installs) = (Vec::new(), Vec::new());
    for plugin in enabled {
        if !plain(plugin) {
            return Err(format!(
                "plugin name {plugin:?} has characters setup refuses"
            ));
        }
        if let Some((_, market)) = plugin.split_once('@') {
            let source = settings
                .pointer(&format!(
                    "/extraKnownMarketplaces/{}/source",
                    market.replace('~', "~0").replace('/', "~1")
                ))
                .and_then(|s| s.get("repo").or_else(|| s.get("url")))
                .and_then(Value::as_str);
            if let Some(source) = source {
                if !plain(source) {
                    return Err(format!(
                        "marketplace source {source:?} has characters setup refuses"
                    ));
                }
                let line = format!("claude plugin marketplace add {source}");
                if !markets.contains(&line) {
                    markets.push(line);
                }
            }
        }
        installs.push(format!("claude plugin install {plugin}"));
    }
    Ok(markets
        .into_iter()
        .chain(installs)
        .collect::<Vec<_>>()
        .join("\n          "))
}

/// The workflow for `commit`, with the plugins of `settings` and the repo secret `secret`.
pub fn render(commit: &str, secret: &str, settings: &Value) -> Result<String, String> {
    if !plain(secret) {
        return Err(format!(
            "secret name {secret:?} has characters setup refuses"
        ));
    }
    let plugins = plugin_lines(settings)?;
    let plugins = if plugins.is_empty() {
        "true".to_owned()
    } else {
        plugins
    };
    Ok(TEMPLATE
        .replace("@COMMIT@", commit)
        .replace("@SECRET@", secret)
        .replace("@PLUGINS@", &plugins))
}

/// Write the file under `repo`; the message names what to commit.
pub fn setup(repo: &Path, secret: &str, commit: &str) -> Result<String, String> {
    if commit.is_empty() {
        return Err("this rup was built without a git commit to pin".into());
    }
    let settings = match std::fs::read_to_string(repo.join(".claude/settings.json")) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|err| format!(".claude/settings.json is not JSON: {err}"))?,
        Err(_) => Value::Null,
    };
    let file = render(commit, secret, &settings)?;
    let dir = repo.join(".github/workflows");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    let path = dir.join("roundup-ci.yml");
    std::fs::write(&path, file).map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    Ok(format!(
        "wrote .github/workflows/roundup-ci.yml pinned to roundup {commit}\n\
         commit and push it, and add the repo secret {secret} (from `claude setup-token`)"
    ))
}

/// `rup ci setup [--secret <name>]`.
pub fn run(args: &[&str]) -> Result<(), String> {
    let secret = match args {
        [] => DEFAULT_SECRET,
        ["--secret", name] => name,
        _ => return Err("usage: rup ci setup [--secret <name>]".into()),
    };
    let here = std::env::current_dir().map_err(|err| err.to_string())?;
    println!("{}", setup(&here, secret, COMMIT)?);
    Ok(())
}

#[cfg(test)]
mod tests;

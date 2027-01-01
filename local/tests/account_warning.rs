//! The spoken warning for an API account near its monthly ceiling. Synthetic
//! data only.
use rusqlite::{Connection, params};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

const ANTHROPIC: &str = "Anthropic API";
const OPENAI: &str = "OpenAI API";

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let id = std::process::id();
        let dir = format!("formation-warning-{name}-{id}");
        let path = std::env::temp_dir().join(dir);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let home = Self(path);
        let history = r#"{"v":1,"command":{"op":"history","id":null}}"#;
        home.worker(&[], history);
        let sql = "INSERT INTO projects(id,name) VALUES(41,'Synthetic')";
        home.library().execute(sql, []).unwrap();
        home
    }

    fn worker(&self, args: &[&str], input: &str) -> Vec<u8> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_formation-local"))
            .args(args)
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.0.join("data"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{args:?} failed");
        output.stdout
    }

    fn library(&self) -> Connection {
        let path = self.0.join("data/formation/chats.sqlite3");
        let db = Connection::open(path).unwrap();
        let sql = "PRAGMA ignore_check_constraints=ON";
        db.execute_batch(sql).unwrap();
        db
    }

    fn account(&self, provider: &str, enabled: bool, monthly: i64) {
        let sql = "UPDATE api_accounts SET enabled=?,monthly=? WHERE provider=?";
        let db = self.library();
        let changed = db.execute(sql, params![enabled, monthly, provider]);
        assert_eq!(changed.unwrap(), 1);
    }

    /// One charge of this month, settled at `amount` or still held.
    fn charge(&self, provider: &str, amount: i64, settled: bool) {
        let db = self.library();
        let sql = "INSERT INTO reservations(project,revision,day,maximum,state)
            SELECT 41,revision,date('now'),?,'started' FROM spending_policy";
        db.execute(sql, [amount]).unwrap();
        let id = db.last_insert_rowid();
        let sql = "INSERT INTO api_charges(reservation,provider,model,month)
            VALUES(?,?,'synthetic',strftime('%Y-%m','now'))";
        db.execute(sql, params![id, provider]).unwrap();
        let sql = if settled {
            "UPDATE reservations SET state='settled',actual=maximum WHERE id=?"
        } else {
            "UPDATE reservations SET state='uncertain' WHERE id=?"
        };
        db.execute(sql, [id]).unwrap();
    }

    /// What is spoken beyond each account's usual sentence, which must be
    /// present unchanged, and the accounts as reported.
    fn heard(&self) -> (String, Value) {
        let request = r#"{"v":1,"action":{"action":"accounts"}}"#;
        let bytes = self.worker(&["--workbench"], request);
        let event: Value = serde_json::from_slice(&bytes).unwrap();
        let accounts = event["view"]["accounts"].clone();
        let mut rest = event["say"].as_str().unwrap().to_owned();
        assert!(rest.len() < 300, "{rest:?} is too long to hear");
        // A long line only counts the accounts that are off.
        let off = |a: &&Value| a["enabled"] != true;
        let count = accounts.as_array().unwrap().iter().filter(off).count();
        let counted = format!("{count} are off.");
        let short = rest.contains(&counted);
        rest = rest.replacen(&counted, "", 1);
        for account in accounts.as_array().unwrap() {
            if short && off(&account) {
                continue;
            }
            let usual = usual(account);
            assert!(rest.contains(&usual), "{usual:?} missing from {rest:?}");
            rest = rest.replacen(&usual, "", 1);
        }
        let words: Vec<_> = rest.split_whitespace().collect();
        (words.join(" "), accounts)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The sentence for one account without any warning.
fn usual(account: &Value) -> String {
    let text = |key: &str| account[key].as_str().unwrap_or_default().to_owned();
    let name = match text("provider").as_str() {
        "anthropic" => ANTHROPIC,
        "openai" => OPENAI,
        "xai" => "xAI API",
        "google" => "Google API",
        "orcarouter" => "OrcaRouter",
        "abliteration" => "Abliteration.ai",
        "explabs" => "Experiential Labs",
        other => panic!("{other} has no name here"),
    };
    if account["enabled"] != true {
        return format!("{name} is off.");
    }
    let blocked = text("blocked");
    if !blocked.is_empty() {
        return format!("{name} is paused. {blocked}");
    }
    let (spent, monthly, held) = (text("spent"), text("monthly"), text("held"));
    format!("{name} has used ${spent} of ${monthly} this month, with ${held} held.")
}

/// Exactly one short sentence for each named account, and nothing else.
fn warns(rest: &str, names: &[&str]) {
    let ends = rest.matches(". ").count() + usize::from(rest.ends_with('.'));
    assert_eq!(ends, names.len(), "{rest:?}");
    for name in names {
        assert_eq!(rest.matches(name).count(), 1, "{rest:?}");
    }
    let close = rest.matches("close to its").count();
    assert_eq!(close, names.len(), "{rest:?}");
    assert_eq!(rest.matches("ceiling").count(), names.len(), "{rest:?}");
    assert!(rest.len() <= 100 * names.len(), "{rest:?}");
}

/// The reported ceiling, settled and held amounts, given in micro-dollars.
fn amounts(account: &Value, micro: [i64; 3]) {
    for (key, micro) in ["monthly", "spent", "held"].iter().zip(micro) {
        let said: f64 = account[*key].as_str().unwrap().parse().unwrap();
        assert_eq!((said * 1e6).round() as i64, micro, "{key}");
    }
}

#[test]
fn settled_plus_held_warns_from_exactly_eighty_percent() {
    let cases = [
        (1_000_000, 799_999, 0, false),
        (1_000_000, 800_000, 0, true),
        (1_000_000, 0, 799_999, false),
        (1_000_000, 0, 800_000, true),
        (1_000_000, 500_000, 299_999, false),
        (1_000_000, 500_000, 300_000, true),
        (1_000_000, 1_000_000, 0, true),
        (1_000_001, 800_000, 0, false),
        (1_000_001, 800_001, 0, true),
    ];
    for (n, (monthly, spent, held, near)) in cases.into_iter().enumerate() {
        let home = Home::new(&format!("boundary-{n}"));
        home.account("openai", true, monthly);
        if spent > 0 {
            home.charge("openai", spent, true);
        }
        if held > 0 {
            home.charge("openai", held, false);
        }
        let (rest, accounts) = home.heard();
        let expected: &[&str] = if near { &[OPENAI] } else { &[] };
        warns(&rest, expected);
        amounts(&accounts[1], [monthly, spent, held]);
    }
}

#[test]
fn an_off_or_zero_ceiling_account_is_never_warned_about() {
    let home = Home::new("silent");
    home.account("openai", false, 1_000_000);
    home.charge("openai", 1_000_000, true);
    home.account("anthropic", true, 0);
    warns(&home.heard().0, &[]);
    // Use against no ceiling is still no warning.
    home.charge("anthropic", 500_000, false);
    warns(&home.heard().0, &[]);
}

#[test]
fn each_near_account_gets_its_own_sentence_even_when_paused() {
    let home = Home::new("both");
    for provider in ["anthropic", "openai"] {
        home.account(provider, true, 2_000_000);
        home.charge(provider, 1_700_000, true);
    }
    warns(&home.heard().0, &[ANTHROPIC, OPENAI]);
    let sql = "UPDATE api_accounts SET blocked='It refused the key.'
        WHERE provider='openai'";
    home.library().execute(sql, []).unwrap();
    warns(&home.heard().0, &[ANTHROPIC, OPENAI]);
}

#[test]
fn many_accounts_stay_short_enough_to_hear() {
    let home = Home::new("many");
    let all = [
        "anthropic",
        "openai",
        "xai",
        "google",
        "orcarouter",
        "explabs",
    ];
    for provider in all {
        home.account(provider, true, 2_000_000);
    }
    home.charge("explabs", 1_700_000, true);
    let request = r#"{"v":1,"action":{"action":"accounts"}}"#;
    let bytes = home.worker(&["--workbench"], request);
    let event: Value = serde_json::from_slice(&bytes).unwrap();
    let say = event["say"].as_str().unwrap();
    assert!(say.len() < 300, "{say:?}");
    // The one that needs attention comes first, and nobody is left out.
    assert!(
        say.starts_with("Experiential Labs has used $1.70"),
        "{say:?}"
    );
    assert!(say.contains("Experiential Labs is close to its ceiling."));
    let told = say.matches(" has used ").count();
    assert!(
        say.contains(&format!("{} more are on.", 6 - told)),
        "{say:?}"
    );
    assert!(say.ends_with("One is off."), "{say:?}");
}
